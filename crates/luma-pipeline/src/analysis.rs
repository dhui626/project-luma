use luma_color::{oklab_to_oklch, rec2020_luma, rec2020_to_oklab};
use luma_core::{ImageF32, RawMetadata, SceneAnalysis};

/// Estimate sensor/image luminance noise standard deviation using Donoho's robust MAD estimator
/// on the diagonal HH Haar wavelet subband (immune to edges and smooth gradients).
pub fn estimate_noise_mad(img: &ImageF32, meta: &RawMetadata) -> f32 {
    // Prefer physical DNG NoiseProfile evaluated at midtone (~0.18) when present, cross-checked with image MAD
    let meta_sigma = meta.noise_profile.as_ref().and_then(|np| {
        if np.is_empty() {
            return None;
        }
        let mut v_sum = 0.0;
        for &(s, o) in np {
            v_sum += (s * 0.18 + o).max(0.0);
        }
        let sigma = (v_sum / np.len() as f64).sqrt() as f32;
        if sigma.is_finite() && sigma > 0.0 {
            Some(sigma)
        } else {
            None
        }
    });

    let w = img.width;
    let h = img.height;
    if w < 16 || h < 16 {
        return meta_sigma.unwrap_or(0.002);
    }

    // Sample HH wavelet coefficients across a deterministic grid (fast & thread-count deterministic!)
    let step = ((w.min(h)) / 128).max(2);
    let mut hh = Vec::with_capacity((w / step + 1) * (h / step + 1));
    let mut y = 1;
    while y + 1 < h {
        let mut x = 1;
        while x + 1 < w {
            let y00 = rec2020_luma(img.pixel(x, y));
            let y01 = rec2020_luma(img.pixel(x + 1, y));
            let y10 = rec2020_luma(img.pixel(x, y + 1));
            let y11 = rec2020_luma(img.pixel(x + 1, y + 1));
            // Only measure in valid non-clipped, non-zero patches
            if y00 > 0.005 && y00 < 0.90 {
                let d = (y00 - y01 - y10 + y11) * 0.5;
                hh.push(d.abs());
            }
            x += step;
        }
        y += step;
    }

    let img_sigma = if hh.len() >= 32 {
        hh.sort_unstable_by(|a, b| a.total_cmp(b));
        // Use 35th percentile (lower than median to bias toward flat patches, avoiding textures!)
        let idx = (hh.len() * 35) / 100;
        (hh[idx] / 0.454).clamp(0.0002, 0.25)
    } else {
        0.002
    };

    match meta_sigma {
        Some(ms) => 0.65 * ms + 0.35 * img_sigma,
        None => img_sigma,
    }
}

/// Analyze scene-referred Linear Rec.2020 image statistics on a fast deterministic proxy.
pub fn analyze_scene(
    img: &ImageF32,
    meta: &RawMetadata,
    cct_k: f32,
    duv: f32,
) -> SceneAnalysis {
    let noise_sigma = estimate_noise_mad(img, meta);

    // Deterministic proxy downsample (~384 px long edge)
    let max_d = img.width.max(img.height);
    let proxy = if max_d > 384 {
        let s = 384.0 / max_d as f32;
        img.downsample_box(
            (img.width as f32 * s).round().max(1.0) as usize,
            (img.height as f32 * s).round().max(1.0) as usize,
        )
    } else {
        img.clone()
    };

    let n = proxy.width * proxy.height;
    if n == 0 {
        return SceneAnalysis::default();
    }

    let mut lumas = Vec::with_capacity(n);
    let mut chromas = Vec::with_capacity(n);
    let mut log_sum = 0.0f64;
    let mut hl_clip = 0usize;
    let mut sh_clip = 0usize;
    let mut ch_clip = [0usize; 3];
    let mut skin_cnt = 0usize;
    let mut bright_r_sum = 0.0f64;
    let mut bright_b_sum = 0.0f64;

    for px in proxy.data.chunks_exact(3) {
        let r = px[0];
        let g = px[1];
        let b = px[2];
        let y = rec2020_luma([r, g, b]).max(0.0);
        lumas.push(y);
        log_sum += (y.max(1e-5) as f64).ln();
        if y > 0.12 {
            bright_r_sum += r.max(0.0) as f64;
            bright_b_sum += b.max(0.0) as f64;
        }

        if r >= 0.985 || g >= 0.985 || b >= 0.985 {
            hl_clip += 1;
        }
        if r >= 0.985 {
            ch_clip[0] += 1;
        }
        if g >= 0.985 {
            ch_clip[1] += 1;
        }
        if b >= 0.985 {
            ch_clip[2] += 1;
        }
        if y <= 0.0015 {
            sh_clip += 1;
        }

        // Perceptual chroma & skin-tone detection on tone-compressed proxy estimate
        let mapped = [
            (r / (r + 0.5)).clamp(0.0, 1.0),
            (g / (g + 0.5)).clamp(0.0, 1.0),
            (b / (b + 0.5)).clamp(0.0, 1.0),
        ];
        let lch = oklab_to_oklch(rec2020_to_oklab(mapped));
        chromas.push(lch[1]);
        let hue_deg = lch[2].to_degrees().rem_euclid(360.0);
        if (22.0..=68.0).contains(&hue_deg)
            && (0.025..=0.16).contains(&lch[1])
            && (0.28..=0.86).contains(&lch[0])
        {
            skin_cnt += 1;
        }
    }

    lumas.sort_unstable_by(|a, b| a.total_cmp(b));
    chromas.sort_unstable_by(|a, b| a.total_cmp(b));

    let pct = |v: &[f32], p: f32| -> f32 {
        let idx = ((v.len() as f32 - 1.0) * p).round().clamp(0.0, (v.len() - 1) as f32) as usize;
        v[idx]
    };

    let p01 = pct(&lumas, 0.01);
    let p05 = pct(&lumas, 0.05);
    let p10 = pct(&lumas, 0.10);
    let p50 = pct(&lumas, 0.50);
    let p90 = pct(&lumas, 0.90);
    let p95 = pct(&lumas, 0.95);
    let p99 = pct(&lumas, 0.99);
    let log_mean = (log_sum / n as f64).exp() as f32;

    // Effective dynamic range in EV between noise floor / p01 and p99
    let dr_floor = p01.max(noise_sigma * 1.5).max(1e-4);
    let dr_ev = (p99.max(dr_floor) / dr_floor).log2().clamp(1.0, 16.0);

    // Sobel edge density on log luminance
    let pw = proxy.width;
    let ph = proxy.height;
    let mut edge_sum = 0.0f64;
    let mut edge_n = 0usize;
    if pw >= 3 && ph >= 3 {
        for y in 1..(ph - 1) {
            for x in 1..(pw - 1) {
                let l = |xx: usize, yy: usize| -> f32 {
                    (rec2020_luma(proxy.pixel(xx, yy)).max(1e-4)).log2()
                };
                let gx = -l(x - 1, y - 1) + l(x + 1, y - 1) - 2.0 * l(x - 1, y)
                    + 2.0 * l(x + 1, y)
                    - l(x - 1, y + 1)
                    + l(x + 1, y + 1);
                let gy = -l(x - 1, y - 1) - 2.0 * l(x, y - 1) - l(x + 1, y - 1)
                    + l(x - 1, y + 1)
                    + 2.0 * l(x, y + 1)
                    + l(x + 1, y + 1);
                edge_sum += ((gx * gx + gy * gy).sqrt() as f64).min(8.0);
                edge_n += 1;
            }
        }
    }
    let edge_density = if edge_n > 0 {
        (edge_sum / edge_n as f64) as f32
    } else {
        0.5
    };

    let nf = n as f32;
    let hl_pct = 100.0 * (hl_clip as f32) / nf;
    let sh_pct = 100.0 * (sh_clip as f32) / nf;
    let mean_chroma = chromas.iter().sum::<f32>() / nf;
    let p95_chroma = pct(&chromas, 0.95);
    let skin_frac = (skin_cnt as f32) / nf;

    // Soft scene classification (explainable, bounded heuristics — never brittle hard rules)
    let iso = meta.iso.unwrap_or(200);
    let warm_rb_ratio = if bright_b_sum > 1e-3 {
        (bright_r_sum / bright_b_sum) as f32
    } else {
        1.0
    };
    let (scene_class, scene_confidence) = classify_scene(
        p05,
        p50,
        p95,
        p99,
        dr_ev,
        hl_pct,
        sh_pct,
        cct_k,
        mean_chroma,
        edge_density,
        skin_frac,
        warm_rb_ratio,
        iso,
    );

    SceneAnalysis {
        p01_luma: p01,
        p05_luma: p05,
        p10_luma: p10,
        p50_luma: p50,
        p90_luma: p90,
        p95_luma: p95,
        p99_luma: p99,
        log_mean_luma: log_mean,
        dynamic_range_ev: dr_ev,
        highlight_clip_pct: hl_pct,
        shadow_clip_pct: sh_pct,
        per_channel_clip_pct: [
            100.0 * ch_clip[0] as f32 / nf,
            100.0 * ch_clip[1] as f32 / nf,
            100.0 * ch_clip[2] as f32 / nf,
        ],
        estimated_noise_sigma: noise_sigma,
        estimated_cct_k: cct_k,
        estimated_tint_duv: duv,
        mean_chroma,
        p95_chroma,
        edge_density,
        skin_tone_fraction: skin_frac,
        scene_class,
        scene_confidence,
    }
}

#[allow(clippy::too_many_arguments)]
fn classify_scene(
    p05: f32,
    p50: f32,
    p95: f32,
    p99: f32,
    dr_ev: f32,
    hl_pct: f32,
    sh_pct: f32,
    cct_k: f32,
    mean_chroma: f32,
    edge_density: f32,
    skin_frac: f32,
    warm_rb_ratio: f32,
    iso: u32,
) -> (String, f32) {
    let ratio_95_50 = p95 / p50.max(1e-4);
    let ratio_95_05 = p95 / p05.max(1e-4);

    if (iso >= 1600 && p50 < 0.045) || (p50 < 0.025 && sh_pct > 25.0) {
        return ("night".to_string(), 0.85);
    }
    if p50 > 0.34 && p05 > 0.08 && mean_chroma < 0.055 {
        return ("high-key".to_string(), 0.82);
    }
    // Bimodal backlit / interior-window HDR: dark median with very bright highlights
    if (ratio_95_50 > 5.0 && p50 < 0.14 && p95 > 0.35)
        || (dr_ev > 9.5 && ratio_95_50 > 5.5 && (hl_pct > 0.5 || p99 > 0.80))
    {
        return ("backlit-hdr".to_string(), 0.80);
    }
    // Warm golden hour / sunset: strongly warm bright highlights or warm illuminant + colorful sky
    if (warm_rb_ratio > 1.55 && p95 > 0.25 && mean_chroma > 0.04)
        || (cct_k < 4000.0 && mean_chroma > 0.055 && p95 > 0.30)
    {
        return ("sunset-warm".to_string(), 0.76);
    }
    if p50 < 0.055 && p99 < 0.65 && sh_pct > 15.0 {
        return ("low-key".to_string(), 0.72);
    }
    // True fog / low-contrast haze requires genuinely narrow tonal range (< 2.5 EV between p05 and p95)
    if ratio_95_05 < 5.5 && dr_ev < 4.5 && edge_density < 0.35 && mean_chroma < 0.04 {
        return ("fog-low-contrast".to_string(), 0.70);
    }
    if skin_frac > 0.16 && dr_ev < 9.5 {
        return ("portrait".to_string(), 0.68);
    }
    if dr_ev > 9.0 {
        return ("high-dr".to_string(), 0.75);
    }
    if cct_k < 4300.0 && iso >= 400 {
        return ("indoor".to_string(), 0.65);
    }
    ("daylight".to_string(), 0.70)
}
