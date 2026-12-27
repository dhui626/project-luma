use crate::tonemap;
use luma_color::rec2020_luma;
use luma_core::{
    AutoDecisions, DevelopmentConfig, ImageF32, QualityMode, RawMetadata, RenderingMode,
    SceneAnalysis, ToneMapAlgorithm,
};

/// Automatic Development Decision Engine (Section 9).
///
/// Computes bounded, scene-aware photographic parameters respecting lighting atmosphere
/// (night stays dark, sunsets stay warm, snow stays bright, silhouettes stay silhouettes)
/// and runs compact reduced-resolution candidate evaluation in Normal/Max modes.
pub fn decide_development(
    img_rec2020: &ImageF32,
    a: &SceneAnalysis,
    meta: &RawMetadata,
    config: &DevelopmentConfig,
    demosaic_name: &str,
    hl_name: &str,
) -> AutoDecisions {
    let iso = meta.iso.unwrap_or(200) as f32;
    let exp_bias = meta.exposure_bias_ev.unwrap_or(0.0) as f32;

    // 1. Scene-aware exposure metering using blended geometric log-mean & median
    //    (prevents sky-dominated or shadow-dominated scenes like Sony A7S from fooling pure median metering!).
    let meter_luma = (0.55 * a.log_mean_luma + 0.45 * a.p50_luma).max(0.004);

    let target_meter = match a.scene_class.as_str() {
        "night" => 0.026,        // keep night skies genuinely dark and clean!
        "low-key" => 0.068,
        "sunset-warm" => 0.175,
        "high-key" => 0.540,     // keep snow / high-key bright & luminous (never battleship gray!)
        "fog-low-contrast" => 0.230,
        "backlit-hdr" => 0.200,
        "portrait" => 0.205,
        "indoor" => 0.190,
        _ => 0.205,              // crisp, balanced daylight anchor with healthy shadow readability
    };

    // Respect photographer's intentional exposure compensation partially
    let bias_shift = (exp_bias * 0.50).clamp(-1.0, 1.0);
    let desired_meter = (target_meter * 2.0f32.powf(bias_shift)).clamp(0.02, 0.72);
    let raw_ev = (desired_meter / meter_luma).log2();

    // Highlight-headroom ceiling: protect bright skies & sunlit clouds from clipping!
    // When sensor highlights are ALREADY clipping alongside dark foregrounds (e.g. Pixel 6 Pro sky+trees),
    // tighten headroom further and open shaded foregrounds via local adaptation rather than clipping clouds.
    let sky_dr_ratio = a.p99_luma / a.p50_luma.max(0.005);
    let hl_anchor = if sky_dr_ratio > 5.0 && a.highlight_clip_pct > 0.35 {
        1.16
    } else if sky_dr_ratio > 5.0 {
        1.48
    } else {
        1.85
    };
    let max_hl_ev = if a.highlight_clip_pct > 2.5 {
        0.45
    } else {
        (hl_anchor / a.p99_luma.max(0.05)).log2().clamp(-1.2, 2.3)
    };

    // Noise & scene ceiling: strictly cap night scenes so dark skies don't brighten into static!
    let max_scene_ev = match a.scene_class.as_str() {
        "night" => 0.45,
        "low-key" => 0.85,
        _ => {
            if a.estimated_noise_sigma > 0.015 {
                1.20
            } else if a.estimated_noise_sigma > 0.008 {
                1.70
            } else {
                2.35
            }
        }
    };
    let min_scene_ev = if a.scene_class == "high-key" {
        -0.15 // Never drag high-key snow down into gray!
    } else if a.p50_luma > 0.24 && a.p99_luma < 1.45 {
        // Bright neutral daylight scenes (e.g. sunlit ColorChecker/concrete): prevent over-darkening whites!
        (0.92 / a.p99_luma.max(0.1)).log2().clamp(-0.45, -0.05)
    } else {
        -1.6
    };

    let base_ev = raw_ev
        .min(max_hl_ev)
        .min(max_scene_ev)
        .clamp(min_scene_ev, 2.35)
        * 0.88;

    // 2. Dynamic range, highlight compression, shadow lift & grounded black point
    let dr_excess = (a.dynamic_range_ev - 6.2).clamp(0.0, 7.0);
    let post_ev_p99 = a.p99_luma * 2.0f32.powf(base_ev);
    let post_ev_p05 = a.p05_luma * 2.0f32.powf(base_ev);
    let post_ev_p01 = a.p01_luma * 2.0f32.powf(base_ev);

    let highlight_compression = if post_ev_p99 > 1.35 || a.highlight_clip_pct > 0.3 {
        (0.12 + 0.055 * dr_excess + 0.03 * a.highlight_clip_pct.min(5.0)).clamp(0.0, 0.65)
    } else {
        0.03
    };

    // Shadow protection: gently open mid-shadows on high-DR/backlit scenes while preserving grounded darks
    let dark_shadow_need = if post_ev_p05 < 0.022 {
        ((0.022 - post_ev_p05) / 0.022).clamp(0.0, 1.0) * 0.16
    } else {
        0.0
    };
    let shadow_lift = match a.scene_class.as_str() {
        "night" | "low-key" => 0.0,
        "backlit-hdr" => (0.20 + 0.05 * dr_excess + dark_shadow_need).clamp(0.0, 0.50),
        "high-key" => 0.02,
        _ => (0.03 + 0.032 * dr_excess + dark_shadow_need).clamp(0.0, 0.32),
    };

    // Ground the black point cleanly ONLY when p01 sits noticeably above deep black (eliminates milky
    // veiling haze on elevated scenes like Pixel 6 Pro / Ricoh GR; our smooth C1 toe prevents shadow crush!).
    let black_point = if a.scene_class == "fog-low-contrast" {
        0.0
    } else if a.scene_class == "night" {
        ((post_ev_p01 - 0.002).max(0.0) * 0.60).clamp(0.0, 0.012)
    } else if post_ev_p01 > 0.014 {
        ((post_ev_p01 - 0.004) * 0.74).clamp(0.0, 0.036)
    } else if post_ev_p01 > 0.009 {
        ((post_ev_p01 - 0.004) * 0.55).clamp(0.0, 0.018)
    } else {
        0.0
    };

    // 3. Restrained content-adaptive local tone mapping (Guided Filter)
    let local_adaptation_strength = if config.global_only {
        0.0
    } else {
        match a.scene_class.as_str() {
            "night" | "low-key" => (0.05 + 0.02 * dr_excess).clamp(0.0, 0.16),
            "fog-low-contrast" => 0.06,
            "high-key" => 0.06,
            "backlit-hdr" | "high-dr" => (0.24 + 0.06 * dr_excess).clamp(0.0, 0.48),
            "portrait" => (0.10 + 0.03 * dr_excess).clamp(0.0, 0.24),
            _ => (0.10 + 0.04 * dr_excess).clamp(0.0, 0.34),
        }
    };

    // 4. Adaptive contrast (respects scene DR so flat scenes gain subtle snap while HDR scenes don't crush)
    let contrast = if a.scene_class == "fog-low-contrast" {
        0.05
    } else if a.dynamic_range_ev < 6.5 {
        0.10
    } else if a.dynamic_range_ev > 10.5 {
        -0.06
    } else {
        0.02
    };

    // 5. Physically grounded denoising strengths (low-ISO clean images receive near-zero luma denoising!)
    let noise_norm = ((a.estimated_noise_sigma - 0.0022) / 0.018).clamp(0.0, 1.0);
    let iso_factor = ((iso / 200.0).max(1.0).log2() / 5.0).clamp(0.0, 1.0);
    let combined_noise = (0.65 * noise_norm + 0.35 * iso_factor).clamp(0.0, 1.0);

    let denoise_luma_strength = if combined_noise < 0.12 {
        0.0 // Clean low-ISO image: zero luma denoising!
    } else {
        (0.06 + 0.52 * combined_noise).clamp(0.0, 0.62)
    };
    let denoise_chroma_strength = if combined_noise < 0.08 {
        0.0 // Clean ISO 40-100 sensor: zero redundant chroma wavelet work!
    } else {
        (0.18 + 0.68 * combined_noise).clamp(0.0, 0.88)
    };

    // 6. Noise-aware adaptive capture sharpening
    let mode_sharp_bias = match config.mode {
        RenderingMode::Natural => 0.18,
        RenderingMode::Vivid => 0.26,
    };
    let sharpen_strength = (mode_sharp_bias * (1.0 - 0.65 * combined_noise)).clamp(0.06, 0.38);

    let mut base = AutoDecisions {
        exposure_ev: base_ev,
        contrast,
        highlight_compression,
        shadow_lift,
        black_point,
        local_adaptation_strength,
        denoise_luma_strength,
        denoise_chroma_strength,
        sharpen_strength,
        wb_adaptation_factor: if config.mode == RenderingMode::Natural {
            0.92
        } else {
            0.97
        },
        saturation_bias: 0.0,
        candidates_evaluated: 1,
        selected_demosaic: demosaic_name.to_string(),
        selected_highlight_recovery: hl_name.to_string(),
        selected_denoise: "wavelet".to_string(),
        selected_tone_map: "agx".to_string(),
    };

    // 7. Reduced-resolution candidate-based proxy optimization (Section 9.3) in Normal & Max modes
    if config.quality_mode != QualityMode::Fast && img_rec2020.width >= 32 && img_rec2020.height >= 32
    {
        let proxy_dim = 224.0f32;
        let max_d = img_rec2020.width.max(img_rec2020.height) as f32;
        let scale = (proxy_dim / max_d).min(1.0);
        let proxy = img_rec2020.downsample_box(
            (img_rec2020.width as f32 * scale).round().max(16.0) as usize,
            (img_rec2020.height as f32 * scale).round().max(16.0) as usize,
        );

        let deltas: &[(f32, f32, f32)] = match config.quality_mode {
            QualityMode::Normal => &[
                (0.0, 0.0, 0.0),
                (-0.22, 0.05, 0.03),
                (0.22, -0.04, 0.04),
            ],
            QualityMode::Max => &[
                (0.0, 0.0, 0.0),
                (-0.30, 0.06, 0.04),
                (-0.14, 0.03, 0.02),
                (0.16, -0.02, 0.04),
                (0.32, -0.05, 0.08),
            ],
            QualityMode::Fast => &[(0.0, 0.0, 0.0)],
        };

        let tm_alg = match config.tone_map {
            ToneMapAlgorithm::Auto => ToneMapAlgorithm::Agx,
            other => other,
        };

        let ev_cap = max_hl_ev.min(max_scene_ev).min(2.25);
        let mut best_score = f32::NEG_INFINITY;
        let mut best_dec = base.clone();
        for &(dev, dcont, dloc) in deltas {
            let mut cand = base.clone();
            cand.exposure_ev = (base.exposure_ev + dev).clamp(min_scene_ev, ev_cap);
            cand.contrast = (base.contrast + dcont).clamp(-0.3, 0.35);
            if !config.global_only {
                cand.local_adaptation_strength =
                    (base.local_adaptation_strength + dloc).clamp(0.0, 0.45);
            }
            let mut sim = proxy.clone();
            tonemap::apply_tone_mapping(&mut sim, config, &cand, tm_alg);
            let score = score_candidate_display(&sim, a, &cand);
            if score > best_score {
                best_score = score;
                best_dec = cand;
            }
        }
        best_dec.candidates_evaluated = deltas.len();
        base = best_dec;
    }

    base
}

/// Multi-objective perceptual quality heuristic for proxy candidate selection.
/// Avoids blind entropy/saturation maximization; rewards clean highlight roll-off,
/// uncrushed shadows, scene-appropriate midtone key, and natural tonal spread.
fn score_candidate_display(display_lin: &ImageF32, a: &SceneAnalysis, cand: &AutoDecisions) -> f32 {
    let n = display_lin.width * display_lin.height;
    if n == 0 {
        return -1e6;
    }
    let mut ys = Vec::with_capacity(n);
    let mut clipped_hi = 0usize;
    let mut crushed_lo = 0usize;
    for px in display_lin.data.chunks_exact(3) {
        // Approximate sRGB display lightness (~y^0.45) for perceptual evaluation
        let y = rec2020_luma([px[0].max(0.0), px[1].max(0.0), px[2].max(0.0)]);
        let yp = y.clamp(0.0, 1.0).powf(0.45);
        ys.push(yp);
        if px[0] > 0.975 || px[1] > 0.975 || px[2] > 0.975 {
            clipped_hi += 1;
        }
        if yp < 0.045 {
            crushed_lo += 1;
        }
    }
    ys.sort_unstable_by(|x, y| x.total_cmp(y));
    let pct = |p: f32| ys[((ys.len() as f32 - 1.0) * p).round() as usize];

    let p05 = pct(0.05);
    let p50 = pct(0.50);
    let p95 = pct(0.95);
    let hi_pct = 100.0 * clipped_hi as f32 / n as f32;
    let lo_pct = 100.0 * crushed_lo as f32 / n as f32;

    // Scene-appropriate display perceptual median target
    let target_med = match a.scene_class.as_str() {
        "night" => 0.20,
        "low-key" => 0.30,
        "high-key" => 0.78,
        "sunset-warm" => 0.46,
        _ => 0.49,
    };

    let med_err = (p50 - target_med).abs();
    let spread = p95 - p05;
    // Ideal display tonal spread (0.55..0.82); penalize both flat washout (<0.42) and harsh clipping
    let spread_score = if spread < 0.45 {
        -(0.45 - spread) * 2.5
    } else if spread > 0.86 {
        -(spread - 0.86) * 2.0
    } else {
        0.5 * spread
    };

    // Firmly penalize new highlight clipping (any channel > 0.975 linear)
    let excess_hi = (hi_pct - (a.highlight_clip_pct + 0.4)).max(0.0);
    let hi_penalty = excess_hi * 0.95;

    // Penalize excessive shadow crushing (except in genuine night/low-key scenes)
    let lo_limit = if a.scene_class == "night" || a.scene_class == "low-key" {
        35.0
    } else {
        3.5
    };
    let lo_penalty = (lo_pct - lo_limit).max(0.0) * 0.25;

    // Mild regularization favoring restrained local adaptation (prevents HDR look)
    let loc_reg = cand.local_adaptation_strength * cand.local_adaptation_strength * 0.8;

    spread_score - med_err * 2.8 - hi_penalty - lo_penalty - loc_reg
}
