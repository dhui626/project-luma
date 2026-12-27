use luma_color::{rec2020_luma, Mat3f};
use luma_core::{AutoDecisions, DevelopmentConfig, ImageF32, QualityMode, ToneMapAlgorithm};
use rayon::prelude::*;

pub fn algorithm_name(alg: ToneMapAlgorithm) -> &'static str {
    match alg {
        ToneMapAlgorithm::Auto => "auto",
        ToneMapAlgorithm::Agx => "agx",
        ToneMapAlgorithm::Sigmoid => "sigmoid",
        ToneMapAlgorithm::Filmic => "filmic",
        ToneMapAlgorithm::Reinhard => "reinhard",
        ToneMapAlgorithm::Linear => "linear",
    }
}

/// Fast O(N) separable sliding-window box filter (radius `r`).
pub fn box_filter_plane(src: &[f32], w: usize, h: usize, radius: usize) -> Vec<f32> {
    let r = radius.max(1);
    let mut tmp = vec![0.0f32; w * h];
    let mut out = vec![0.0f32; w * h];

    // Horizontal pass
    tmp.par_chunks_mut(w).enumerate().for_each(|(y, dst_row)| {
        let row = &src[y * w..(y + 1) * w];
        let mut sum = 0.0f64;
        let mut cnt = 0usize;
        for x in 0..=r.min(w - 1) {
            sum += row[x] as f64;
            cnt += 1;
        }
        dst_row[0] = (sum / cnt as f64) as f32;
        for x in 1..w {
            if x + r < w {
                sum += row[x + r] as f64;
                cnt += 1;
            }
            if x > r {
                sum -= row[x - r - 1] as f64;
                cnt -= 1;
            }
            dst_row[x] = (sum / cnt.max(1) as f64) as f32;
        }
    });

    // Vertical pass (process column blocks in parallel via row strips)
    let strip_cols = 64usize;
    let n_strips = w.div_ceil(strip_cols);
    let strips: Vec<Vec<f32>> = (0..n_strips)
        .into_par_iter()
        .map(|s| {
            let x0 = s * strip_cols;
            let x1 = (x0 + strip_cols).min(w);
            let sw = x1 - x0;
            let mut col_buf = vec![0.0f32; h * sw];
            let mut sums = vec![0.0f64; sw];
            let mut cnt = 0usize;
            for y in 0..=r.min(h - 1) {
                let row = &tmp[y * w + x0..y * w + x1];
                for i in 0..sw {
                    sums[i] += row[i] as f64;
                }
                cnt += 1;
            }
            let inv = 1.0 / cnt.max(1) as f64;
            for i in 0..sw {
                col_buf[i] = (sums[i] * inv) as f32;
            }
            for y in 1..h {
                if y + r < h {
                    let row = &tmp[(y + r) * w + x0..(y + r) * w + x1];
                    for i in 0..sw {
                        sums[i] += row[i] as f64;
                    }
                    cnt += 1;
                }
                if y > r {
                    let row = &tmp[(y - r - 1) * w + x0..(y - r - 1) * w + x1];
                    for i in 0..sw {
                        sums[i] -= row[i] as f64;
                    }
                    cnt -= 1;
                }
                let inv = 1.0 / cnt.max(1) as f64;
                let dst = &mut col_buf[y * sw..(y + 1) * sw];
                for i in 0..sw {
                    dst[i] = (sums[i] * inv) as f32;
                }
            }
            col_buf
        })
        .collect();

    for (s, col_buf) in strips.iter().enumerate() {
        let x0 = s * strip_cols;
        let x1 = (x0 + strip_cols).min(w);
        let sw = x1 - x0;
        for y in 0..h {
            out[y * w + x0..y * w + x1].copy_from_slice(&col_buf[y * sw..(y + 1) * sw]);
        }
    }
    out
}

/// Edge-preserving Guided Filter (He, Sun, Tang 2013) on a single plane where guide == input.
/// Completely eliminates gradient-reversal halos common in naive bilateral/unsharp filters!
pub fn guided_filter_self(plane: &[f32], w: usize, h: usize, radius: usize, eps: f32) -> Vec<f32> {
    let mean_i = box_filter_plane(plane, w, h, radius);
    let ii: Vec<f32> = plane.par_iter().map(|&v| v * v).collect();
    let mean_ii = box_filter_plane(&ii, w, h, radius);

    let mut a = vec![0.0f32; w * h];
    let mut b = vec![0.0f32; w * h];
    a.par_iter_mut()
        .zip(b.par_iter_mut())
        .enumerate()
        .for_each(|(i, (ao, bo))| {
            let m = mean_i[i];
            let var = (mean_ii[i] - m * m).max(0.0);
            let av = var / (var + eps);
            *ao = av;
            *bo = m - av * m;
        });

    let mean_a = box_filter_plane(&a, w, h, radius);
    let mean_b = box_filter_plane(&b, w, h, radius);

    plane
        .par_iter()
        .enumerate()
        .map(|(i, &v)| mean_a[i] * v + mean_b[i])
        .collect()
}

/// Fast subsampled guided filter for large radii (runs at 1/s scale and bilinearly upsamples a, b).
fn guided_filter_fast(
    plane: &[f32],
    w: usize,
    h: usize,
    radius: usize,
    eps: f32,
    subsample: usize,
) -> Vec<f32> {
    let s = subsample.max(1);
    if s == 1 || w < s * 8 || h < s * 8 {
        return guided_filter_self(plane, w, h, radius, eps);
    }
    let sw = w / s;
    let sh = h / s;
    let mut small = vec![0.0f32; sw * sh];
    for sy in 0..sh {
        for sx in 0..sw {
            small[sy * sw + sx] = plane[(sy * s) * w + (sx * s)];
        }
    }
    let sr = (radius / s).max(2);
    let mean_i = box_filter_plane(&small, sw, sh, sr);
    let ii: Vec<f32> = small.par_iter().map(|&v| v * v).collect();
    let mean_ii = box_filter_plane(&ii, sw, sh, sr);
    let mut a = vec![0.0f32; sw * sh];
    let mut b = vec![0.0f32; sw * sh];
    for i in 0..(sw * sh) {
        let m = mean_i[i];
        let var = (mean_ii[i] - m * m).max(0.0);
        let av = var / (var + eps);
        a[i] = av;
        b[i] = m - av * m;
    }
    let ma = box_filter_plane(&a, sw, sh, sr);
    let mb = box_filter_plane(&b, sw, sh, sr);

    // Bilinearly upsample (mean_a, mean_b) to full resolution and apply to full-res guide `plane`
    let mut out = vec![0.0f32; w * h];
    let scale_x = (sw - 1) as f32 / (w - 1).max(1) as f32;
    let scale_y = (sh - 1) as f32 / (h - 1).max(1) as f32;
    out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let fy = (y as f32 * scale_y).clamp(0.0, (sh - 1) as f32);
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let dy = fy - y0 as f32;
        for x in 0..w {
            let fx = (x as f32 * scale_x).clamp(0.0, (sw - 1) as f32);
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let dx = fx - x0 as f32;

            let interp = |buf: &[f32]| {
                let v00 = buf[y0 * sw + x0];
                let v01 = buf[y0 * sw + x1];
                let v10 = buf[y1 * sw + x0];
                let v11 = buf[y1 * sw + x1];
                (v00 * (1.0 - dx) + v01 * dx) * (1.0 - dy) + (v10 * (1.0 - dx) + v11 * dx) * dy
            };
            row[x] = interp(&ma) * plane[y * w + x] + interp(&mb);
        }
    });
    out
}

/// Apply exposure, pre-tonemap parametric adjustments (dehaze, blacks/whites, shadows/highlights),
/// restrained edge-aware local tone mapping, and the selected global display transform.
pub fn apply_tone_mapping(
    img: &mut ImageF32,
    config: &DevelopmentConfig,
    decisions: &AutoDecisions,
    alg: ToneMapAlgorithm,
) {
    let a = &config.adjustments;
    let total_ev = (if config.auto_enabled {
        decisions.exposure_ev
    } else {
        0.0
    }) + a.exposure;
    let exp_gain = 2.0f32.powf(total_ev.clamp(-6.0, 6.0));
    let black_lift = if config.auto_enabled {
        decisions.black_point
    } else {
        0.0
    } - (a.blacks / 100.0) * 0.035;

    let white_gain = 2.0f32.powf((a.whites / 100.0) * 0.75);
    let hl_param = (if config.auto_enabled {
        decisions.highlight_compression
    } else {
        0.0
    }) - (a.highlights / 100.0) * 0.65;
    let sh_param = (if config.auto_enabled {
        decisions.shadow_lift
    } else {
        0.0
    }) + (a.shadows / 100.0) * 0.65;

    // 1. Exposure, smooth C1 photographic black-point toe & optional Dehaze in Linear Rec.2020
    let dehaze = (a.dehaze / 100.0).clamp(-1.0, 1.0);
    let gain_all = exp_gain * white_gain;
    let toe_knee = black_lift * 2.5;
    let inv_knee = if toe_knee > 1e-6 { 1.0 / toe_knee } else { 0.0 };
    #[inline(always)]
    fn apply_soft_black(v: f32, black_lift: f32, knee: f32, inv_knee: f32) -> f32 {
        if black_lift <= 0.0 {
            return (v - black_lift).max(0.0);
        }
        if v <= 0.0 {
            return 0.0;
        }
        if v >= knee {
            return v - black_lift;
        }
        // Exact C1 strictly-monotonic cubic Hermite toe: y(0)=0, y(1)=0.6, y'(0)=0.25, y'(1)=1.0
        // Grounds elevated black floors while NEVER hard-crushing deep foliage shadows to 0!
        let u = v * inv_knee;
        knee * (u * (0.25 + u * (0.30 + 0.05 * u)))
    }

    img.data.par_chunks_mut(3).for_each(|px| {
        let mut r = apply_soft_black(px[0] * gain_all, black_lift, toe_knee, inv_knee);
        let mut g = apply_soft_black(px[1] * gain_all, black_lift, toe_knee, inv_knee);
        let mut b = apply_soft_black(px[2] * gain_all, black_lift, toe_knee, inv_knee);

        if dehaze.abs() > 0.01 {
            // Simple atmospheric veil attenuation (dark channel local min approximation)
            let dark = r.min(g).min(b).clamp(0.0, 0.35);
            let veil = dark * dehaze * 0.55;
            let t = (1.0 - dehaze * 0.45 * (dark / 0.35)).clamp(0.45, 1.45);
            r = (r - veil) / t;
            g = (g - veil) / t;
            b = (b - veil) / t;
        }
        px[0] = r.max(0.0);
        px[1] = g.max(0.0);
        px[2] = b.max(0.0);
    });

    // 2. Restrained Edge-Aware Local Tone Mapping (Guided Filter in log2-luminance domain)
    let local_str = if config.global_only {
        0.0
    } else {
        let base_loc = if config.auto_enabled {
            decisions.local_adaptation_strength
        } else {
            0.0
        };
        (base_loc + (a.local_contrast / 100.0) * 0.35).clamp(-0.35, 0.60)
    };

    if (local_str.abs() > 0.02 || sh_param.abs() > 0.02 || hl_param.abs() > 0.05)
        && img.width >= 16
        && img.height >= 16
    {
        apply_local_tone_adaptation(img, local_str, sh_param, hl_param, config.quality_mode);
    }

    // 3. Global Scene-to-Display Tone Curve (Linear Rec.2020 -> Display Linear Rec.2020 [0, 1])
    let contrast_param = 1.0
        + (if config.auto_enabled {
            decisions.contrast
        } else {
            0.0
        })
        + (a.contrast / 100.0) * 0.45;
    let contrast_param = contrast_param.clamp(0.55, 1.75);

    match alg {
        ToneMapAlgorithm::Agx | ToneMapAlgorithm::Auto => {
            apply_agx_tonemap(img, contrast_param);
        }
        ToneMapAlgorithm::Sigmoid => {
            apply_sigmoid_tonemap(img, contrast_param);
        }
        ToneMapAlgorithm::Filmic => {
            apply_filmic_tonemap(img, contrast_param);
        }
        ToneMapAlgorithm::Reinhard => {
            apply_reinhard_tonemap(img, contrast_param);
        }
        ToneMapAlgorithm::Linear => {
            img.data.par_iter_mut().for_each(|v| *v = v.clamp(0.0, 1.0));
        }
    }
}

/// Edge-aware local luminance adaptation using Guided Filter decomposition in log2 luminance.
/// Compresses the smooth base illumination layer gently without halos while preserving fine detail!
fn apply_local_tone_adaptation(
    img: &mut ImageF32,
    local_strength: f32,
    shadow_lift: f32,
    highlight_comp: f32,
    quality: QualityMode,
) {
    let w = img.width;
    let h = img.height;
    let n = w * h;

    // Anchor around log2(0.18) ≈ -2.474
    const MID_LOG: f32 = -2.473931;
    let radius = ((w.min(h) as f32) * 0.045).round().clamp(8.0, 160.0) as usize;

    // Fast-mode direct 1/8-res log2 base illumination (avoids 12M log2() & 12M powf() calls -> ~4x faster!)
    if quality == QualityMode::Fast && w >= 64 && h >= 64 {
        let s = 8usize;
        let sw = w / s;
        let sh = h / s;
        let mut small_log = vec![0.0f32; sw * sh];
        for sy in 0..sh {
            let py = sy * s;
            for sx in 0..sw {
                let i = (py * w + sx * s) * 3;
                let y = rec2020_luma([img.data[i], img.data[i + 1], img.data[i + 2]]);
                small_log[sy * sw + sx] = y.max(1e-4).log2();
            }
        }
        let sr = (radius / s).max(2);
        let small_base = guided_filter_self(&small_log, sw, sh, sr, 0.35);
        // Precompute gain directly on the compact 1/8 grid (187k powf instead of 12M!)
        let mut small_gain = vec![1.0f32; sw * sh];
        for i in 0..(sw * sh) {
            let rel = small_base[i] - MID_LOG;
            let black_anchor = ((rel + 5.2) * (1.0 / 2.4)).clamp(0.0, 1.0);
            let black_env = black_anchor * black_anchor * (3.0 - 2.0 * black_anchor);
            let mut delta_ev = 0.0f32;
            if local_strength.abs() > 0.01 {
                delta_ev += if rel > 0.0 {
                    -rel * (local_strength * 0.30).clamp(-0.25, 0.34)
                } else {
                    -rel * (local_strength * 0.22).clamp(-0.20, 0.26) * black_env
                };
            }
            if shadow_lift.abs() > 0.01 && rel < 0.0 {
                let t = (-rel * (1.0 / 3.8)).clamp(0.0, 1.0);
                delta_ev += shadow_lift * 1.25 * t * t * (3.0 - 2.0 * t) * black_env;
            }
            if highlight_comp.abs() > 0.01 && rel > 0.0 {
                let t = (rel * (1.0 / 3.5)).clamp(0.0, 1.0);
                delta_ev -= highlight_comp * 1.35 * t * t * (3.0 - 2.0 * t);
            }
            small_gain[i] = 2.0f32.powf(delta_ev.clamp(-2.2, 2.2));
        }
        let scale_x = (sw - 1) as f32 / (w - 1).max(1) as f32;
        let scale_y = (sh - 1) as f32 / (h - 1).max(1) as f32;
        img.data.par_chunks_mut(w * 3).enumerate().for_each(|(y, row)| {
            let fy = (y as f32 * scale_y).clamp(0.0, (sh - 1) as f32);
            let y0 = fy as usize;
            let y1 = (y0 + 1).min(sh - 1);
            let dy = fy - y0 as f32;
            let r0 = y0 * sw;
            let r1 = y1 * sw;
            for x in 0..w {
                let fx = (x as f32 * scale_x).clamp(0.0, (sw - 1) as f32);
                let x0 = fx as usize;
                let x1 = (x0 + 1).min(sw - 1);
                let dx = fx - x0 as f32;
                let g0 = small_gain[r0 + x0] * (1.0 - dx) + small_gain[r0 + x1] * dx;
                let g1 = small_gain[r1 + x0] * (1.0 - dx) + small_gain[r1 + x1] * dx;
                let gain = g0 * (1.0 - dy) + g1 * dy;
                row[x * 3] *= gain;
                row[x * 3 + 1] *= gain;
                row[x * 3 + 2] *= gain;
            }
        });
        return;
    }

    let mut log_y = vec![0.0f32; n];
    log_y.par_iter_mut().enumerate().for_each(|(i, dst)| {
        let y = rec2020_luma([img.data[i * 3], img.data[i * 3 + 1], img.data[i * 3 + 2]]);
        *dst = (y.max(1e-4)).log2();
    });

    let sub = match quality {
        QualityMode::Fast => 8,
        QualityMode::Normal => 4,
        QualityMode::Max => 2,
    };

    // Epsilon in log2^2 units: 0.35 preserves strong edges (1+ EV steps) while smoothing gradual lighting
    let base = guided_filter_fast(&log_y, w, h, radius, 0.35, sub);

    // Optional second finer scale in Max mode for superior local contrast separation
    let base_fine = if quality == QualityMode::Max && local_strength > 0.05 {
        let r2 = (radius / 4).max(4);
        Some(guided_filter_fast(&log_y, w, h, r2, 0.18, 1))
    } else {
        None
    };

    img.data
        .par_chunks_mut(3)
        .enumerate()
        .for_each(|(i, px)| {
            let b = base[i];
            let rel = b - MID_LOG; // EV relative to middle gray

            // Smooth compression of base layer: lifts mid-shadows (-1.5..-4.2 EV) and pulls hot highlights,
            // while anchoring the deepest black floor (below -4.8 EV) so blacks stay grounded and NEVER turn milky!
            let black_anchor = ((rel + 5.2) / 2.4).clamp(0.0, 1.0);
            let black_env = black_anchor * black_anchor * (3.0 - 2.0 * black_anchor);
            let mut delta_ev = 0.0f32;
            if local_strength.abs() > 0.01 {
                let comp = if rel > 0.0 {
                    -rel * (local_strength * 0.30).clamp(-0.25, 0.34)
                } else {
                    -rel * (local_strength * 0.22).clamp(-0.20, 0.26) * black_env
                };
                delta_ev += comp;
            }
            if shadow_lift.abs() > 0.01 && rel < 0.0 {
                // Smooth mid-shadow bell curve peaking around -2.5..-3.5 EV, tapering to 0 at deep black!
                let t = (-rel / 3.8).clamp(0.0, 1.0);
                let mask = t * t * (3.0 - 2.0 * t) * black_env;
                delta_ev += shadow_lift * 1.25 * mask;
            }
            if highlight_comp.abs() > 0.01 && rel > 0.0 {
                // Smooth highlight compression mask above middle gray
                let t = (rel / 3.5).clamp(0.0, 1.0);
                let mask = t * t * (3.0 - 2.0 * t);
                delta_ev -= highlight_comp * 1.35 * mask;
            }
            if let Some(ref bf) = base_fine {
                // Subtle mid-scale micro-adaptation in Max mode
                let mid_band = bf[i] - b;
                delta_ev += (mid_band * local_strength * 0.18).clamp(-0.25, 0.25);
            }

            let gain = 2.0f32.powf(delta_ev.clamp(-2.2, 2.2));
            px[0] *= gain;
            px[1] *= gain;
            px[2] *= gain;
        });
}

// =========================================================================
// 1. Photographic AgX Tone Mapper (Default)
//    Inset primary rotation + photographic middle-gray-anchored generalized
//    Michaelis-Menten/sigmoid curve + outset matrix.
//    Guarantees:
//      - 0.18 linear middle gray -> ~0.185 linear (~0.465 sRGB)
//      - Shadows (-3.5 EV = 0.016) remain clean & uncrushed (~0.015 linear / ~0.12 sRGB)
//      - Specular highlights (+3.5 EV = 2.0..4.0) smoothly reach >= 0.94..0.99 sRGB
//      - Hue-preserving highlight desaturation via exact neutral-preserving inset/outset!
// =========================================================================

// Subtle inset matrix in Linear Rec.2020 (rows sum to EXACTLY 1.0 -> zero neutral color cast!)
const AGX_INSET: Mat3f = Mat3f([
    [0.85662715, 0.09512124, 0.04825161],
    [0.04287696, 0.89547610, 0.06164694],
    [0.02960562, 0.07243496, 0.89795942],
]);

// Exact inverse of AGX_INSET (rows sum to 1.0000 -> pure gray stays pure gray!)
const AGX_OUTSET: Mat3f = Mat3f([
    [1.1748540, -0.1197730, -0.0550810],
    [-0.0531470, 1.1243850, -0.0712380],
    [-0.0344320, -0.0867520, 1.1211840],
]);

/// Photographic AgX per-channel display transform in linear domain:
/// Anchored at middle gray `0.18 -> 0.188`, smooth shoulder reaching `1.0` cleanly at photographic white.
#[inline(always)]
fn agx_linear_curve_exact(x: f32, slope: f32, inv_m: f32, white_norm: f32) -> f32 {
    if x <= 1e-7 {
        return 0.0;
    }
    let r = (x * inv_m).powf(slope);
    ((r / (1.0 + r)) * white_norm).min(1.0)
}

/// Fast sqrt-indexed 2048-entry LUT for monotonic 1D display tone curves over [0, 16.0] linear.
struct CurveLut {
    table: [f32; 2049],
    inv_sqrt_max: f32,
    max_val: f32,
}

impl CurveLut {
    fn build<F: Fn(f32) -> f32>(max_val: f32, f: F) -> Self {
        let mut table = [0.0f32; 2049];
        let sqrt_max = max_val.sqrt();
        for i in 0..=2048 {
            let u = (i as f32 / 2048.0) * sqrt_max;
            table[i] = f(u * u);
        }
        Self {
            table,
            inv_sqrt_max: 2048.0 / sqrt_max,
            max_val,
        }
    }

    #[inline(always)]
    fn eval(&self, x: f32) -> f32 {
        if x <= 0.0 {
            return 0.0;
        }
        if x >= self.max_val {
            return self.table[2048];
        }
        let pos = x.sqrt() * self.inv_sqrt_max;
        let idx = (pos as usize).min(2047);
        let frac = pos - idx as f32;
        self.table[idx] + frac * (self.table[idx + 1] - self.table[idx])
    }
}

fn apply_agx_tonemap(img: &mut ImageF32, contrast: f32) {
    // Photographic log-logistic AgX curve with crisp grounded toe (zero milky haze, zero hard crush!)
    // and luminous display white normalization at 3.4 linear (+4.2 EV above middle gray).
    let slope = (1.35 * contrast).clamp(0.80, 2.55);
    let mid_in = 0.18f32;
    let mid_out = 0.188f32;
    let m = mid_in * (1.0 / mid_out - 1.0).powf(1.0 / slope);
    let inv_m = 1.0 / m.max(1e-6);
    let f34 = {
        let r = (3.4 * inv_m).powf(slope);
        r / (1.0 + r)
    };
    let white_norm = 1.0 / f34.max(0.85);
    let lut = CurveLut::build(16.0, |v| agx_linear_curve_exact(v, slope, inv_m, white_norm));

    img.data.par_chunks_mut(3).for_each(|px| {
        let r0 = px[0].max(0.0);
        let g0 = px[1].max(0.0);
        let b0 = px[2].max(0.0);
        let inset = AGX_INSET.mul_vec([r0, g0, b0]);
        let curved = [lut.eval(inset[0]), lut.eval(inset[1]), lut.eval(inset[2])];
        let out = AGX_OUTSET.mul_vec(curved);
        let peak = curved[0].max(curved[1]).max(curved[2]);
        let hl_t = ((peak - 0.72) * (1.0 / 0.28)).clamp(0.0, 1.0);
        let hl_desat = hl_t * hl_t * 0.35;
        let y_out = rec2020_luma([out[0].max(0.0), out[1].max(0.0), out[2].max(0.0)]);
        let keep = 1.0 - hl_desat;
        px[0] = (out[0] * keep + y_out * hl_desat).clamp(0.0, 1.0);
        px[1] = (out[1] * keep + y_out * hl_desat).clamp(0.0, 1.0);
        px[2] = (out[2] * keep + y_out * hl_desat).clamp(0.0, 1.0);
    });
}

// =========================================================================
// 2. Sigmoid Tone Mapper (darktable-inspired generalized log-logistic)
// =========================================================================
fn apply_sigmoid_tonemap(img: &mut ImageF32, contrast: f32) {
    let slope = (1.35 * contrast).clamp(0.7, 3.0);
    let mid_in = 0.18f32;
    let mid_out = 0.186f32;
    let mag = (1.0 / mid_out - 1.0).powf(1.0 / slope) * mid_in;
    let inv_mag = 1.0 / (mag + 1e-6);
    let eval_raw = |x: f32| -> f32 {
        let xp = x.max(0.0);
        let rp = (xp * inv_mag).powf(slope);
        rp / (1.0 + rp)
    };
    let white_norm = 1.0 / eval_raw(4.0).max(0.85);
    let lut = CurveLut::build(16.0, |x| (eval_raw(x) * white_norm).min(1.0));

    img.data.par_chunks_mut(3).for_each(|px| {
        let r0 = px[0].max(0.0);
        let g0 = px[1].max(0.0);
        let b0 = px[2].max(0.0);
        let y0 = rec2020_luma([r0, g0, b0]).max(1e-6);
        let y_mapped = lut.eval(y0);
        let scale = y_mapped / y0;

        let pc = [lut.eval(r0), lut.eval(g0), lut.eval(b0)];
        let lr = [
            (r0 * scale).clamp(0.0, 1.0),
            (g0 * scale).clamp(0.0, 1.0),
            (b0 * scale).clamp(0.0, 1.0),
        ];
        px[0] = (0.70 * pc[0] + 0.30 * lr[0]).clamp(0.0, 1.0);
        px[1] = (0.70 * pc[1] + 0.30 * lr[1]).clamp(0.0, 1.0);
        px[2] = (0.70 * pc[2] + 0.30 * lr[2]).clamp(0.0, 1.0);
    });
}

// =========================================================================
// 3. Filmic Tone Mapper (Smooth Toe & Shoulder normalized to photographic white)
// =========================================================================
fn apply_filmic_tonemap(img: &mut ImageF32, contrast: f32) {
    let hable = |x: f32| -> f32 {
        const A: f32 = 0.22;
        const B: f32 = 0.30;
        const C: f32 = 0.10;
        const D: f32 = 0.20;
        const E: f32 = 0.01;
        const F: f32 = 0.30;
        ((x * (A * x + C * B) + D * E) / (x * (A * x + B) + D * F)) - E / F
    };
    let white_scale = 1.0 / hable(4.8);

    img.data.par_chunks_mut(3).for_each(|px| {
        for c in 0..3 {
            let v = (px[c].max(0.0) * 1.95).powf(contrast.clamp(0.65, 1.65));
            px[c] = (hable(v) * white_scale).clamp(0.0, 1.0);
        }
    });
}

// =========================================================================
// 4. Extended Luminance-Preserving Reinhard Operator
// =========================================================================
fn apply_reinhard_tonemap(img: &mut ImageF32, contrast: f32) {
    let inv_w2 = 1.0 / (2.6 * 2.6);
    img.data.par_chunks_mut(3).for_each(|px| {
        let r = px[0].max(0.0);
        let g = px[1].max(0.0);
        let b = px[2].max(0.0);
        let y = rec2020_luma([r, g, b]).max(1e-6);
        let y_c = (y / 0.18).powf(contrast) * 0.22;
        let y_out = (y_c * (1.0 + y_c * inv_w2)) / (1.0 + y_c);
        let ratio = y_out / y;
        px[0] = (r * ratio).clamp(0.0, 1.0);
        px[1] = (g * ratio).clamp(0.0, 1.0);
        px[2] = (b * ratio).clamp(0.0, 1.0);
    });
}
