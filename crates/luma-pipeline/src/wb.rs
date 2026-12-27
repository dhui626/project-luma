use crate::sensor::PreppedSensor;
use luma_core::{DevelopmentConfig, RawMetadata, SensorLayout, WhiteBalanceMode};

/// Resolve white balance multipliers `[R, G, B]` (normalized with `G = 1.0`) in native camera space.
pub fn resolve_white_balance(
    prepped: &PreppedSensor,
    meta: &RawMetadata,
    config: &DevelopmentConfig,
) -> [f32; 3] {
    if let Some(m) = config.wb_multipliers_override {
        let g = m[1].max(1e-5);
        return [m[0] / g, 1.0, m[2] / g];
    }

    // Camera baseline (strongly preferred default per Section 8.6)
    let cam_wb = camera_wb_from_meta(meta);

    match config.white_balance {
        WhiteBalanceMode::Camera | WhiteBalanceMode::Manual => cam_wb,
        WhiteBalanceMode::GrayWorld => estimate_minkowski_wb(prepped, 1.0),
        WhiteBalanceMode::ShadesOfGray => estimate_minkowski_wb(prepped, 6.0),
        WhiteBalanceMode::GrayEdge => estimate_gray_edge_wb(prepped),
        WhiteBalanceMode::RobustNeutral => estimate_robust_neutral_wb(prepped, cam_wb),
        WhiteBalanceMode::Auto => {
            // Conservative auto WB: use Camera WB as a strong anchor; only nudge gently when
            // robust neutral & Shades-of-Gray agree strongly (respects warm sunsets & ambient light!).
            let rn = estimate_robust_neutral_wb(prepped, cam_wb);
            let sog = estimate_minkowski_wb(prepped, 6.0);
            let est = [
                0.65 * rn[0] + 0.35 * sog[0],
                1.0,
                0.65 * rn[2] + 0.35 * sog[2],
            ];
            // Check agreement between RobustNeutral and ShadesOfGray
            let diff_r = (rn[0] / sog[0].max(1e-4) - 1.0).abs();
            let diff_b = (rn[2] / sog[2].max(1e-4) - 1.0).abs();
            let confidence = (1.0 - (diff_r + diff_b) * 1.5).clamp(0.0, 1.0);
            // Maximum 35% nudge away from camera WB so intentional warm/cool lighting stays intact
            let alpha = 0.35 * confidence;
            [
                cam_wb[0] * (1.0 - alpha) + est[0] * alpha,
                1.0,
                cam_wb[2] * (1.0 - alpha) + est[2] * alpha,
            ]
        }
    }
}

fn camera_wb_from_meta(meta: &RawMetadata) -> [f32; 3] {
    if let Some(asn) = meta.as_shot_neutral {
        if asn[0] > 1e-5 && asn[1] > 1e-5 && asn[2] > 1e-5 {
            return [asn[1] / asn[0], 1.0, asn[1] / asn[2]];
        }
    }
    if let Some(wb) = meta.as_shot_wb_multipliers {
        if wb[0] > 1e-5 && wb[1] > 1e-5 && wb[2] > 1e-5 {
            return [wb[0] / wb[1], 1.0, wb[2] / wb[1]];
        }
    }
    [1.0, 1.0, 1.0]
}

/// Extract subsampled camera RGB triplets from either Bayer CFA or Linear RGB sensor data.
fn sample_camera_triplets(prepped: &PreppedSensor) -> Vec<[f32; 3]> {
    let w = prepped.width;
    let h = prepped.height;
    let step = ((w.min(h)) / 128).max(2) & !1; // even step preserves Bayer 2x2 alignment
    let mut triplets = Vec::with_capacity((w / step + 1) * (h / step + 1));

    match &prepped.layout {
        SensorLayout::Bayer(pat) if prepped.channels == 1 => {
            let mut y = 0usize;
            while y + 1 < h {
                let mut x = 0usize;
                while x + 1 < w {
                    let mut rgb = [0.0f32; 3];
                    let mut cnt = [0.0f32; 3];
                    for dy in 0..2 {
                        for dx in 0..2 {
                            let c = pat.color_at(x + dx, y + dy);
                            rgb[c] += prepped.data[(y + dy) * w + (x + dx)];
                            cnt[c] += 1.0;
                        }
                    }
                    let r = rgb[0] / cnt[0].max(1.0);
                    let g = rgb[1] / cnt[1].max(1.0);
                    let b = rgb[2] / cnt[2].max(1.0);
                    if r > 0.005 && g > 0.005 && b > 0.005 && r < 0.92 && g < 0.92 && b < 0.92 {
                        triplets.push([r, g, b]);
                    }
                    x += step.max(2);
                }
                y += step.max(2);
            }
        }
        SensorLayout::LinearRgb if prepped.channels >= 3 => {
            let ch = prepped.channels;
            let mut y = 0usize;
            while y < h {
                let mut x = 0usize;
                while x < w {
                    let i = (y * w + x) * ch;
                    let r = prepped.data[i];
                    let g = prepped.data[i + 1];
                    let b = prepped.data[i + 2];
                    if r > 0.005 && g > 0.005 && b > 0.005 && r < 0.92 && g < 0.92 && b < 0.92 {
                        triplets.push([r, g, b]);
                    }
                    x += step.max(2);
                }
                y += step.max(2);
            }
        }
        _ => {}
    }
    triplets
}

/// Minkowski Lp-norm illuminant estimator (p=1: Gray World, p=6: Shades of Gray).
fn estimate_minkowski_wb(prepped: &PreppedSensor, p: f64) -> [f32; 3] {
    let samples = sample_camera_triplets(prepped);
    if samples.len() < 16 {
        return [1.0, 1.0, 1.0];
    }
    let mut acc = [0.0f64; 3];
    for px in &samples {
        acc[0] += (px[0] as f64).powf(p);
        acc[1] += (px[1] as f64).powf(p);
        acc[2] += (px[2] as f64).powf(p);
    }
    let n = samples.len() as f64;
    let m = [
        (acc[0] / n).powf(1.0 / p).max(1e-5),
        (acc[1] / n).powf(1.0 / p).max(1e-5),
        (acc[2] / n).powf(1.0 / p).max(1e-5),
    ];
    [
        (m[1] / m[0]).clamp(0.4, 4.5) as f32,
        1.0,
        (m[1] / m[2]).clamp(0.4, 4.5) as f32,
    ]
}

/// Gray-Edge (1st-order derivative Lp-norm, p=4) illuminant estimator (van de Weijer et al. 2007).
fn estimate_gray_edge_wb(prepped: &PreppedSensor) -> [f32; 3] {
    let samples = sample_camera_triplets(prepped);
    if samples.len() < 32 {
        return [1.0, 1.0, 1.0];
    }
    let p = 4.0f64;
    let mut acc = [0.0f64; 3];
    let mut cnt = 0usize;
    for pair in samples.windows(2) {
        let dr = (pair[1][0] - pair[0][0]).abs() as f64;
        let dg = (pair[1][1] - pair[0][1]).abs() as f64;
        let db = (pair[1][2] - pair[0][2]).abs() as f64;
        if dg > 0.003 {
            acc[0] += dr.powf(p);
            acc[1] += dg.powf(p);
            acc[2] += db.powf(p);
            cnt += 1;
        }
    }
    if cnt < 16 {
        return estimate_minkowski_wb(prepped, 6.0);
    }
    let n = cnt as f64;
    let m = [
        (acc[0] / n).powf(1.0 / p).max(1e-5),
        (acc[1] / n).powf(1.0 / p).max(1e-5),
        (acc[2] / n).powf(1.0 / p).max(1e-5),
    ];
    [
        (m[1] / m[0]).clamp(0.4, 4.5) as f32,
        1.0,
        (m[1] / m[2]).clamp(0.4, 4.5) as f32,
    ]
}

/// Robust neutral-pixel estimator: selects low-saturation bright-midtone pixels close to the
/// camera neutral anchor and takes the median channel ratios.
fn estimate_robust_neutral_wb(prepped: &PreppedSensor, anchor: [f32; 3]) -> [f32; 3] {
    let samples = sample_camera_triplets(prepped);
    if samples.len() < 16 {
        return anchor;
    }
    let mut r_ratios = Vec::new();
    let mut b_ratios = Vec::new();
    for px in &samples {
        // Approximate WB-corrected values using anchor
        let wr = px[0] * anchor[0];
        let wg = px[1] * anchor[1];
        let wb = px[2] * anchor[2];
        let avg = (wr + wg + wb) / 3.0;
        if avg < 0.05 || avg > 0.85 {
            continue;
        }
        let chroma = ((wr - wg).powi(2) + (wb - wg).powi(2)).sqrt() / avg.max(1e-4);
        if chroma < 0.22 {
            r_ratios.push(px[1] / px[0].max(1e-5));
            b_ratios.push(px[1] / px[2].max(1e-5));
        }
    }
    if r_ratios.len() < 16 {
        return estimate_minkowski_wb(prepped, 6.0);
    }
    r_ratios.sort_unstable_by(|a, b| a.total_cmp(b));
    b_ratios.sort_unstable_by(|a, b| a.total_cmp(b));
    [
        r_ratios[r_ratios.len() / 2].clamp(0.4, 4.5),
        1.0,
        b_ratios[b_ratios.len() / 2].clamp(0.4, 4.5),
    ]
}
