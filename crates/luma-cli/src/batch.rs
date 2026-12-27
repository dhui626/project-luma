use crate::{build_config_from_cli, Cli};
use luma_core::{
    DevelopmentConfig, DevelopmentReport, ImageF32, LumaError, QualityMode, Recipe,
    RenderingMode, Result,
};
use luma_decode::{decode_raw_bytes, decode_raw_file, extract_embedded_preview};
use luma_io::{render_contact_sheet, render_diff_map, write_encoded_image, ComparisonPanel};
use luma_pipeline::develop_raw;
use rayon::prelude::*;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;
use walkdir::WalkDir;

const RAW_EXTS: &[&str] = &[
    "dng", "arw", "cr2", "cr3", "nef", "nrw", "raf", "rw2", "orf", "pef", "srw", "raw",
];

fn is_raw_file(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .map(|e| RAW_EXTS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

struct InputJob {
    input: PathBuf,
    rel_parent: PathBuf,
}

fn collect_inputs(cli: &Cli) -> Result<Vec<InputJob>> {
    let mut jobs = Vec::new();
    for inp in &cli.inputs {
        if inp.as_os_str() == "-" {
            jobs.push(InputJob {
                input: inp.clone(),
                rel_parent: PathBuf::new(),
            });
            continue;
        }
        if !inp.exists() {
            return Err(LumaError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("Input not found: {}", inp.display()),
            )));
        }
        if inp.is_file() {
            jobs.push(InputJob {
                input: inp.clone(),
                rel_parent: PathBuf::new(),
            });
        } else if inp.is_dir() {
            let max_depth = if cli.recursive { usize::MAX } else { 1 };
            for entry in WalkDir::new(inp)
                .max_depth(max_depth)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                if entry.file_type().is_file() && is_raw_file(entry.path()) {
                    let rel = entry
                        .path()
                        .parent()
                        .and_then(|p| p.strip_prefix(inp).ok())
                        .unwrap_or_else(|| Path::new(""))
                        .to_path_buf();
                    jobs.push(InputJob {
                        input: entry.path().to_path_buf(),
                        rel_parent: rel,
                    });
                }
            }
        }
    }
    jobs.sort_by(|a, b| a.input.cmp(&b.input));
    Ok(jobs)
}

fn resolve_output_path(
    job: &InputJob,
    cli: &Cli,
    cfg: &DevelopmentConfig,
    multi: bool,
    suffix: Option<&str>,
) -> Result<Option<PathBuf>> {
    let ext = cfg.output.format.extension();
    let stem = job
        .input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("luma_out");

    let file_name = if let Some(ref tmpl) = cli.template {
        tmpl.replace("{stem}", stem)
            .replace("{mode}", cfg.mode.as_str())
            .replace("{ext}", ext)
    } else if let Some(suf) = suffix {
        format!("{stem}_{suf}.{ext}")
    } else {
        format!("{stem}.{ext}")
    };

    let candidate = match &cli.output {
        Some(out) if out.as_os_str() == "-" => return Ok(Some(PathBuf::from("-"))),
        Some(out) => {
            if multi || out.is_dir() || cli.inputs.iter().any(|p| p.is_dir()) {
                out.join(&job.rel_parent).join(&file_name)
            } else {
                out.clone()
            }
        }
        None => {
            if job.input.as_os_str() == "-" {
                return Ok(Some(PathBuf::from("-")));
            }
            job.input.with_file_name(&file_name)
        }
    };

    // Never overwrite the original RAW input file under any circumstances!
    if let (Ok(ic), Ok(oc)) = (job.input.canonicalize(), candidate.canonicalize()) {
        if ic == oc {
            return Err(LumaError::InvalidParameter(
                "Refusing to overwrite original RAW input file".to_string(),
            ));
        }
    }

    if candidate.exists() {
        if cli.skip_existing {
            return Ok(None);
        }
        if cli.overwrite {
            return Ok(Some(candidate));
        }
        // Safe default collision handling (same as --unique when no explicit --overwrite):
        // Never silently clobber an existing file!
        let parent = candidate.parent().unwrap_or_else(|| Path::new("."));
        let c_stem = candidate
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("output");
        let c_ext = candidate
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or(ext);
        for idx in 1..=9999 {
            let unique_p = parent.join(format!("{c_stem}_{idx}.{c_ext}"));
            if !unique_p.exists() {
                return Ok(Some(unique_p));
            }
        }
        return Err(LumaError::Io(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            format!("Could not find unique filename for {}", candidate.display()),
        )));
    }
    Ok(Some(candidate))
}

fn parse_crop(s: &str) -> Result<(usize, usize, usize, usize)> {
    let parts: Vec<usize> = s
        .split(',')
        .map(|p| {
            p.trim().parse::<usize>().map_err(|_| {
                LumaError::InvalidParameter(format!("Invalid --compare-crop '{s}', expected X,Y,W,H"))
            })
        })
        .collect::<Result<Vec<_>>>()?;
    if parts.len() != 4 || parts[2] == 0 || parts[3] == 0 {
        return Err(LumaError::InvalidParameter(format!(
            "Invalid --compare-crop '{s}', expected X,Y,W,H with W,H > 0"
        )));
    }
    Ok((parts[0], parts[1], parts[2], parts[3]))
}

fn decode_jpeg_to_image(bytes: &[u8]) -> Result<ImageF32> {
    let mut dec = zune_jpeg::JpegDecoder::new(bytes);
    let px = dec
        .decode()
        .map_err(|e| LumaError::Decode(format!("Embedded JPEG decode failed: {e:?}")))?;
    let info = dec
        .info()
        .ok_or_else(|| LumaError::Decode("Missing JPEG info".to_string()))?;
    let w = info.width as usize;
    let h = info.height as usize;
    let mut data = vec![0.0f32; w * h * 3];
    if px.len() == w * h * 3 {
        for (o, &b) in data.iter_mut().zip(px.iter()) {
            *o = b as f32 / 255.0;
        }
    } else if px.len() == w * h {
        for i in 0..(w * h) {
            let v = px[i] as f32 / 255.0;
            data[i * 3] = v;
            data[i * 3 + 1] = v;
            data[i * 3 + 2] = v;
        }
    }
    Ok(ImageF32::from_vec(w, h, data))
}

fn run_compare_or_sweep(
    job: &InputJob,
    cli: &Cli,
    base_cfg: &DevelopmentConfig,
) -> Result<()> {
    let t0 = Instant::now();
    let raw = decode_raw_file(&job.input)?;
    let decode_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let crop = match &cli.compare_crop {
        Some(s) => Some(parse_crop(s)?),
        None => None,
    };

    let mut panels: Vec<ComparisonPanel> = Vec::new();
    let suffix;

    if let Some(ref cmp_spec) = cli.compare {
        suffix = "compare".to_string();
        for item in cmp_spec.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()) {
            let mut cfg = base_cfg.clone();
            let img = match item.to_ascii_lowercase().as_str() {
                "embedded" | "preview" => {
                    let (bytes, _) = extract_embedded_preview(&job.input, None)?;
                    decode_jpeg_to_image(&bytes)?
                }
                "natural" => {
                    cfg.mode = RenderingMode::Natural;
                    develop_raw(&raw, &cfg, decode_ms)?.image
                }
                "vivid" => {
                    cfg.mode = RenderingMode::Vivid;
                    develop_raw(&raw, &cfg, decode_ms)?.image
                }
                "fast" => {
                    cfg.quality_mode = QualityMode::Fast;
                    develop_raw(&raw, &cfg, decode_ms)?.image
                }
                "normal" => {
                    cfg.quality_mode = QualityMode::Normal;
                    develop_raw(&raw, &cfg, decode_ms)?.image
                }
                "max" => {
                    cfg.quality_mode = QualityMode::Max;
                    develop_raw(&raw, &cfg, decode_ms)?.image
                }
                "agx" => {
                    cfg.tone_map = luma_core::ToneMapAlgorithm::Agx;
                    develop_raw(&raw, &cfg, decode_ms)?.image
                }
                "sigmoid" => {
                    cfg.tone_map = luma_core::ToneMapAlgorithm::Sigmoid;
                    develop_raw(&raw, &cfg, decode_ms)?.image
                }
                "filmic" => {
                    cfg.tone_map = luma_core::ToneMapAlgorithm::Filmic;
                    develop_raw(&raw, &cfg, decode_ms)?.image
                }
                "reinhard" => {
                    cfg.tone_map = luma_core::ToneMapAlgorithm::Reinhard;
                    develop_raw(&raw, &cfg, decode_ms)?.image
                }
                "global" => {
                    cfg.global_only = true;
                    develop_raw(&raw, &cfg, decode_ms)?.image
                }
                "bilinear" => {
                    cfg.demosaic = luma_core::DemosaicAlgorithm::Bilinear;
                    develop_raw(&raw, &cfg, decode_ms)?.image
                }
                "vng" => {
                    cfg.demosaic = luma_core::DemosaicAlgorithm::Vng;
                    develop_raw(&raw, &cfg, decode_ms)?.image
                }
                "rcd" => {
                    cfg.demosaic = luma_core::DemosaicAlgorithm::Rcd;
                    develop_raw(&raw, &cfg, decode_ms)?.image
                }
                "amaze" => {
                    cfg.demosaic = luma_core::DemosaicAlgorithm::Amaze;
                    develop_raw(&raw, &cfg, decode_ms)?.image
                }
                "lmmse" => {
                    cfg.demosaic = luma_core::DemosaicAlgorithm::Lmmse;
                    develop_raw(&raw, &cfg, decode_ms)?.image
                }
                other => {
                    return Err(LumaError::InvalidParameter(format!(
                        "Unknown --compare item '{other}'. Supported: embedded, natural, vivid, fast, normal, max, agx, sigmoid, filmic, reinhard, global, bilinear, vng, rcd, amaze, lmmse"
                    )));
                }
            };
            let final_img = if let Some((cx, cy, cw, ch)) = crop {
                img.crop(cx, cy, cw, ch)
            } else {
                img
            };
            panels.push(ComparisonPanel {
                label: item.to_string(),
                image: final_img,
            });
        }
        if cli.diff && panels.len() >= 2 {
            let diff_img = render_diff_map(&panels[0].image, &panels[1].image, 6.0);
            panels.push(ComparisonPanel {
                label: format!("DIFF x6 ({} vs {})", panels[0].label, panels[1].label),
                image: diff_img,
            });
        }
    } else if let Some(ref sweep_spec) = cli.sweep {
        // Format: param=start:end:step (e.g. exposure=-1:1:0.5)
        let (param, range) = sweep_spec.split_once('=').ok_or_else(|| {
            LumaError::InvalidParameter(format!(
                "Invalid --sweep '{sweep_spec}': expected param=start:end:step"
            ))
        })?;
        let nums: Vec<f32> = range
            .split(':')
            .map(|x| x.parse::<f32>())
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|_| {
                LumaError::InvalidParameter(format!("Invalid --sweep range '{range}'"))
            })?;
        if nums.len() != 3 || nums[2] <= 0.0 {
            return Err(LumaError::InvalidParameter(
                "Sweep requires start:end:step with step > 0".to_string(),
            ));
        }
        suffix = format!("sweep_{param}");
        let mut val = nums[0];
        let mut count = 0usize;
        while val <= nums[1] + 1e-4 && count < 12 {
            let mut cfg = base_cfg.clone();
            match param.to_ascii_lowercase().as_str() {
                "exposure" => cfg.adjustments.exposure = val,
                "contrast" => cfg.adjustments.contrast = val,
                "highlights" => cfg.adjustments.highlights = val,
                "shadows" => cfg.adjustments.shadows = val,
                "saturation" => cfg.adjustments.saturation = val,
                "vibrance" => cfg.adjustments.vibrance = val,
                "warmth" => cfg.adjustments.warmth = val,
                "strength" => cfg.adjustments.strength = val.clamp(0.0, 100.0),
                "clarity" => cfg.adjustments.clarity = val,
                _ => {
                    return Err(LumaError::InvalidParameter(format!(
                        "Unsupported --sweep parameter '{param}'"
                    )));
                }
            }
            let dev = develop_raw(&raw, &cfg, decode_ms)?;
            let final_img = if let Some((cx, cy, cw, ch)) = crop {
                dev.image.crop(cx, cy, cw, ch)
            } else {
                dev.image
            };
            panels.push(ComparisonPanel {
                label: format!("{param}={val:+.2}"),
                image: final_img,
            });
            val += nums[2];
            count += 1;
        }
    } else {
        return Ok(());
    }

    let sheet = render_contact_sheet(&panels, if crop.is_some() { 1024 } else { 960 });
    let Some(out_path) = resolve_output_path(job, cli, base_cfg, false, Some(&suffix))? else {
        return Ok(());
    };
    write_encoded_image(&out_path, &sheet, &base_cfg.output, None)?;
    if !cli.quiet {
        eprintln!(
            "Generated {} sheet ({} panels, {}x{}) -> {}",
            suffix,
            panels.len(),
            sheet.width,
            sheet.height,
            out_path.display()
        );
    }
    Ok(())
}

fn print_explain(report: &DevelopmentReport, output: &Path) {
    println!("Camera:                   {}", report.camera);
    println!("Input format:             {}", report.input_format);
    println!("Sensor layout:            {}", report.sensor_layout);
    println!(
        "Resolution:               {} x {} -> {} x {}",
        report.input_resolution[0],
        report.input_resolution[1],
        report.output_resolution[0],
        report.output_resolution[1]
    );
    if let Some(iso) = report.iso {
        println!("ISO:                      {iso}");
    }
    println!();
    println!("Rendering mode:           {}", report.rendering_mode.as_str());
    println!("Quality mode:             {}", report.quality_mode.as_str());
    println!(
        "Scene classification:     {} (confidence {:.0}%)",
        report.analysis.scene_class,
        report.analysis.scene_confidence * 100.0
    );
    println!(
        "Estimated dynamic range:  {:.1} EV",
        report.analysis.dynamic_range_ev
    );
    println!(
        "Highlight clipping:       {:.2}%",
        report.analysis.highlight_clip_pct
    );
    println!(
        "Estimated noise sigma:    {:.4}",
        report.analysis.estimated_noise_sigma
    );
    println!(
        "Estimated illuminant:     {:.0} K (Duv {:+.4})",
        report.analysis.estimated_cct_k, report.analysis.estimated_tint_duv
    );
    println!();
    println!(
        "Auto exposure adjustment: {:+.2} EV",
        report.decisions.exposure_ev
    );
    println!(
        "Demosaic / Highlight:     {} / {}",
        report.decisions.selected_demosaic, report.decisions.selected_highlight_recovery
    );
    println!(
        "Tone map / Local adapt:   {} / {:.2}",
        report.decisions.selected_tone_map, report.decisions.local_adaptation_strength
    );
    println!(
        "Denoise (luma / chroma):  {} ({:.2} / {:.2})",
        report.decisions.selected_denoise,
        report.decisions.denoise_luma_strength,
        report.decisions.denoise_chroma_strength
    );
    println!(
        "Sharpening strength:      {:.2}",
        report.decisions.sharpen_strength
    );
    println!();
    println!("Output:                   {}", output.display());
    println!("Color space:              {}", report.color_space.as_str());
    println!(
        "Elapsed:                  {:.1} ms (decode {:.1}, demosaic {:.1}, denoise {:.1}, tonemap {:.1}, encode {:.1})",
        report.timings.total_ms,
        report.timings.decode_ms,
        report.timings.demosaic_ms,
        report.timings.denoise_ms,
        report.timings.tone_map_ms,
        report.timings.encode_ms,
    );
}

pub fn run_develop_command(cli: &Cli) -> Result<()> {
    let cfg = build_config_from_cli(cli)?;
    let jobs = collect_inputs(cli)?;
    if jobs.is_empty() {
        return Err(LumaError::InvalidParameter(
            "No matching RAW/DNG files found in inputs".to_string(),
        ));
    }

    // Handle compare or sweep mode on the first input
    if cli.compare.is_some() || cli.sweep.is_some() {
        for job in &jobs {
            run_compare_or_sweep(job, cli, &cfg)?;
        }
        return Ok(());
    }

    let multi = jobs.len() > 1;
    let to_stdout = cli.output.as_deref() == Some(Path::new("-"));

    if cli.dry_run {
        let mut plan = Vec::new();
        for job in &jobs {
            let out = resolve_output_path(job, cli, &cfg, multi, None)?;
            plan.push(serde_json::json!({
                "input": job.input.display().to_string(),
                "output": out.as_ref().map(|p| p.display().to_string()),
                "action": if out.is_some() { "develop" } else { "skip-existing" },
            }));
            if !cli.json {
                match out {
                    Some(p) => println!("[dry-run] {} -> {}", job.input.display(), p.display()),
                    None => println!("[dry-run] {} (skip existing)", job.input.display()),
                }
            }
        }
        if cli.json {
            println!("{}", serde_json::to_string_pretty(&plan).unwrap());
        }
        return Ok(());
    }

    // Graceful Ctrl-C cancellation support for batch jobs
    let cancelled = Arc::new(AtomicBool::new(false));
    let c_flag = Arc::clone(&cancelled);
    let _ = ctrlc::set_handler(move || {
        c_flag.store(true, Ordering::SeqCst);
    });

    // Bounded concurrency for batch processing (default = 1 for single file so Rayon uses all cores internally;
    // for multi-file batches, `--jobs N` runs N files concurrently without oversubscription).
    let file_jobs = cli.jobs.unwrap_or(1).max(1);
    let ok_cnt = AtomicUsize::new(0);
    let skip_cnt = AtomicUsize::new(0);
    let err_cnt = AtomicUsize::new(0);

    let process_one = |job: &InputJob| -> serde_json::Value {
        if cancelled.load(Ordering::SeqCst) {
            return serde_json::json!({
                "input": job.input.display().to_string(),
                "status": "cancelled"
            });
        }

        let out_path = match resolve_output_path(job, cli, &cfg, multi, None) {
            Ok(Some(p)) => p,
            Ok(None) => {
                skip_cnt.fetch_add(1, Ordering::Relaxed);
                return serde_json::json!({
                    "input": job.input.display().to_string(),
                    "status": "skipped"
                });
            }
            Err(e) => {
                err_cnt.fetch_add(1, Ordering::Relaxed);
                eprintln!("error [{}]: {e}", job.input.display());
                return serde_json::json!({
                    "input": job.input.display().to_string(),
                    "status": "error",
                    "error": e.to_string(),
                });
            }
        };

        let t_dec = Instant::now();
        let raw_res = if job.input.as_os_str() == "-" {
            let mut stdin_buf = Vec::new();
            std::io::stdin()
                .read_to_end(&mut stdin_buf)
                .map_err(LumaError::from)
                .and_then(|_| decode_raw_bytes(&stdin_buf, Path::new("stdin.dng")))
        } else {
            decode_raw_file(&job.input)
        };
        let decode_ms = t_dec.elapsed().as_secs_f64() * 1000.0;

        let raw = match raw_res {
            Ok(r) => r,
            Err(e) => {
                err_cnt.fetch_add(1, Ordering::Relaxed);
                eprintln!("error [{}]: {e}", job.input.display());
                return serde_json::json!({
                    "input": job.input.display().to_string(),
                    "status": "error",
                    "error": e.to_string(),
                });
            }
        };

        let mut dev = match develop_raw(&raw, &cfg, decode_ms) {
            Ok(d) => d,
            Err(e) => {
                err_cnt.fetch_add(1, Ordering::Relaxed);
                eprintln!("error [{}]: {e}", job.input.display());
                return serde_json::json!({
                    "input": job.input.display().to_string(),
                    "status": "error",
                    "error": e.to_string(),
                });
            }
        };

        let t_enc = Instant::now();
        let bytes_written = match write_encoded_image(&out_path, &dev.image, &cfg.output, Some(&raw.metadata)) {
            Ok(n) => n,
            Err(e) => {
                err_cnt.fetch_add(1, Ordering::Relaxed);
                eprintln!("error [{}]: {e}", job.input.display());
                return serde_json::json!({
                    "input": job.input.display().to_string(),
                    "status": "error",
                    "error": e.to_string(),
                });
            }
        };
        dev.report.timings.encode_ms = t_enc.elapsed().as_secs_f64() * 1000.0;
        dev.report.timings.total_ms += dev.report.timings.encode_ms;

        if let Some(ref recipe_out) = cli.save_recipe {
            let recipe = Recipe::new(
                cfg.clone(),
                dev.report.decisions.clone(),
                dev.report.wb_multipliers,
                job.input.file_name().map(|s| s.to_string_lossy().to_string()),
                Some(dev.report.camera.clone()),
            );
            if let Err(e) = recipe.save_toml(recipe_out) {
                eprintln!("warning: failed to save recipe {}: {e}", recipe_out.display());
            }
        }

        ok_cnt.fetch_add(1, Ordering::Relaxed);
        if !to_stdout && !cli.json {
            if cli.explain {
                print_explain(&dev.report, &out_path);
            } else if !cli.quiet {
                eprintln!(
                    "{} -> {} ({}x{}, {:.0} ms)",
                    job.input.display(),
                    out_path.display(),
                    dev.image.width,
                    dev.image.height,
                    dev.report.timings.total_ms
                );
            }
        }

        serde_json::json!({
            "input": job.input.display().to_string(),
            "output": out_path.display().to_string(),
            "status": "ok",
            "bytes": bytes_written,
            "report": dev.report,
        })
    };

    let summaries: Vec<serde_json::Value> = if file_jobs > 1 && multi {
        // Dedicated outer pool with bounded job count so memory remains bounded
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(file_jobs)
            .build()
            .map_err(|e| LumaError::Pipeline(e.to_string()))?;
        pool.install(|| jobs.par_iter().map(process_one).collect())
    } else {
        jobs.iter().map(process_one).collect()
    };

    if cli.json && !to_stdout {
        if !multi && summaries.len() == 1 {
            println!("{}", serde_json::to_string_pretty(&summaries[0]).unwrap());
        } else {
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "processed": ok_cnt.load(Ordering::Relaxed),
                    "skipped": skip_cnt.load(Ordering::Relaxed),
                    "errors": err_cnt.load(Ordering::Relaxed),
                    "files": summaries,
                }))
                .unwrap()
            );
        }
    }

    if err_cnt.load(Ordering::Relaxed) > 0 {
        return Err(LumaError::Pipeline(format!(
            "{} file(s) failed during development",
            err_cnt.load(Ordering::Relaxed)
        )));
    }
    Ok(())
}
