use crate::tonemap::guided_filter_self;
use luma_color::rec2020_luma;
use luma_core::{AutoDecisions, DevelopmentConfig, ImageF32, QualityMode, RenderingMode};
use rayon::prelude::*;

/// Stage 10: Capture deconvolution (Max), Clarity, Texture, and noise-gated halo-suppressed sharpening.
/// Operates strictly on perceptual luminance so color channels never develop chromatic ringing!
pub fn apply_detail_rendering(
    img: &mut ImageF32,
    config: &DevelopmentConfig,
    decisions: &AutoDecisions,
    noise_sigma: f32,
) {
    let w = img.width;
    let h = img.height;
    if w < 8 || h < 8 {
        return;
    }
    let a = &config.adjustments;

    let sharpen_str = match a.sharpen {
        Some(v) if v <= 0.0 => 0.0,
        Some(v) => (v / 100.0).clamp(0.0, 1.0),
        None => {
            if config.auto_enabled {
                decisions.sharpen_strength
            } else {
                0.0
            }
        }
    };

    let clarity = (a.clarity / 100.0).clamp(-1.0, 1.0)
        + if config.mode == RenderingMode::Vivid && config.auto_enabled {
            0.14 * (a.strength / 100.0)
        } else {
            0.0
        };
    let texture = (a.texture / 100.0).clamp(-1.0, 1.0)
        + if config.mode == RenderingMode::Vivid && config.auto_enabled {
            0.10 * (a.strength / 100.0)
        } else {
            0.0
        };

    if sharpen_str < 0.01 && clarity.abs() < 0.01 && texture.abs() < 0.01 {
        return;
    }

    // Extract perceptual lightness Yp = Y^0.5 (perceptually uniform sharpening domain!)
    let n = w * h;
    let mut yp = vec![0.0f32; n];
    yp.par_iter_mut().enumerate().for_each(|(i, dst)| {
        let y = rec2020_luma([img.data[i * 3], img.data[i * 3 + 1], img.data[i * 3 + 2]]).max(0.0);
        *dst = y.sqrt();
    });

    // Fast direct USM path for Fast mode when clarity & texture are zero (saves 3 full-image allocations!)
    if config.quality_mode == QualityMode::Fast && clarity.abs() < 0.015 && texture.abs() < 0.015 {
        let smooth = gaussian_blur_3x3(&yp, w, h);
        let noise_gate = (noise_sigma.sqrt() * 0.40).clamp(0.004, 0.040);
        let amount = sharpen_str * 1.15;
        img.data.par_chunks_mut(w * 3).enumerate().for_each(|(y, row)| {
            let ym = y.saturating_sub(1);
            let yp_i = (y + 1).min(h - 1);
            let r0 = y * w;
            for x in 0..w {
                let i = r0 + x;
                let c = yp[i];
                let d = c - smooth[i];
                let ad = d.abs();
                if ad <= noise_gate || c <= 1e-3 {
                    continue;
                }
                let mask = ((ad - noise_gate) / (ad + 1e-5)).clamp(0.0, 1.0);
                let xm = x.saturating_sub(1);
                let xp = (x + 1).min(w - 1);
                let n_min = yp[ym * w + x].min(yp[yp_i * w + x]).min(yp[r0 + xm]).min(yp[r0 + xp]).min(c);
                let n_max = yp[ym * w + x].max(yp[yp_i * w + x]).max(yp[r0 + xm]).max(yp[r0 + xp]).max(c);
                let max_over = (0.18 * (n_max - n_min) + 0.015).min(0.065);
                let new_c = (c + (amount * mask * d).clamp(-max_over, max_over)).clamp(0.0, 1.2);
                let ratio = ((new_c * new_c) / (c * c)).clamp(0.4, 2.2);
                row[x * 3] = (row[x * 3] * ratio).clamp(0.0, 1.0);
                row[x * 3 + 1] = (row[x * 3 + 1] * ratio).clamp(0.0, 1.0);
                row[x * 3 + 2] = (row[x * 3 + 2] * ratio).clamp(0.0, 1.0);
            }
        });
        return;
    }

    let mut y_out = yp.clone();

    // 1. Capture Richardson-Lucy Deconvolution (Max quality on clean/moderate-noise images)
    if config.quality_mode == QualityMode::Max && sharpen_str > 0.05 && noise_sigma < 0.014 {
        let rl_weight = (sharpen_str * 0.85 * (1.0 - noise_sigma / 0.015)).clamp(0.0, 0.65);
        if rl_weight > 0.05 {
            let deconv = richardson_lucy_3x3(&yp, w, h, 3, noise_sigma * 2.5);
            y_out.par_iter_mut().enumerate().for_each(|(i, v)| {
                let d = (deconv[i] - yp[i]).clamp(-0.08, 0.08);
                *v = (*v + rl_weight * d).clamp(0.0, 1.2);
            });
        }
    }

    // 2. Clarity (broad midtone local contrast via Guided Filter — halo-free!)
    if clarity.abs() > 0.015 {
        let r_clar = ((w.min(h) as f32) * 0.025).round().clamp(6.0, 48.0) as usize;
        let base_c = guided_filter_self(&y_out, w, h, r_clar, 0.018);
        y_out.par_iter_mut().enumerate().for_each(|(i, v)| {
            let y0 = *v;
            // Midtone envelope peaks at y0 = 0.5, tapers to 0 at deep blacks and bright whites
            let mid_mask = (4.0 * y0 * (1.0 - y0)).clamp(0.0, 1.0);
            let detail = (y0 - base_c[i]).clamp(-0.18, 0.18);
            *v = (y0 + clarity * 0.42 * mid_mask * detail).clamp(0.0, 1.2);
        });
    }

    // 3. Texture (medium-fine microcontrast via radius-2 Gaussian detail)
    if texture.abs() > 0.015 {
        let smooth_t = gaussian_blur_5x5(&y_out, w, h);
        let gate = (noise_sigma.sqrt() * 0.35).clamp(0.004, 0.035);
        y_out.par_iter_mut().enumerate().for_each(|(i, v)| {
            let d = *v - smooth_t[i];
            // Soft noise gate so texture slider never boosts sensor noise
            let ad = d.abs();
            let g = if ad > gate {
                ((ad - gate) / (ad + 1e-5)).min(1.0)
            } else {
                0.0
            };
            *v = (*v + texture * 0.38 * g * d.clamp(-0.10, 0.10)).clamp(0.0, 1.2);
        });
    }

    // 4. Noise-gated, halo-suppressed edge-aware unsharp masking
    if sharpen_str > 0.01 {
        let smooth = gaussian_blur_3x3(&y_out, w, h);
        // Noise threshold gate in Y^0.5 space (prevents amplifying flat-area noise)
        let noise_gate = (noise_sigma.sqrt() * 0.40).clamp(0.004, 0.040);
        let amount = sharpen_str * 1.15;
        let src = y_out.clone();

        y_out
            .par_chunks_mut(w)
            .enumerate()
            .for_each(|(y, row)| {
                let ym = y.saturating_sub(1);
                let yp_i = (y + 1).min(h - 1);
                for x in 0..w {
                    let i = y * w + x;
                    let c = src[i];
                    let d = c - smooth[i];
                    let ad = d.abs();
                    if ad <= noise_gate {
                        continue;
                    }
                    // Smooth noise-threshold ramp
                    let mask = ((ad - noise_gate) / (ad + 1e-5)).clamp(0.0, 1.0);
                    // Suppress bright-edge overshoot & dark-edge undershoot (eliminates halos!)
                    let xm = x.saturating_sub(1);
                    let xp = (x + 1).min(w - 1);
                    let n_min = src[ym * w + x]
                        .min(src[yp_i * w + x])
                        .min(src[y * w + xm])
                        .min(src[y * w + xp])
                        .min(c);
                    let n_max = src[ym * w + x]
                        .max(src[yp_i * w + x])
                        .max(src[y * w + xm])
                        .max(src[y * w + xp])
                        .max(c);
                    let local_span = n_max - n_min;
                    // Halo clamp: limit overshoot to 20% of local contrast (strictly caps ringing!)
                    let max_over = (0.18 * local_span + 0.015).min(0.065);
                    let boost = (amount * mask * d).clamp(-max_over, max_over);
                    row[x] = (c + boost).clamp(0.0, 1.2);
                }
            });
    }

    // Reapply luminance ratio back to Linear Rec.2020 RGB (100% hue-preserving!)
    img.data
        .par_chunks_mut(3)
        .enumerate()
        .for_each(|(i, px)| {
            let old_y = yp[i] * yp[i];
            let new_y = y_out[i] * y_out[i];
            if old_y > 1e-6 {
                let ratio = (new_y / old_y).clamp(0.4, 2.2);
                px[0] = (px[0] * ratio).clamp(0.0, 1.0);
                px[1] = (px[1] * ratio).clamp(0.0, 1.0);
                px[2] = (px[2] * ratio).clamp(0.0, 1.0);
            }
        });
}

/// Fast separable 3x3 Gaussian blur `[1, 2, 1] / 4`.
fn gaussian_blur_3x3(src: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut tmp = vec![0.0f32; w * h];
    tmp.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let base = y * w;
        for x in 0..w {
            let xm = x.saturating_sub(1);
            let xp = (x + 1).min(w - 1);
            row[x] = 0.25 * src[base + xm] + 0.5 * src[base + x] + 0.25 * src[base + xp];
        }
    });
    let mut out = vec![0.0f32; w * h];
    out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let ym = y.saturating_sub(1) * w;
        let y0 = y * w;
        let yp = (y + 1).min(h - 1) * w;
        for x in 0..w {
            row[x] = 0.25 * tmp[ym + x] + 0.5 * tmp[y0 + x] + 0.25 * tmp[yp + x];
        }
    });
    out
}

/// Fast separable 5x5 Gaussian blur `[1, 4, 6, 4, 1] / 16`.
fn gaussian_blur_5x5(src: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut tmp = vec![0.0f32; w * h];
    tmp.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let base = y * w;
        for x in 0..w {
            let xm2 = x.saturating_sub(2);
            let xm1 = x.saturating_sub(1);
            let xp1 = (x + 1).min(w - 1);
            let xp2 = (x + 2).min(w - 1);
            row[x] = 0.0625 * (src[base + xm2] + src[base + xp2])
                + 0.25 * (src[base + xm1] + src[base + xp1])
                + 0.375 * src[base + x];
        }
    });
    let mut out = vec![0.0f32; w * h];
    out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        let ym2 = y.saturating_sub(2) * w;
        let ym1 = y.saturating_sub(1) * w;
        let y0 = y * w;
        let yp1 = (y + 1).min(h - 1) * w;
        let yp2 = (y + 2).min(h - 1) * w;
        for x in 0..w {
            row[x] = 0.0625 * (tmp[ym2 + x] + tmp[yp2 + x])
                + 0.25 * (tmp[ym1 + x] + tmp[yp1 + x])
                + 0.375 * tmp[y0 + x];
        }
    });
    out
}

/// Damped Richardson-Lucy capture deconvolution using a narrow symmetric 3x3 PSF (`[0.14, 0.72, 0.14]`).
fn richardson_lucy_3x3(src: &[f32], w: usize, h: usize, iters: usize, damp_thresh: f32) -> Vec<f32> {
    let psf = |inp: &[f32]| -> Vec<f32> {
        let mut tmp = vec![0.0f32; w * h];
        tmp.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            let base = y * w;
            for x in 0..w {
                let xm = x.saturating_sub(1);
                let xp = (x + 1).min(w - 1);
                row[x] = 0.14 * inp[base + xm] + 0.72 * inp[base + x] + 0.14 * inp[base + xp];
            }
        });
        let mut out = vec![0.0f32; w * h];
        out.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            let ym = y.saturating_sub(1) * w;
            let y0 = y * w;
            let yp = (y + 1).min(h - 1) * w;
            for x in 0..w {
                row[x] = 0.14 * tmp[ym + x] + 0.72 * tmp[y0 + x] + 0.14 * tmp[yp + x];
            }
        });
        out
    };

    let mut est = src.to_vec();
    for _ in 0..iters {
        let blurred = psf(&est);
        let ratio: Vec<f32> = src
            .par_iter()
            .zip(blurred.par_iter())
            .map(|(&s, &b)| {
                let diff = s - b;
                if diff.abs() < damp_thresh {
                    1.0
                } else {
                    (s / b.max(1e-4)).clamp(0.5, 2.0)
                }
            })
            .collect();
        let corr = psf(&ratio);
        est.par_iter_mut().enumerate().for_each(|(i, e)| {
            *e = (*e * corr[i]).clamp(0.0, 1.5);
        });
    }
    est
}
