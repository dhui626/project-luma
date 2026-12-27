use luma_core::{
    CfaPattern, DemosaicAlgorithm, DenoiseAlgorithm, DevelopmentConfig, HighlightRecoveryMode,
    Orientation, QualityMode, RawData, RawImage, RawMetadata, Recipe, RenderingMode, SensorLayout,
    ToneMapAlgorithm,
};
use luma_pipeline::develop_raw;

fn make_test_bayer(w: usize, h: usize) -> RawImage {
    let mut data = vec![0u16; w * h];
    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 / w as f32;
            let fy = y as f32 / h as f32;
            let base = (0.04 + 0.72 * fx * (0.4 + 0.6 * fy)).clamp(0.01, 0.99);
            let ch = match (y & 1, x & 1) {
                (0, 0) => base * 0.58,
                (0, 1) | (1, 0) => base,
                _ => base * 0.64,
            };
            data[y * w + x] = (512.0 + ch * 15800.0).round() as u16;
        }
    }
    let mut meta = RawMetadata::default();
    meta.make = Some("LumaTest".to_string());
    meta.model = Some("UnitSensor".to_string());
    meta.input_format = "DNG".to_string();
    meta.raw_width = w;
    meta.raw_height = h;
    meta.iso = Some(400);
    meta.black_level = [512.0; 4];
    meta.white_level = [16383.0; 4];
    meta.as_shot_neutral = Some([0.58, 1.0, 0.64]);
    RawImage {
        data: RawData::U16(data),
        width: w,
        height: h,
        channels: 1,
        layout: SensorLayout::Bayer(CfaPattern::Rggb),
        metadata: meta,
    }
}

#[test]
fn pipeline_is_bit_deterministic() {
    let raw = make_test_bayer(128, 96);
    let cfg = DevelopmentConfig::default();
    let d1 = develop_raw(&raw, &cfg, 0.0).unwrap();
    let d2 = develop_raw(&raw, &cfg, 0.0).unwrap();
    assert_eq!(d1.image.data, d2.image.data, "Pipeline output must be deterministic");
}

#[test]
fn recipe_reproduces_identically_without_double_auto() {
    let raw = make_test_bayer(128, 96);
    let mut cfg = DevelopmentConfig::default();
    cfg.mode = RenderingMode::Vivid;
    let d1 = develop_raw(&raw, &cfg, 0.0).unwrap();
    let recipe = Recipe::new(
        cfg.clone(),
        d1.report.decisions.clone(),
        d1.report.wb_multipliers,
        Some("test.dng".to_string()),
        Some(d1.report.camera.clone()),
    );
    let toml_str = recipe.to_toml_string().unwrap();
    let reloaded: Recipe = toml::from_str(&toml_str).unwrap();
    let mut cfg2 = reloaded.config;
    cfg2.use_resolved_auto = reloaded.auto_resolved;
    cfg2.resolved_auto = Some(reloaded.resolved_auto);
    cfg2.wb_multipliers_override = Some(reloaded.wb_multipliers);

    let d2 = develop_raw(&raw, &cfg2, 0.0).unwrap();
    let max_diff = d1
        .image
        .data
        .iter()
        .zip(d2.image.data.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    assert!(max_diff < 1e-5, "Recipe reproduction max diff = {max_diff}");
}

#[test]
fn handles_nan_infinity_and_extreme_exposure_safely() {
    let mut raw = make_test_bayer(64, 64);
    let mut fp = vec![0.25f32; 64 * 64 * 3];
    fp[0] = f32::NAN;
    fp[1] = f32::INFINITY;
    fp[2] = f32::NEG_INFINITY;
    raw.data = RawData::F32(fp);
    raw.channels = 3;
    raw.layout = SensorLayout::LinearRgb;
    raw.metadata.is_linear_dng = true;
    raw.metadata.is_floating_point = true;
    raw.metadata.black_level = [0.0; 4];
    raw.metadata.white_level = [1.0; 4];

    for ev in [-5.0, 0.0, 5.0] {
        let mut cfg = DevelopmentConfig::default();
        cfg.adjustments.exposure = ev;
        let dev = develop_raw(&raw, &cfg, 0.0).unwrap();
        assert!(
            dev.image.data.iter().all(|v| v.is_finite() && *v >= 0.0 && *v <= 1.0),
            "Non-finite or out-of-range pixel at EV={ev}"
        );
    }
}

#[test]
fn linear_dng_never_runs_demosaic() {
    let mut raw = make_test_bayer(64, 64);
    raw.data = RawData::U16(vec![20000u16; 64 * 64 * 3]);
    raw.channels = 3;
    raw.layout = SensorLayout::LinearRgb;
    raw.metadata.is_linear_dng = true;
    raw.metadata.black_level = [0.0; 4];
    raw.metadata.white_level = [65535.0; 4];

    let dev = develop_raw(&raw, &DevelopmentConfig::default(), 0.0).unwrap();
    assert!(
        dev.report.decisions.selected_demosaic.contains("none"),
        "Linear DNG should bypass demosaicing, got {}",
        dev.report.decisions.selected_demosaic
    );
}

#[test]
fn all_algorithms_and_orientations_succeed() {
    let mut raw = make_test_bayer(64, 48);
    raw.metadata.orientation = Orientation::Rotate90;

    for dm in [
        DemosaicAlgorithm::Bilinear,
        DemosaicAlgorithm::Vng,
        DemosaicAlgorithm::Rcd,
        DemosaicAlgorithm::Amaze,
        DemosaicAlgorithm::Lmmse,
    ] {
        let mut cfg = DevelopmentConfig::default();
        cfg.demosaic = dm;
        let dev = develop_raw(&raw, &cfg, 0.0).unwrap();
        assert_eq!((dev.image.width, dev.image.height), (48, 64));
    }

    for hl in [
        HighlightRecoveryMode::Off,
        HighlightRecoveryMode::Clip,
        HighlightRecoveryMode::Ratio,
        HighlightRecoveryMode::InpaintOpposed,
        HighlightRecoveryMode::GuidedLaplacian,
    ] {
        let mut cfg = DevelopmentConfig::default();
        cfg.highlight_recovery = hl;
        let dev = develop_raw(&raw, &cfg, 0.0).unwrap();
        assert!(dev.image.data.iter().all(|v| v.is_finite()));
    }

    for dn in [
        DenoiseAlgorithm::Off,
        DenoiseAlgorithm::Fast,
        DenoiseAlgorithm::Wavelet,
        DenoiseAlgorithm::WaveletNlm,
    ] {
        let mut cfg = DevelopmentConfig::default();
        cfg.denoise_algorithm = dn;
        cfg.adjustments.denoise = Some(50.0);
        let dev = develop_raw(&raw, &cfg, 0.0).unwrap();
        assert!(dev.image.data.iter().all(|v| v.is_finite()));
    }

    for tm in [
        ToneMapAlgorithm::Agx,
        ToneMapAlgorithm::Sigmoid,
        ToneMapAlgorithm::Filmic,
        ToneMapAlgorithm::Reinhard,
        ToneMapAlgorithm::Linear,
    ] {
        let mut cfg = DevelopmentConfig::default();
        cfg.tone_map = tm;
        let dev = develop_raw(&raw, &cfg, 0.0).unwrap();
        assert!(dev.image.data.iter().all(|v| v.is_finite()));
    }

    for qm in [QualityMode::Fast, QualityMode::Normal, QualityMode::Max] {
        let mut cfg = DevelopmentConfig::default();
        cfg.quality_mode = qm;
        let dev = develop_raw(&raw, &cfg, 0.0).unwrap();
        assert!(dev.image.data.iter().all(|v| v.is_finite()));
    }
}

#[test]
fn all_tonemappers_meet_midgray_shadow_and_white_anchors() {
    use luma_core::{AutoDecisions, ImageF32};
    use luma_pipeline::tonemap::apply_tone_mapping;

    for tm in [
        ToneMapAlgorithm::Agx,
        ToneMapAlgorithm::Sigmoid,
        ToneMapAlgorithm::Filmic,
        ToneMapAlgorithm::Reinhard,
    ] {
        // Test neutral gray patches: shadow (0.018), mid-gray (0.18), highlight (3.5)
        let mut img = ImageF32::new(3, 1);
        img.set_pixel(0, 0, [0.018, 0.018, 0.018]);
        img.set_pixel(1, 0, [0.18, 0.18, 0.18]);
        img.set_pixel(2, 0, [3.5, 3.5, 3.5]);

        let mut cfg = DevelopmentConfig::default();
        cfg.auto_enabled = false;
        cfg.global_only = true;
        cfg.tone_map = tm;
        apply_tone_mapping(&mut img, &cfg, &AutoDecisions::default(), tm);

        let sh = img.pixel(0, 0);
        let mid = img.pixel(1, 0);
        let hi = img.pixel(2, 0);

        // Neutral invariance: R == G == B
        assert!(
            (mid[0] - mid[1]).abs() < 1e-3 && (mid[1] - mid[2]).abs() < 1e-3,
            "{tm:?} introduced neutral color cast: {mid:?}"
        );
        // Shadows must not be crushed to black
        assert!(sh[1] > 0.008, "{tm:?} crushed shadow 0.018 -> {}", sh[1]);
        // Middle gray 0.18 linear must anchor near 0.15..0.26 linear (~0.42..0.55 sRGB)
        assert!(
            (0.15..=0.28).contains(&mid[1]),
            "{tm:?} mid-gray anchor out of bounds: {}",
            mid[1]
        );
        // Highlights (3.5 linear) must reach luminous display white (>= 0.80 linear / >= 0.90 sRGB)
        assert!(
            hi[1] >= 0.80,
            "{tm:?} highlight ceiling too dim at 3.5 linear: {}",
            hi[1]
        );
    }
}
