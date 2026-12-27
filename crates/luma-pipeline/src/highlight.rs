use luma_core::{HighlightRecoveryMode, ImageF32};
use rayon::prelude::*;

pub fn mode_name(mode: HighlightRecoveryMode) -> &'static str {
    match mode {
        HighlightRecoveryMode::Auto => "auto",
        HighlightRecoveryMode::Off => "off",
        HighlightRecoveryMode::Clip => "clip",
        HighlightRecoveryMode::Ratio => "ratio",
        HighlightRecoveryMode::InpaintOpposed => "inpaint-opposed",
        HighlightRecoveryMode::GuidedLaplacian => "guided-laplacian",
    }
}

/// Reconstruct partially and fully saturated highlights in WB-scaled linear camera RGB space.
///
/// `clip_thresh` holds the per-channel WB-scaled sensor saturation limits `[clip_r, clip_g, clip_b]`.
/// Because red and blue typically have WB multipliers > 1.0 while green has 1.0, green saturates first
/// at 1.0 while red/blue stay linear up to `wb_r`/`wb_b` — without reconstruction, clipped skies turn magenta!
pub fn reconstruct_highlights(
    img: &mut ImageF32,
    clip_thresh: [f32; 3],
    mode: HighlightRecoveryMode,
) {
    let min_clip = clip_thresh[0].min(clip_thresh[1]).min(clip_thresh[2]).max(0.5);
    match mode {
        HighlightRecoveryMode::Off => {}
        HighlightRecoveryMode::Clip => {
            // Simple uniform neutral clipping at minimum channel saturation (removes magenta, loses headroom)
            img.data.par_chunks_mut(3).for_each(|px| {
                px[0] = px[0].min(min_clip);
                px[1] = px[1].min(min_clip);
                px[2] = px[2].min(min_clip);
            });
        }
        HighlightRecoveryMode::Ratio => {
            reconstruct_ratio(img, clip_thresh, min_clip);
        }
        HighlightRecoveryMode::InpaintOpposed | HighlightRecoveryMode::Auto => {
            reconstruct_inpaint_opposed(img, clip_thresh, min_clip);
        }
        HighlightRecoveryMode::GuidedLaplacian => {
            // Start with Inpaint-Opposed initialization, then refine clipped boundaries via multi-pass guided Laplacian diffusion
            reconstruct_inpaint_opposed(img, clip_thresh, min_clip);
            refine_guided_laplacian(img, clip_thresh);
        }
    }
}

/// Channel-ratio highlight recovery: estimates clipped channel(s) from unclipped channels
/// while smoothly desaturating toward neutral white above `min_clip` (no green-cyan transition ring!).
fn reconstruct_ratio(img: &mut ImageF32, clip: [f32; 3], min_clip: f32) {
    let max_clip = clip[0].max(clip[1]).max(clip[2]).max(1.0);
    img.data.par_chunks_mut(3).for_each(|px| {
        let cr = px[0] >= clip[0];
        let cg = px[1] >= clip[1];
        let cb = px[2] >= clip[2];
        let n_clipped = (cr as u8) + (cg as u8) + (cb as u8);
        if n_clipped == 0 {
            return;
        }
        let peak = px[0].max(px[1]).max(px[2]).min(max_clip);
        if n_clipped == 3 {
            px[0] = peak;
            px[1] = peak;
            px[2] = peak;
            return;
        }
        // Reconstruct clipped channels smoothly toward the mean of unclipped channels + peak
        let mut u_sum = 0.0f32;
        let mut u_cnt = 0.0f32;
        if !cr { u_sum += px[0]; u_cnt += 1.0; }
        if !cg { u_sum += px[1]; u_cnt += 1.0; }
        if !cb { u_sum += px[2]; u_cnt += 1.0; }
        let u_avg = (u_sum / u_cnt.max(1.0)).max(min_clip);
        let nr = if cr { u_avg.max(px[0]) } else { px[0] };
        let ng = if cg { u_avg.max(px[1]) } else { px[1] };
        let nb = if cb { u_avg.max(px[2]) } else { px[2] };
        // Smooth chroma attenuation as highlight climbs above min_clip (eliminates green/cyan halos!)
        let t = ((peak - min_clip) / (max_clip - min_clip + 0.15)).clamp(0.0, 1.0);
        let desat = t * (2.0 - t) * 0.85;
        let l = (nr + ng + nb) / 3.0;
        px[0] = nr * (1.0 - desat) + l * desat;
        px[1] = ng * (1.0 - desat) + l * desat;
        px[2] = nb * (1.0 - desat) + l * desat;
    });
}

/// Inpaint-Opposed highlight reconstruction (inspired by darktable's celebrated highlight algorithm):
///
/// 1. Measure the mean chrominance offset `(c - mean_other)` on pixels that sit immediately next to
///    clipped regions (bright unclipped border pixels).
/// 2. For any pixel with 1 or 2 clipped channels, reconstruct each clipped channel `c` as:
///    `reconstructed = max(c, ref_unclipped + chrominance_bias[c])`
///    and smoothly converge to neutral white only when ALL 3 channels clip.
fn reconstruct_inpaint_opposed(img: &mut ImageF32, clip: [f32; 3], min_clip: f32) {
    let w = img.width;
    let h = img.height;
    let max_clip = clip[0].max(clip[1]).max(clip[2]).max(1.0);

    // Quick check if any pixel actually exceeds threshold
    let clipped_count: usize = img
        .data
        .par_chunks_exact(3)
        .filter(|px| px[0] >= clip[0] || px[1] >= clip[1] || px[2] >= clip[2])
        .count();
    if clipped_count == 0 {
        return;
    }

    // Estimate opposed chrominance offsets from bright unclipped pixels (0.65*min_clip .. clip)
    let (sum_diff, cnt_diff) = img
        .data
        .par_chunks_exact(3)
        .fold(
            || ([0.0f64; 3], [0u64; 3]),
            |(mut s, mut n), px| {
                let r = px[0];
                let g = px[1];
                let b = px[2];
                if r < clip[0] && g < clip[1] && b < clip[2] {
                    let avg = (r + g + b) / 3.0;
                    if avg > 0.55 * min_clip {
                        s[0] += (r - 0.5 * (g + b)) as f64;
                        s[1] += (g - 0.5 * (r + b)) as f64;
                        s[2] += (b - 0.5 * (r + g)) as f64;
                        n[0] += 1;
                        n[1] += 1;
                        n[2] += 1;
                    }
                }
                (s, n)
            },
        )
        .reduce(
            || ([0.0f64; 3], [0u64; 3]),
            |(s1, n1), (s2, n2)| {
                (
                    [s1[0] + s2[0], s1[1] + s2[1], s1[2] + s2[2]],
                    [n1[0] + n2[0], n1[1] + n2[1], n1[2] + n2[2]],
                )
            },
        );

    let chrom_bias = [
        if cnt_diff[0] > 32 {
            (sum_diff[0] / cnt_diff[0] as f64) as f32
        } else {
            0.0
        },
        if cnt_diff[1] > 32 {
            (sum_diff[1] / cnt_diff[1] as f64) as f32
        } else {
            0.0
        },
        if cnt_diff[2] > 32 {
            (sum_diff[2] / cnt_diff[2] as f64) as f32
        } else {
            0.0
        },
    ];
    // Clamp chrominance bias to physically plausible range so a colored highlight doesn't explode
    let chrom_bias = [
        chrom_bias[0].clamp(-0.35, 0.35),
        chrom_bias[1].clamp(-0.35, 0.35),
        chrom_bias[2].clamp(-0.35, 0.35),
    ];

    // Also compute local 5x5 neighborhood chrominance for spatial adaptability (e.g. blue sky + warm sun!)
    let src = img.data.clone();
    img.data
        .par_chunks_mut(w * 3)
        .enumerate()
        .for_each(|(y, row)| {
            for x in 0..w {
                let i = x * 3;
                let r = row[i];
                let g = row[i + 1];
                let b = row[i + 2];
                let cr = r >= clip[0];
                let cg = g >= clip[1];
                let cb = b >= clip[2];
                let n_clip = (cr as u8) + (cg as u8) + (cb as u8);
                if n_clip == 0 {
                    continue;
                }

                // Sample local unclipped pixels in a small 9x9 stride-2 window for local opposed chrominance
                let mut loc_sum = [0.0f32; 3];
                let mut loc_cnt = 0.0f32;
                let y0 = y.saturating_sub(4);
                let y1 = (y + 4).min(h - 1);
                let x0 = x.saturating_sub(4);
                let x1 = (x + 4).min(w - 1);
                let mut sy = y0;
                while sy <= y1 {
                    let mut sx = x0;
                    while sx <= x1 {
                        let si = (sy * w + sx) * 3;
                        let sr = src[si];
                        let sg = src[si + 1];
                        let sb = src[si + 2];
                        if sr < clip[0] && sg < clip[1] && sb < clip[2] && (sr + sg + sb) > min_clip {
                            loc_sum[0] += sr - 0.5 * (sg + sb);
                            loc_sum[1] += sg - 0.5 * (sr + sb);
                            loc_sum[2] += sb - 0.5 * (sr + sg);
                            loc_cnt += 1.0;
                        }
                        sx += 2;
                    }
                    sy += 2;
                }
                let bias = if loc_cnt >= 2.0 {
                    let inv = 1.0 / loc_cnt;
                    [
                        (loc_sum[0] * inv * 0.7 + chrom_bias[0] * 0.3).clamp(-0.4, 0.4),
                        (loc_sum[1] * inv * 0.7 + chrom_bias[1] * 0.3).clamp(-0.4, 0.4),
                        (loc_sum[2] * inv * 0.7 + chrom_bias[2] * 0.3).clamp(-0.4, 0.4),
                    ]
                } else {
                    chrom_bias
                };

                if n_clip == 3 {
                    // Complete sensor saturation: smooth neutral peak preserving luminance continuity
                    let peak = r.max(g).max(b).min(max_clip);
                    row[i] = peak;
                    row[i + 1] = peak;
                    row[i + 2] = peak;
                } else {
                    // Partial saturation: recover clipped channels from unclipped reference + opposed chrominance
                    let ref_val = match (cr, cg, cb) {
                        (true, false, false) => 0.5 * (g + b),
                        (false, true, false) => 0.5 * (r + b),
                        (false, false, true) => 0.5 * (r + g),
                        (true, true, false) => b,
                        (true, false, true) => g,
                        (false, true, true) => r,
                        _ => (r + g + b) / 3.0,
                    };
                    let mut nr = if cr { (ref_val + bias[0]).max(r) } else { r };
                    let mut ng = if cg {
                        // Never allow reconstructed clipped green to lag below (R+B)/2 due to external sky bias -> zero pink blush!
                        (ref_val + bias[1].max(0.0)).max(0.5 * (r + b)).max(g)
                    } else {
                        g
                    };
                    let mut nb = if cb { (ref_val + bias[2]).max(b) } else { b };

                    // Smooth highlight convergence toward neutral white as channels climb above min_clip
                    let peak = nr.max(ng).max(nb);
                    if peak > min_clip {
                        let t = ((peak - min_clip) / (max_clip - min_clip + 0.18)).clamp(0.0, 1.0);
                        let t2 = t * (2.0 - t) * 0.78;
                        let avg = (nr + ng + nb) / 3.0;
                        nr = nr * (1.0 - t2) + avg * t2;
                        ng = ng * (1.0 - t2) + avg * t2;
                        nb = nb * (1.0 - t2) + avg * t2;
                    }
                    row[i] = nr;
                    row[i + 1] = ng;
                    row[i + 2] = nb;
                }
            }
        });
}

/// Guided Laplacian refinement (Max quality): iteratively diffuses chroma-difference Laplacians
/// from unclipped channels into clipped pixels, eliminating harsh highlight contour rings while
/// preserving edge sharpness guided by unclipped channels.
fn refine_guided_laplacian(img: &mut ImageF32, clip: [f32; 3]) {
    let w = img.width;
    let h = img.height;
    if w < 4 || h < 4 {
        return;
    }

    // Track per-pixel clipping bitmask (bit 0=R, bit 1=G, bit 2=B)
    let mut mask = vec![0u8; w * h];
    let mut any_partial = false;
    for (i, px) in img.data.chunks_exact(3).enumerate() {
        let mut m = 0u8;
        if px[0] >= clip[0] {
            m |= 1;
        }
        if px[1] >= clip[1] {
            m |= 2;
        }
        if px[2] >= clip[2] {
            m |= 4;
        }
        if m != 0 && m != 7 {
            any_partial = true;
        }
        mask[i] = m;
    }
    if !any_partial {
        return;
    }

    // 4 Jacobi iterations of edge-guided Poisson/Laplacian diffusion on clipped channels
    let mut next = img.data.clone();
    for _iter in 0..4 {
        let src = &img.data;
        next.par_chunks_mut(w * 3)
            .enumerate()
            .for_each(|(y, out_row)| {
                if y == 0 || y + 1 >= h {
                    return;
                }
                for x in 1..(w - 1) {
                    let m = mask[y * w + x];
                    if m == 0 || m == 7 {
                        continue;
                    }
                    let idx = (y * w + x) * 3;
                    // Pick an unclipped guide channel for structure/gradient preservation
                    let guide_ch = if (m & 2) == 0 {
                        1
                    } else if (m & 1) == 0 {
                        0
                    } else {
                        2
                    };
                    let g_c = src[idx + guide_ch];
                    let n_idx = [
                        ((y - 1) * w + x) * 3,
                        ((y + 1) * w + x) * 3,
                        (y * w + (x - 1)) * 3,
                        (y * w + (x + 1)) * 3,
                    ];

                    for c in 0..3 {
                        if (m & (1 << c)) == 0 {
                            continue;
                        }
                        // Diffuse color difference (c - guide) with edge-aware weights
                        let mut sum_diff = 0.0f32;
                        let mut wsum = 0.0f32;
                        for &ni in &n_idx {
                            let dg = (src[ni + guide_ch] - g_c).abs();
                            let wt = 1.0 / (1.0 + 16.0 * dg * dg);
                            sum_diff += wt * (src[ni + c] - src[ni + guide_ch]);
                            wsum += wt;
                        }
                        if wsum > 1e-6 {
                            let est = g_c + sum_diff / wsum;
                            out_row[x * 3 + c] = est.max(clip[c]);
                        }
                    }
                }
            });
        img.data.copy_from_slice(&next);
    }
}
