pub mod analysis;
pub mod auto;
pub mod demosaic;
pub mod denoise;
pub mod detail;
pub mod highlight;
pub mod sensor;
pub mod style;
pub mod tonemap;
pub mod wb;

use luma_color::{
    apply_output_oetf, build_camera_transform, gamut_map_rec2020_to_target,
};
use luma_core::{
    AutoDecisions, DemosaicAlgorithm, DenoiseAlgorithm, DevelopmentConfig, DevelopmentReport,
    HighlightRecoveryMode, ImageF32, OutputColorSpace, QualityMode, RawImage, ResizeSpec, Result,
    StageTimings, ToggleAuto, ToneMapAlgorithm, ENGINE_VERSION,
};
use rayon::prelude::*;
use std::time::Instant;

/// Result of running the full Luma development pipeline.
#[derive(Debug, Clone)]
pub struct DevelopedImage {
    /// Final output image in target `OutputColorSpace` with OETF applied (values in [0, 1], or linear for linear spaces), oriented & resized.
    pub image: ImageF32,
    /// Full diagnostic report with real measured analysis, decisions, and per-stage timings.
    pub report: DevelopmentReport,
}

/// Cached intermediate state after decode + demosaic + color calibration (for fast <100ms Web UI preview updates).
#[derive(Debug, Clone)]
pub struct PipelineCache {
    /// Linear Rec.2020 scene-referred full-res or proxy image before denoising/tone-mapping.
    pub linear_rec2020: ImageF32,
    /// Estimated camera noise level (sigma in [0, 1] linear domain).
    pub sensor_noise_sigma: f32,
    /// Camera WB multipliers used to construct this linear image.
    pub base_wb: [f32; 3],
    /// Camera-native metadata & dimensions.
    pub raw_width: usize,
    pub raw_height: usize,
    pub sensor_layout: String,
    pub metadata: luma_core::RawMetadata,
}

/// Execute the complete development pipeline on a decoded `RawImage`.
pub fn develop_raw(
    raw: &RawImage,
    config: &DevelopmentConfig,
    decode_ms: f64,
) -> Result<DevelopedImage> {
    config.validate()?;
    let t_total = Instant::now();
    let mut timings = StageTimings {
        decode_ms,
        ..Default::default()
    };

    // ---------------------------------------------------------------------
    // Stage 1: Sensor Preprocessing (Linearization, Black/White, Crop, HotPixel, GainMap/Vignette)
    // ---------------------------------------------------------------------
    let t0 = Instant::now();
    let mut prepped = sensor::preprocess_sensor(raw, config)?;
    timings.sensor_prep_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // ---------------------------------------------------------------------
    // Stage 2: White Balance Estimation & Camera Calibration Matrix
    // ---------------------------------------------------------------------
    let t_wb = Instant::now();
    let wb_mult = wb::resolve_white_balance(&prepped, &raw.metadata, config);
    let manual_cct_tint = match (config.adjustments.temperature, config.adjustments.tint) {
        (Some(k), Some(t)) => Some((k, t)),
        (Some(k), None) => Some((k, 0.0)),
        (None, Some(t)) => {
            // Compute base CCT first, then apply tint offset
            let base_tf = build_camera_transform(&raw.metadata, Some(wb_mult), None, 0.0, 1.0);
            Some((base_tf.scene_cct_k, t))
        }
        (None, None) => None,
    };

    // Adaptation degree: in Natural mode with auto WB we preserve gentle warmth/coolness; full adaptation for calibration/manual
    let adaptation_degree = if config.calibration_passthrough || manual_cct_tint.is_some() {
        1.0
    } else {
        match config.mode {
            luma_core::RenderingMode::Natural => 0.92,
            luma_core::RenderingMode::Vivid => 0.97,
        }
    };

    let color_tf = build_camera_transform(
        &raw.metadata,
        Some(wb_mult),
        manual_cct_tint,
        config.adjustments.warmth,
        adaptation_degree,
    );

    // Apply white balance multipliers in camera sensor space BEFORE highlight recovery & demosaicing
    // (critical so green/red/blue ratios match neutral white for RCD/AMaZE & Inpaint-Opposed!).
    let clip_thresholds = sensor::apply_wb_to_prepped(&mut prepped, color_tf.wb_multipliers);
    timings.color_calibration_ms = t_wb.elapsed().as_secs_f64() * 1000.0;

    // ---------------------------------------------------------------------
    // Stage 3: Highlight Reconstruction (sensor / pre-demosaic or linear RGB domain)
    // ---------------------------------------------------------------------
    let t_hl = Instant::now();
    let hl_mode = match config.highlight_recovery {
        HighlightRecoveryMode::Auto => match config.quality_mode {
            QualityMode::Fast => HighlightRecoveryMode::InpaintOpposed,
            QualityMode::Normal => HighlightRecoveryMode::InpaintOpposed,
            QualityMode::Max => HighlightRecoveryMode::GuidedLaplacian,
        },
        other => other,
    };
    let hl_name = highlight::mode_name(hl_mode).to_string();

    // ---------------------------------------------------------------------
    // Stage 4: Demosaicing (Bayer CFA only; bypassed automatically for Linear DNG!)
    // ---------------------------------------------------------------------
    let iso_est = raw.metadata.iso.unwrap_or(200);
    let demosaic_alg = match config.demosaic {
        DemosaicAlgorithm::Auto => match config.quality_mode {
            QualityMode::Fast => DemosaicAlgorithm::Auto,
            QualityMode::Normal => DemosaicAlgorithm::Rcd,
            QualityMode::Max => {
                if iso_est >= 1600 {
                    DemosaicAlgorithm::Lmmse
                } else {
                    DemosaicAlgorithm::Amaze
                }
            }
        },
        other => other,
    };
    let demosaic_name = if prepped.layout.is_mosaic() {
        if demosaic_alg == DemosaicAlgorithm::Auto && config.quality_mode == QualityMode::Fast {
            "fast-ha".to_string()
        } else {
            demosaic::algorithm_name(demosaic_alg).to_string()
        }
    } else {
        "none (linear)".to_string()
    };

    // For CFA mosaics, run fast mosaic-level highlight flag tracking, demosaic, then full RGB highlight recovery
    let t_dm_start = Instant::now();
    let mut rgb_cam = if prepped.layout.is_mosaic() {
        demosaic::demosaic_sensor_with_quality(&prepped, demosaic_alg, config.quality_mode)?
    } else {
        prepped.to_linear_rgb_image()
    };
    timings.demosaic_ms = t_dm_start.elapsed().as_secs_f64() * 1000.0;

    // Lateral Chromatic Aberration correction (when enabled or Auto in Normal/Max on CFA sensors)
    if prepped.layout.is_mosaic()
        && !config.calibration_passthrough
        && (config.chromatic_aberration == ToggleAuto::On
            || (config.chromatic_aberration == ToggleAuto::Auto
                && config.quality_mode == QualityMode::Max))
    {
        demosaic::suppress_lateral_ca(&mut rgb_cam);
    }

    // Highlight reconstruction on WB-scaled camera RGB using exact per-channel sensor clip thresholds
    let t_hl2 = Instant::now();
    if !config.calibration_passthrough {
        highlight::reconstruct_highlights(&mut rgb_cam, clip_thresholds, hl_mode);
    }
    timings.highlight_recovery_ms = t_hl2.elapsed().as_secs_f64() * 1000.0;
    let _ = t_hl;

    // ---------------------------------------------------------------------
    // Stage 5: Camera RGB -> Scene-Referred Linear Rec.2020 (D65)
    // ---------------------------------------------------------------------
    let t_mat = Instant::now();
    let mat = color_tf.wb_cam_to_rec2020;
    let baseline_gain = if config.calibration_passthrough {
        1.0f32
    } else {
        2.0f32.powf(raw.metadata.baseline_exposure.clamp(-3.0, 3.0))
    };
    rgb_cam.data.par_chunks_mut(3).for_each(|px| {
        let out = mat.mul_vec([px[0], px[1], px[2]]);
        px[0] = out[0] * baseline_gain;
        px[1] = out[1] * baseline_gain;
        px[2] = out[2] * baseline_gain;
    });
    let mut img_rec2020 = rgb_cam;
    timings.color_calibration_ms += t_mat.elapsed().as_secs_f64() * 1000.0;

    // ---------------------------------------------------------------------
    // Stage 6: Scene-Referred Image Analysis & Automatic Decision Engine
    // ---------------------------------------------------------------------
    let t_an = Instant::now();
    let mut analysis = analysis::analyze_scene(
        &img_rec2020,
        &raw.metadata,
        color_tf.scene_cct_k,
        color_tf.scene_duv,
    );

    let mut decisions = if config.use_resolved_auto {
        config.resolved_auto.clone().unwrap_or_default()
    } else if config.calibration_passthrough || !config.auto_enabled {
        AutoDecisions {
            selected_demosaic: demosaic_name.clone(),
            selected_highlight_recovery: hl_name.clone(),
            selected_denoise: denoise::algorithm_name(config.denoise_algorithm).to_string(),
            selected_tone_map: tonemap::algorithm_name(config.tone_map).to_string(),
            ..Default::default()
        }
    } else {
        auto::decide_development(
            &img_rec2020,
            &analysis,
            &raw.metadata,
            config,
            &demosaic_name,
            &hl_name,
        )
    };
    decisions.selected_demosaic = demosaic_name;
    decisions.selected_highlight_recovery = hl_name;
    analysis.estimated_cct_k = color_tf.scene_cct_k;
    analysis.estimated_tint_duv = color_tf.scene_duv;
    timings.analysis_auto_ms = t_an.elapsed().as_secs_f64() * 1000.0;

    // ---------------------------------------------------------------------
    // Stage 7: Physically Grounded Denoising (Linear Rec.2020)
    // ---------------------------------------------------------------------
    let t_dn = Instant::now();
    let dn_alg = match config.denoise_algorithm {
        DenoiseAlgorithm::Auto => match config.quality_mode {
            QualityMode::Fast => DenoiseAlgorithm::Fast,
            QualityMode::Normal => DenoiseAlgorithm::Wavelet,
            QualityMode::Max => DenoiseAlgorithm::WaveletNlm,
        },
        other => other,
    };
    decisions.selected_denoise = denoise::algorithm_name(dn_alg).to_string();

    if !config.calibration_passthrough && dn_alg != DenoiseAlgorithm::Off {
        let (luma_str, chroma_str) = match config.adjustments.denoise {
            Some(v) if v <= 0.0 => (0.0, 0.0),
            Some(v) => {
                let s = (v / 100.0).clamp(0.0, 1.0);
                (s, (s * 1.35).min(1.0))
            }
            None => (decisions.denoise_luma_strength, decisions.denoise_chroma_strength),
        };
        if luma_str > 0.01 || chroma_str > 0.01 {
            denoise::denoise_linear_rec2020(
                &mut img_rec2020,
                &raw.metadata,
                analysis.estimated_noise_sigma,
                luma_str,
                chroma_str,
                dn_alg,
            );
        }
    }
    timings.denoise_ms = t_dn.elapsed().as_secs_f64() * 1000.0;

    // ---------------------------------------------------------------------
    // Stage 8: Exposure, Local Adaptation & Global Tone Mapping
    // ---------------------------------------------------------------------
    let t_tm = Instant::now();
    let tm_alg = match config.tone_map {
        ToneMapAlgorithm::Auto => ToneMapAlgorithm::Agx,
        other => other,
    };
    decisions.selected_tone_map = tonemap::algorithm_name(tm_alg).to_string();

    if !config.calibration_passthrough {
        tonemap::apply_tone_mapping(&mut img_rec2020, config, &decisions, tm_alg);
    } else if config.adjustments.exposure.abs() > 1e-5 {
        let gain = 2.0f32.powf(config.adjustments.exposure);
        img_rec2020.data.par_iter_mut().for_each(|v| *v *= gain);
    }
    timings.tone_map_ms = t_tm.elapsed().as_secs_f64() * 1000.0;

    // ---------------------------------------------------------------------
    // Stage 9: Creative Rendering Engine (Natural / Vivid in OKLab/OKLCH)
    // ---------------------------------------------------------------------
    let t_st = Instant::now();
    if !config.calibration_passthrough {
        style::apply_creative_rendering(&mut img_rec2020, config, &decisions);
    }
    timings.creative_style_ms = t_st.elapsed().as_secs_f64() * 1000.0;

    // ---------------------------------------------------------------------
    // Stage 10: Detail Rendering & Noise-Aware Sharpening
    // ---------------------------------------------------------------------
    let t_dt = Instant::now();
    if !config.calibration_passthrough {
        detail::apply_detail_rendering(
            &mut img_rec2020,
            config,
            &decisions,
            analysis.estimated_noise_sigma,
        );
    }
    timings.detail_ms = t_dt.elapsed().as_secs_f64() * 1000.0;

    // ---------------------------------------------------------------------
    // Stage 11: Orientation, Resize, Gamut Mapping & Output OETF
    // ---------------------------------------------------------------------
    let t_out = Instant::now();
    let mut oriented = img_rec2020.apply_orientation(raw.metadata.orientation);

    if let Some(spec) = config.output.resize {
        let (tw, th) = compute_resize_dims(
            oriented.width,
            oriented.height,
            spec,
            config.output.allow_upscale,
        );
        if tw != oriented.width || th != oriented.height {
            oriented = oriented.resize_lanczos3(tw, th);
        }
    }

    let target_space = config.output.color_space;
    let is_linear_out = matches!(
        target_space,
        OutputColorSpace::LinearRec2020 | OutputColorSpace::LinearSrgb
    );
    let use_gamut_map = !config.calibration_passthrough && !is_linear_out;

    oriented.data.par_chunks_mut(3).for_each(|px| {
        let lin_target = if use_gamut_map {
            gamut_map_rec2020_to_target([px[0], px[1], px[2]], target_space)
        } else {
            let v = luma_color::rec2020_to_target_linear([px[0], px[1], px[2]], target_space);
            if is_linear_out {
                [v[0].max(0.0), v[1].max(0.0), v[2].max(0.0)]
            } else {
                [
                    v[0].clamp(0.0, 1.0),
                    v[1].clamp(0.0, 1.0),
                    v[2].clamp(0.0, 1.0),
                ]
            }
        };
        px[0] = apply_output_oetf(lin_target[0], target_space);
        px[1] = apply_output_oetf(lin_target[1], target_space);
        px[2] = apply_output_oetf(lin_target[2], target_space);
    });
    timings.output_transform_ms = t_out.elapsed().as_secs_f64() * 1000.0;
    timings.total_ms = decode_ms + t_total.elapsed().as_secs_f64() * 1000.0;

    let report = DevelopmentReport {
        engine_version: ENGINE_VERSION.to_string(),
        camera: raw.metadata.camera_display_name(),
        input_format: raw.metadata.input_format.clone(),
        sensor_layout: raw.layout.display_name(),
        input_resolution: [raw.width, raw.height],
        output_resolution: [oriented.width, oriented.height],
        iso: raw.metadata.iso,
        rendering_mode: config.mode,
        quality_mode: config.quality_mode,
        color_space: target_space,
        wb_multipliers: color_tf.wb_multipliers,
        analysis,
        decisions,
        timings,
    };

    Ok(DevelopedImage {
        image: oriented,
        report,
    })
}

/// Build a reduced-resolution proxy `PipelineCache` once for ultra-fast interactive Web UI slider updates (<100 ms).
pub fn build_preview_cache(raw: &RawImage, max_edge: usize) -> Result<PipelineCache> {
    let mut fast_cfg = DevelopmentConfig::default();
    fast_cfg.quality_mode = QualityMode::Fast;
    let mut prepped = sensor::preprocess_sensor(raw, &fast_cfg)?;
    let base_wb = wb::resolve_white_balance(&prepped, &raw.metadata, &fast_cfg);
    let tf = build_camera_transform(&raw.metadata, Some(base_wb), None, 0.0, 1.0);
    let clip = sensor::apply_wb_to_prepped(&mut prepped, tf.wb_multipliers);
    let mut rgb_cam = if prepped.layout.is_mosaic() {
        demosaic::demosaic_sensor_with_quality(
            &prepped,
            DemosaicAlgorithm::Auto,
            QualityMode::Fast,
        )?
    } else {
        prepped.to_linear_rgb_image()
    };
    highlight::reconstruct_highlights(&mut rgb_cam, clip, HighlightRecoveryMode::InpaintOpposed);

    // Downsample before linear matrix for fast proxy cache
    let max_dim = rgb_cam.width.max(rgb_cam.height);
    let mut proxy = if max_dim > max_edge {
        let scale = max_edge as f32 / max_dim as f32;
        let tw = ((rgb_cam.width as f32 * scale).round() as usize).max(1);
        let th = ((rgb_cam.height as f32 * scale).round() as usize).max(1);
        rgb_cam.downsample_box(tw, th)
    } else {
        rgb_cam
    };

    let mat = tf.wb_cam_to_rec2020;
    let baseline_gain = 2.0f32.powf(raw.metadata.baseline_exposure.clamp(-3.0, 3.0));
    proxy.data.par_chunks_mut(3).for_each(|px| {
        let out = mat.mul_vec([px[0], px[1], px[2]]);
        px[0] = out[0] * baseline_gain;
        px[1] = out[1] * baseline_gain;
        px[2] = out[2] * baseline_gain;
    });

    let noise_sigma = analysis::estimate_noise_mad(&proxy, &raw.metadata);
    Ok(PipelineCache {
        linear_rec2020: proxy,
        sensor_noise_sigma: noise_sigma,
        base_wb: tf.wb_multipliers,
        raw_width: raw.width,
        raw_height: raw.height,
        sensor_layout: raw.layout.display_name(),
        metadata: raw.metadata.clone(),
    })
}

/// Re-render a cached proxy image with updated photographic adjustments in milliseconds (<50-100 ms).
pub fn develop_from_cache(
    cache: &PipelineCache,
    config: &DevelopmentConfig,
) -> Result<DevelopedImage> {
    config.validate()?;
    let t_total = Instant::now();
    let mut timings = StageTimings::default();

    let mut img = cache.linear_rec2020.clone();

    // Apply relative WB / temperature / tint / warmth shift cleanly in Rec.2020 via ratio of camera transforms
    let manual_cct_tint = match (config.adjustments.temperature, config.adjustments.tint) {
        (Some(k), Some(t)) => Some((k, t)),
        (Some(k), None) => Some((k, 0.0)),
        (None, Some(t)) => {
            let base = build_camera_transform(&cache.metadata, Some(cache.base_wb), None, 0.0, 1.0);
            Some((base.scene_cct_k, t))
        }
        (None, None) => None,
    };
    let base_tf = build_camera_transform(&cache.metadata, Some(cache.base_wb), None, 0.0, 1.0);
    let new_tf = build_camera_transform(
        &cache.metadata,
        Some(cache.base_wb),
        manual_cct_tint,
        config.adjustments.warmth,
        0.95,
    );
    if manual_cct_tint.is_some() || config.adjustments.warmth.abs() > 1e-4 {
        let ratio = [
            new_tf.wb_multipliers[0] / base_tf.wb_multipliers[0].max(1e-5),
            new_tf.wb_multipliers[1] / base_tf.wb_multipliers[1].max(1e-5),
            new_tf.wb_multipliers[2] / base_tf.wb_multipliers[2].max(1e-5),
        ];
        // Transform Rec.2020 -> Cam -> WB ratio -> Rec.2020
        let m_base = luma_color::Mat3::from_f32(base_tf.wb_cam_to_rec2020.0);
        let m_new = luma_color::Mat3::from_f32(new_tf.wb_cam_to_rec2020.0);
        if let Some(inv_base) = m_base.invert() {
            let delta = m_new
                .mul(luma_color::Mat3::diag([
                    ratio[0] as f64,
                    ratio[1] as f64,
                    ratio[2] as f64,
                ]))
                .mul(inv_base)
                .to_f32();
            img.data.par_chunks_mut(3).for_each(|px| {
                let o = delta.mul_vec([px[0], px[1], px[2]]);
                px[0] = o[0];
                px[1] = o[1];
                px[2] = o[2];
            });
        }
    }

    let t_an = Instant::now();
    let mut analysis = analysis::analyze_scene(
        &img,
        &cache.metadata,
        new_tf.scene_cct_k,
        new_tf.scene_duv,
    );
    analysis.estimated_noise_sigma = cache.sensor_noise_sigma;
    let decisions = if config.use_resolved_auto {
        config.resolved_auto.clone().unwrap_or_default()
    } else if !config.auto_enabled {
        AutoDecisions::default()
    } else {
        auto::decide_development(
            &img,
            &analysis,
            &cache.metadata,
            config,
            "rcd",
            "inpaint-opposed",
        )
    };
    timings.analysis_auto_ms = t_an.elapsed().as_secs_f64() * 1000.0;

    // Fast denoise on proxy if requested
    let t_dn = Instant::now();
    let (luma_str, chroma_str) = match config.adjustments.denoise {
        Some(v) if v <= 0.0 => (0.0, 0.0),
        Some(v) => {
            let s = (v / 100.0).clamp(0.0, 1.0);
            (s, (s * 1.35).min(1.0))
        }
        None => (decisions.denoise_luma_strength, decisions.denoise_chroma_strength),
    };
    if luma_str > 0.05 || chroma_str > 0.05 {
        denoise::denoise_linear_rec2020(
            &mut img,
            &cache.metadata,
            cache.sensor_noise_sigma,
            luma_str,
            chroma_str,
            DenoiseAlgorithm::Fast,
        );
    }
    timings.denoise_ms = t_dn.elapsed().as_secs_f64() * 1000.0;

    let t_tm = Instant::now();
    let tm_alg = match config.tone_map {
        ToneMapAlgorithm::Auto => ToneMapAlgorithm::Agx,
        other => other,
    };
    tonemap::apply_tone_mapping(&mut img, config, &decisions, tm_alg);
    timings.tone_map_ms = t_tm.elapsed().as_secs_f64() * 1000.0;

    let t_st = Instant::now();
    style::apply_creative_rendering(&mut img, config, &decisions);
    timings.creative_style_ms = t_st.elapsed().as_secs_f64() * 1000.0;

    let t_dt = Instant::now();
    detail::apply_detail_rendering(&mut img, config, &decisions, cache.sensor_noise_sigma);
    timings.detail_ms = t_dt.elapsed().as_secs_f64() * 1000.0;

    let t_out = Instant::now();
    let mut oriented = img.apply_orientation(cache.metadata.orientation);
    let target_space = config.output.color_space;
    oriented.data.par_chunks_mut(3).for_each(|px| {
        let lin = gamut_map_rec2020_to_target([px[0], px[1], px[2]], target_space);
        px[0] = apply_output_oetf(lin[0], target_space);
        px[1] = apply_output_oetf(lin[1], target_space);
        px[2] = apply_output_oetf(lin[2], target_space);
    });
    timings.output_transform_ms = t_out.elapsed().as_secs_f64() * 1000.0;
    timings.total_ms = t_total.elapsed().as_secs_f64() * 1000.0;

    let report = DevelopmentReport {
        engine_version: ENGINE_VERSION.to_string(),
        camera: cache.metadata.camera_display_name(),
        input_format: cache.metadata.input_format.clone(),
        sensor_layout: cache.sensor_layout.clone(),
        input_resolution: [cache.raw_width, cache.raw_height],
        output_resolution: [oriented.width, oriented.height],
        iso: cache.metadata.iso,
        rendering_mode: config.mode,
        quality_mode: config.quality_mode,
        color_space: target_space,
        wb_multipliers: new_tf.wb_multipliers,
        analysis,
        decisions,
        timings,
    };

    Ok(DevelopedImage {
        image: oriented,
        report,
    })
}

pub fn compute_resize_dims(
    src_w: usize,
    src_h: usize,
    spec: ResizeSpec,
    allow_upscale: bool,
) -> (usize, usize) {
    let sw = src_w as f64;
    let sh = src_h as f64;
    let scale = match spec {
        ResizeSpec::LongEdge(max_e) => {
            let long = sw.max(sh);
            (max_e as f64) / long.max(1.0)
        }
        ResizeSpec::FitBox { width, height } => {
            ((width as f64) / sw.max(1.0)).min((height as f64) / sh.max(1.0))
        }
    };
    let final_scale = if allow_upscale { scale } else { scale.min(1.0) };
    let tw = (sw * final_scale).round().max(1.0) as usize;
    let th = (sh * final_scale).round().max(1.0) as usize;
    (tw, th)
}
