use luma_core::{
    CfaPattern, DevelopmentConfig, LumaError, Preset, QualityMode, RawData, RawImage, RawMetadata,
    Result, SensorLayout, ENGINE_VERSION,
};
use luma_decode::{decode_raw_file, extract_embedded_preview, inspect_raw_file, list_embedded_previews};
use luma_io::{encode_image, write_atomic};
use luma_pipeline::develop_raw;
use std::path::Path;
use std::time::Instant;

pub fn cmd_info(path: &Path, json: bool) -> Result<()> {
    let (meta, layout) = inspect_raw_file(path)?;
    if json {
        let obj = serde_json::json!({
            "file": path.display().to_string(),
            "camera": meta.camera_display_name(),
            "input_format": meta.input_format,
            "decoder": meta.decoder_backend,
            "sensor_layout": layout,
            "resolution": [meta.raw_width, meta.raw_height],
            "bits_per_sample": meta.bits_per_sample,
            "is_linear_dng": meta.is_linear_dng,
            "is_floating_point": meta.is_floating_point,
            "iso": meta.iso,
            "exposure_time_s": meta.exposure_time_s,
            "f_number": meta.f_number,
            "focal_length_mm": meta.focal_length_mm,
            "exposure_bias_ev": meta.exposure_bias_ev,
            "orientation": meta.orientation.to_exif(),
            "black_level": meta.black_level,
            "white_level": meta.white_level,
            "as_shot_neutral": meta.as_shot_neutral,
            "baseline_exposure": meta.baseline_exposure,
            "has_color_matrix_1": meta.color_matrix_1.is_some(),
            "has_color_matrix_2": meta.color_matrix_2.is_some(),
            "has_forward_matrix_1": meta.forward_matrix_1.is_some(),
            "has_noise_profile": meta.noise_profile.is_some(),
            "gain_maps": meta.gain_maps.len(),
            "embedded_previews": meta.embedded_previews,
            "has_gps": meta.has_gps,
        });
        println!("{}", serde_json::to_string_pretty(&obj).unwrap());
    } else {
        println!("File:                   {}", path.display());
        println!("Camera:                 {}", meta.camera_display_name());
        println!("Input format:           {}", meta.input_format);
        println!("Decoder:                {}", meta.decoder_backend);
        println!("Sensor layout:          {}", layout);
        println!(
            "Resolution:             {} x {}",
            meta.raw_width, meta.raw_height
        );
        println!("Bits per sample:        {}", meta.bits_per_sample);
        if let Some(iso) = meta.iso {
            println!("ISO:                    {iso}");
        }
        if let Some(t) = meta.exposure_time_s {
            if t > 0.0 && t < 1.0 {
                println!("Shutter speed:          1/{:.0} s", 1.0 / t);
            } else {
                println!("Shutter speed:          {t:.2} s");
            }
        }
        if let Some(f) = meta.f_number {
            println!("Aperture:               f/{f:.1}");
        }
        if let Some(fl) = meta.focal_length_mm {
            println!("Focal length:           {fl:.1} mm");
        }
        println!("Linear DNG:             {}", meta.is_linear_dng);
        println!("Floating point:         {}", meta.is_floating_point);
        println!("NoiseProfile present:   {}", meta.noise_profile.is_some());
        println!("DNG GainMaps:           {}", meta.gain_maps.len());
        println!("Embedded previews:      {}", meta.embedded_previews.len());
    }
    Ok(())
}

pub fn cmd_preview(
    path: &Path,
    output: Option<&Path>,
    list: bool,
    index: Option<usize>,
    json: bool,
) -> Result<()> {
    if list {
        let previews = list_embedded_previews(path)?;
        if json {
            println!("{}", serde_json::to_string_pretty(&previews).unwrap());
        } else if previews.is_empty() {
            println!("No embedded previews found in {}", path.display());
        } else {
            for p in &previews {
                println!(
                    "[{}] {}x{} {} ({} bytes @ offset {})",
                    p.index, p.width, p.height, p.format, p.byte_len, p.offset
                );
            }
        }
        return Ok(());
    }

    let (bytes, info) = extract_embedded_preview(path, index)?;
    let out_path = if let Some(o) = output {
        o.to_path_buf()
    } else {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("preview");
        path.with_file_name(format!("{stem}_preview.jpg"))
    };
    write_atomic(&out_path, &bytes)?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "output": out_path.display().to_string(),
                "width": info.width,
                "height": info.height,
                "bytes": bytes.len(),
                "format": info.format,
            }))
            .unwrap()
        );
    } else {
        eprintln!(
            "Extracted embedded preview ({}x{}, {} bytes) -> {}",
            info.width,
            info.height,
            bytes.len(),
            out_path.display()
        );
    }
    Ok(())
}

pub fn cmd_algorithms(json: bool) -> Result<()> {
    let data = serde_json::json!({
        "engine_version": ENGINE_VERSION,
        "working_color_space": "Scene-Referred Linear Rec.2020 (f32, D65)",
        "rendering_modes": [
            {"name": "natural", "default": true, "description": "Restrained, truthful rendering preserving human visual experience and scene atmosphere"},
            {"name": "vivid", "default": false, "description": "Distinctive modern camera signature with sculpted contrast, hue-selective chroma shaping, and skin-tone protection"}
        ],
        "quality_modes": ["fast", "normal", "max"],
        "demosaic": [
            {"name": "bilinear", "domain": "Bayer CFA", "notes": "Fast reference baseline"},
            {"name": "vng", "domain": "Bayer CFA", "notes": "8-direction Variable Number of Gradients"},
            {"name": "rcd", "domain": "Bayer CFA", "default": "fast/normal", "notes": "Ratio-Corrected Demosaicing: sharp edges, low zippering and false color"},
            {"name": "amaze", "domain": "Bayer CFA", "default": "max (low/mid ISO)", "notes": "Aliasing Minimization & Zipper Elimination with chromatic median suppression"},
            {"name": "lmmse", "domain": "Bayer CFA", "default": "max (ISO >= 1600)", "notes": "Directional Linear MMSE optimal for noisy high-ISO RAWs"}
        ],
        "highlight_recovery": [
            {"name": "off", "notes": "No highlight reconstruction"},
            {"name": "clip", "notes": "Uniform neutral clip at minimum channel saturation"},
            {"name": "ratio", "notes": "Channel-ratio recovery with smooth convergence"},
            {"name": "inpaint-opposed", "default": "fast/normal", "notes": "Opposed chrominance recovery eliminating magenta clipped highlights"},
            {"name": "guided-laplacian", "default": "max", "notes": "Inpaint-opposed + iterative edge-guided Laplacian diffusion"}
        ],
        "denoise": [
            {"name": "off", "notes": "Disabled"},
            {"name": "fast", "default": "fast", "notes": "Generalized Anscombe VST + fast 2-level chroma/luma wavelet"},
            {"name": "wavelet", "default": "normal", "notes": "Generalized Anscombe VST + decoupled multiscale à trous BayesShrink/Garrote wavelet"},
            {"name": "wavelet-nlm", "default": "max", "notes": "GAT + 4-level chroma/luma wavelet + edge-aware patch Non-Local Means"}
        ],
        "tone_map": [
            {"name": "agx", "default": true, "notes": "Inset/outset log2 AgX curve with hue-stable highlight desaturation"},
            {"name": "sigmoid", "notes": "Generalized log-logistic sigmoid with luminance-ratio hue blend"},
            {"name": "filmic", "notes": "Smooth Hable-inspired filmic toe and shoulder"},
            {"name": "reinhard", "notes": "Extended luminance-preserving Reinhard operator"},
            {"name": "linear", "notes": "Direct linear clamp (calibration & linear workflows)"}
        ],
        "white_balance": ["camera", "auto", "gray-world", "shades-of-gray", "gray-edge", "robust-neutral"],
        "output_formats": ["jpeg", "png (8/16-bit)", "tiff (8/16/32f)", "avif", "webp"],
        "output_colorspaces": ["srgb", "display-p3", "adobe-rgb", "rec2020", "linear-rec2020", "linear-srgb"]
    });
    if json {
        println!("{}", serde_json::to_string_pretty(&data).unwrap());
    } else {
        println!("Luma v{ENGINE_VERSION} — Implemented Algorithms\n");
        println!("Working space:       Linear Rec.2020 (f32, D65) + OKLab/OKLCH");
        println!("Rendering modes:     natural (default), vivid");
        println!("Quality modes:       fast, normal (default), max");
        println!("Demosaicing:         bilinear, vng, rcd (default), amaze, lmmse  [bypassed for Linear DNG]");
        println!("Highlight recovery:  off, clip, ratio, inpaint-opposed (default), guided-laplacian");
        println!("Denoising:           off, fast, wavelet (default), wavelet-nlm");
        println!("Tone mapping:        agx (default), sigmoid, filmic, reinhard, linear (+ Guided Filter local adaptation)");
        println!("White balance:       camera (default), auto, gray-world, shades-of-gray, gray-edge, robust-neutral");
        println!("Output formats:      jpeg, png (8/16-bit), tiff (8/16/32f), avif, webp");
        println!("Output color spaces: srgb (default), display-p3, adobe-rgb, rec2020, linear-rec2020, linear-srgb");
    }
    Ok(())
}

pub fn cmd_presets(json: bool) -> Result<()> {
    let presets = Preset::all_presets();
    if json {
        println!("{}", serde_json::to_string_pretty(&presets).unwrap());
    } else {
        for p in &presets {
            println!(
                "{:<14} [mode: {:<7} strength: {:>3.0}]  {}",
                p.name,
                p.mode.as_str(),
                p.strength,
                p.description
            );
        }
    }
    Ok(())
}

/// Pure-Rust PATH binary lookup (works on minimal Linux systems without `which`).
fn find_in_path(bin: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(bin);
        if candidate.is_file() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if let Ok(md) = std::fs::metadata(&candidate) {
                    if (md.permissions().mode() & 0o111) != 0 {
                        return true;
                    }
                }
            }
            #[cfg(not(unix))]
            {
                return true;
            }
        }
    }
    false
}

fn detected_simd_features() -> Vec<&'static str> {
    let mut feats = Vec::new();
    #[cfg(target_arch = "aarch64")]
    {
        feats.push("neon");
    }
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        if std::arch::is_x86_feature_detected!("sse4.2") {
            feats.push("sse4.2");
        }
        if std::arch::is_x86_feature_detected!("avx2") {
            feats.push("avx2");
        }
        if std::arch::is_x86_feature_detected!("fma") {
            feats.push("fma");
        }
    }
    feats
}

fn target_libc_env() -> &'static str {
    if cfg!(target_env = "musl") {
        "musl (static)"
    } else if cfg!(target_env = "gnu") {
        "gnu (glibc)"
    } else if cfg!(target_os = "macos") {
        "darwin"
    } else if cfg!(target_env = "msvc") {
        "msvc"
    } else {
        "unknown"
    }
}

pub fn cmd_doctor(json: bool) -> Result<()> {
    let cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let dcraw_emu = find_in_path("dcraw_emu");
    let darktable_cli = find_in_path("darktable-cli");
    let exiftool = find_in_path("exiftool");
    let avifdec = find_in_path("avifdec");
    let simd = detected_simd_features();
    let libc_env = target_libc_env();
    let preset_dirs: Vec<String> = Preset::user_presets_dirs()
        .into_iter()
        .map(|p| p.display().to_string())
        .collect();

    let info = serde_json::json!({
        "engine_version": ENGINE_VERSION,
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "abi": libc_env,
        "simd": simd,
        "cpu_threads": cpus,
        "rayon_threads": rayon::current_num_threads(),
        "user_preset_dirs": preset_dirs,
        "decoders": ["native-dng (Bayer, Linear, Float, LJPEG SOF3+DRI, Deflate, Lossy JPEG, GainMap)", "rawler (DNG, ARW, CR2, CR3, NEF, RAF, RW2, ORF, PEF)"],
        "encoders": ["jpeg (with ICC+EXIF)", "png (8/16-bit + ICC)", "tiff (8/16/32f + ICC)", "avif (ravif)", "webp"],
        "optional_tools": {
            "dcraw_emu": dcraw_emu,
            "darktable_cli": darktable_cli,
            "exiftool": exiftool,
            "avifdec": avifdec
        }
    });
    if json {
        println!("{}", serde_json::to_string_pretty(&info).unwrap());
    } else {
        println!("Luma Doctor — v{ENGINE_VERSION}");
        println!(
            "Platform:        {} ({}, {})",
            std::env::consts::OS,
            std::env::consts::ARCH,
            libc_env
        );
        println!("SIMD features:   {}", if simd.is_empty() { "scalar".to_string() } else { simd.join(", ") });
        println!("CPU threads:     {cpus} (Rayon pool: {})", rayon::current_num_threads());
        println!("Decoders:        native-dng, rawler");
        println!("Encoders:        jpeg, png, tiff, avif, webp");
        if let Some(first_dir) = preset_dirs.first() {
            println!("User presets:    {first_dir}");
        }
        println!("External tools:  dcraw_emu={dcraw_emu}, darktable-cli={darktable_cli}, exiftool={exiftool}, avifdec={avifdec}");
    }
    Ok(())
}

/// Generate a realistic 12 MP (4000x3000) synthetic Bayer RGGB sensor image for reproducible CPU benchmarks.
fn make_synthetic_12mp_raw() -> RawImage {
    let w = 4000usize;
    let h = 3000usize;
    let mut data = vec![0u16; w * h];
    for y in 0..h {
        let fy = y as f32 / h as f32;
        for x in 0..w {
            let fx = x as f32 / w as f32;
            let wave = 0.5 + 0.3 * (fx * 24.0).sin() * (fy * 18.0).cos();
            let base = (0.08 + 0.55 * fy * wave).clamp(0.01, 0.98);
            let ch = match (y & 1, x & 1) {
                (0, 0) => base * 0.55,
                (0, 1) | (1, 0) => base,
                _ => base * 0.65,
            };
            data[y * w + x] = (512.0 + ch * 15800.0).round() as u16;
        }
    }
    let mut meta = RawMetadata::default();
    meta.make = Some("Luma".to_string());
    meta.model = Some("Synthetic 12MP Benchmark Sensor".to_string());
    meta.input_format = "Synthetic DNG".to_string();
    meta.raw_width = w;
    meta.raw_height = h;
    meta.bits_per_sample = 14;
    meta.iso = Some(400);
    meta.black_level = [512.0; 4];
    meta.white_level = [16383.0; 4];
    meta.as_shot_neutral = Some([0.55, 1.0, 0.65]);
    RawImage {
        data: RawData::U16(data),
        width: w,
        height: h,
        channels: 1,
        layout: SensorLayout::Bayer(CfaPattern::Rggb),
        metadata: meta,
    }
}

pub fn cmd_benchmark(file: Option<&Path>, runs: usize, json: bool) -> Result<()> {
    let runs = runs.max(1);
    let (raw, decode_ms, source_name) = if let Some(p) = file {
        let t0 = Instant::now();
        let r = decode_raw_file(p)?;
        let dms = t0.elapsed().as_secs_f64() * 1000.0;
        (r, dms, p.display().to_string())
    } else {
        (make_synthetic_12mp_raw(), 0.0, "synthetic-12mp (4000x3000 Bayer)".to_string())
    };

    let mut results = Vec::new();
    for qm in [QualityMode::Fast, QualityMode::Normal, QualityMode::Max] {
        let mut cfg = DevelopmentConfig::default();
        cfg.quality_mode = qm;
        let mut wall_times = Vec::with_capacity(runs);
        let mut last_timings = None;

        for _ in 0..runs {
            let t0 = Instant::now();
            let dev = develop_raw(&raw, &cfg, decode_ms)?;
            let t_enc = Instant::now();
            let _bytes = encode_image(&dev.image, &cfg.output, Some(&raw.metadata))?;
            let enc_ms = t_enc.elapsed().as_secs_f64() * 1000.0;
            let total = decode_ms + t0.elapsed().as_secs_f64() * 1000.0;
            wall_times.push(total);
            let mut tm = dev.report.timings;
            tm.encode_ms = enc_ms;
            tm.total_ms = total;
            last_timings = Some(tm);
        }
        wall_times.sort_by(|a, b| a.total_cmp(b));
        let median_ms = wall_times[wall_times.len() / 2];
        let p95_ms = wall_times[((wall_times.len() as f64 - 1.0) * 0.95).round() as usize];
        results.push(serde_json::json!({
            "quality_mode": qm.as_str(),
            "runs": runs,
            "median_ms": median_ms,
            "p95_ms": p95_ms,
            "breakdown": last_timings,
        }));
    }

    let report = serde_json::json!({
        "engine_version": ENGINE_VERSION,
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "threads": rayon::current_num_threads(),
        "source": source_name,
        "resolution": [raw.width, raw.height],
        "decode_ms": decode_ms,
        "modes": results,
    });

    if json {
        println!("{}", serde_json::to_string_pretty(&report).unwrap());
    } else {
        println!("Luma Benchmark — {} ({}x{}, {} threads)", source_name, raw.width, raw.height, rayon::current_num_threads());
        for entry in results {
            let mode = entry["quality_mode"].as_str().unwrap_or("");
            let med = entry["median_ms"].as_f64().unwrap_or(0.0);
            let p95 = entry["p95_ms"].as_f64().unwrap_or(0.0);
            let b = &entry["breakdown"];
            println!(
                "  {:<6}  median={:>7.1} ms  p95={:>7.1} ms  [prep={:.0} dm={:.0} hl={:.0} cal={:.0} dn={:.0} auto={:.0} tm={:.0} sty={:.0} det={:.0} out={:.0} enc={:.0}]",
                mode,
                med,
                p95,
                b["sensor_prep_ms"].as_f64().unwrap_or(0.0),
                b["demosaic_ms"].as_f64().unwrap_or(0.0),
                b["highlight_recovery_ms"].as_f64().unwrap_or(0.0),
                b["color_calibration_ms"].as_f64().unwrap_or(0.0),
                b["denoise_ms"].as_f64().unwrap_or(0.0),
                b["analysis_auto_ms"].as_f64().unwrap_or(0.0),
                b["tone_map_ms"].as_f64().unwrap_or(0.0),
                b["creative_style_ms"].as_f64().unwrap_or(0.0),
                b["detail_ms"].as_f64().unwrap_or(0.0),
                b["output_transform_ms"].as_f64().unwrap_or(0.0),
                b["encode_ms"].as_f64().unwrap_or(0.0),
            );
        }
    }
    Ok(())
}

pub fn cmd_serve(path: Option<&Path>, host: &str, port: u16, open_browser: bool) -> Result<()> {
    let target = match path {
        Some(p) => p.to_path_buf(),
        None => std::env::current_dir()?,
    };
    if !target.exists() {
        return Err(LumaError::InvalidParameter(format!(
            "Serve path does not exist: {}",
            target.display()
        )));
    }
    let (roots, initial_file) = if target.is_file() {
        let parent = target
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| Path::new(".").to_path_buf());
        (vec![parent], Some(target))
    } else {
        (vec![target], None)
    };

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| LumaError::Pipeline(format!("Async runtime init failed: {e}")))?;
    rt.block_on(luma_server::run_server(
        host,
        port,
        roots,
        initial_file,
        open_browser,
    ))
}
