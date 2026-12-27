use luma_core::{
    DevelopmentConfig, ImageF32, LumaError, RawData, RawImage, Result, SensorLayout, ToggleAuto,
};
use rayon::prelude::*;

/// Sensor image normalized into linear camera float32 [0.0, 1.0+] (with nominal saturation at 1.0 before WB).
#[derive(Debug, Clone)]
pub struct PreppedSensor {
    pub width: usize,
    pub height: usize,
    pub channels: usize,
    pub layout: SensorLayout,
    pub data: Vec<f32>,
}

impl PreppedSensor {
    pub fn to_linear_rgb_image(&self) -> ImageF32 {
        if self.channels == 3 {
            ImageF32::from_vec(self.width, self.height, self.data.clone())
        } else if self.channels == 1 {
            let mut out = vec![0.0f32; self.width * self.height * 3];
            for (i, &v) in self.data.iter().enumerate() {
                out[i * 3] = v;
                out[i * 3 + 1] = v;
                out[i * 3 + 2] = v;
            }
            ImageF32::from_vec(self.width, self.height, out)
        } else {
            let mut out = vec![0.0f32; self.width * self.height * 3];
            for i in 0..(self.width * self.height) {
                let s = i * self.channels;
                out[i * 3] = self.data[s];
                out[i * 3 + 1] = self.data[s + 1];
                out[i * 3 + 2] = self.data[s + 2];
            }
            ImageF32::from_vec(self.width, self.height, out)
        }
    }
}

/// Stage 1: LinearizationTable, BlackLevel/WhiteLevel normalization, ActiveArea/DefaultCrop,
/// hot/dead pixel suppression, and DNG GainMap/FixVignetteRadial lens shading correction.
pub fn preprocess_sensor(raw: &RawImage, config: &DevelopmentConfig) -> Result<PreppedSensor> {
    let w = raw.width;
    let h = raw.height;
    let ch = raw.channels.max(1);
    let expected = w.saturating_mul(h).saturating_mul(ch);
    if expected == 0 || raw.data.len() < expected {
        return Err(LumaError::Pipeline(format!(
            "Raw buffer size mismatch: got {}, expected {}",
            raw.data.len(),
            expected
        )));
    }

    let meta = &raw.metadata;
    let lin_table = meta.linearization_table.as_deref();
    let bl_grid = meta.black_level_grid.as_deref();
    let (bl_rows, bl_cols) = meta.black_level_repeat_dim;

    // Step 1: Linearize & normalize black/white levels into float32 (preserving negative noise & >1.0 float headroom)
    let mut norm = vec![0.0f32; expected];
    let wl = meta.white_level;
    let bl4 = meta.black_level;

    let normalize_sample = |raw_val: f32, x: usize, y: usize, c: usize| -> f32 {
        let lin_val = if let Some(tbl) = lin_table {
            let idx = (raw_val.round().max(0.0) as usize).min(tbl.len() - 1);
            tbl[idx]
        } else {
            raw_val
        };
        let black = if let Some(grid) = bl_grid {
            let gr = y % bl_rows.max(1);
            let gc = x % bl_cols.max(1);
            let idx = if ch > 1 {
                (gr * bl_cols + gc) * ch + c
            } else {
                gr * bl_cols + gc
            };
            grid.get(idx).copied().unwrap_or(bl4[c % 4])
        } else if ch == 1 {
            bl4[((y & 1) << 1) | (x & 1)]
        } else {
            bl4[c % 4]
        };
        let white = if ch == 1 {
            wl[((y & 1) << 1) | (x & 1)]
        } else {
            wl[c % 4]
        };
        let span = (white - black).max(1e-5);
        let v = (lin_val - black) / span;
        if v.is_finite() {
            v
        } else {
            0.0
        }
    };

    match &raw.data {
        RawData::U16(src) => {
            norm.par_chunks_mut(w * ch)
                .enumerate()
                .for_each(|(y, row)| {
                    let sbase = y * w * ch;
                    for x in 0..w {
                        for c in 0..ch {
                            row[x * ch + c] =
                                normalize_sample(src[sbase + x * ch + c] as f32, x, y, c);
                        }
                    }
                });
        }
        RawData::F32(src) => {
            norm.par_chunks_mut(w * ch)
                .enumerate()
                .for_each(|(y, row)| {
                    let sbase = y * w * ch;
                    for x in 0..w {
                        for c in 0..ch {
                            row[x * ch + c] = normalize_sample(src[sbase + x * ch + c], x, y, c);
                        }
                    }
                });
        }
    }

    // Step 2: Apply ActiveArea and DefaultCropOrigin/DefaultCropSize
    let (mut x0, mut y0, mut cw, mut ch_h) = if let Some([top, left, bottom, right]) = meta.active_area {
        let top = top.min(h);
        let left = left.min(w);
        let bottom = bottom.min(h).max(top);
        let right = right.min(w).max(left);
        if right > left && bottom > top {
            (left, top, right - left, bottom - top)
        } else {
            (0, 0, w, h)
        }
    } else {
        (0, 0, w, h)
    };

    if let (Some([ox, oy]), Some([sw, sh])) = (meta.default_crop_origin, meta.default_crop_size) {
        let dx = ox.round().max(0.0) as usize;
        let dy = oy.round().max(0.0) as usize;
        let dw = sw.round().max(0.0) as usize;
        let dh = sh.round().max(0.0) as usize;
        if dx + dw <= cw && dy + dh <= ch_h && dw >= 16 && dh >= 16 {
            x0 += dx;
            y0 += dy;
            cw = dw;
            ch_h = dh;
        }
    }

    let (mut data, out_w, out_h, layout) = if x0 != 0 || y0 != 0 || cw != w || ch_h != h {
        let mut cropped = vec![0.0f32; cw * ch_h * ch];
        for y in 0..ch_h {
            let s = ((y0 + y) * w + x0) * ch;
            let d = y * cw * ch;
            cropped[d..d + cw * ch].copy_from_slice(&norm[s..s + cw * ch]);
        }
        let shifted_layout = match &raw.layout {
            SensorLayout::Bayer(p) => SensorLayout::Bayer(p.shifted(x0, y0)),
            SensorLayout::NonBayerCfa(p) => SensorLayout::NonBayerCfa(p.shifted(x0, y0)),
            other => other.clone(),
        };
        (cropped, cw, ch_h, shifted_layout)
    } else {
        (norm, w, h, raw.layout.clone())
    };

    // Step 3: Defective / Hot / Dead pixel correction (CFA mosaic or explicit FixBadPixelsList)
    let do_hot = config.hot_pixel_correction == ToggleAuto::On
        || (config.hot_pixel_correction == ToggleAuto::Auto && !config.calibration_passthrough);
    if do_hot {
        // Explicit DNG FixBadPixelsList
        for &(br, bc) in &meta.bad_pixels {
            if br >= y0 && bc >= x0 {
                let r = br - y0;
                let c = bc - x0;
                if r >= 2 && r + 2 < out_h && c >= 2 && c + 2 < out_w && ch == 1 {
                    let avg = 0.25
                        * (data[(r - 2) * out_w + c]
                            + data[(r + 2) * out_w + c]
                            + data[r * out_w + (c - 2)]
                            + data[r * out_w + (c + 2)]);
                    data[r * out_w + c] = avg;
                }
            }
        }
        // Automated CFA-aware impulse hot/dead pixel filter (strict threshold to preserve real fine detail)
        if ch == 1 && matches!(layout, SensorLayout::Bayer(_)) && out_w >= 8 && out_h >= 8 {
            suppress_cfa_impulse_pixels(&mut data, out_w, out_h);
        }
    }

    // Step 4: DNG Opcode Lens Shading (GainMap & FixVignetteRadial)
    let do_lens = config.lens_correction == ToggleAuto::On
        || (config.lens_correction == ToggleAuto::Auto && !config.calibration_passthrough);
    if do_lens {
        if !meta.gain_maps.is_empty() {
            apply_gain_maps(&mut data, out_w, out_h, ch, &meta.gain_maps, x0, y0);
        }
        if let Some(v) = meta.vignette_radial {
            apply_radial_vignette(&mut data, out_w, out_h, ch, v);
        }
    }

    Ok(PreppedSensor {
        width: out_w,
        height: out_h,
        channels: ch,
        layout,
        data,
    })
}

/// CFA-aware isolated hot/dead pixel suppression: only replaces single-pixel impulses that exceed
/// ALL 8 same-color 2-step neighbors by a large margin (leaving real sharp edges/stars intact).
fn suppress_cfa_impulse_pixels(data: &mut [f32], w: usize, h: usize) {
    let src = data.to_vec();
    data.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
        if y < 2 || y + 2 >= h {
            return;
        }
        for x in 2..(w - 2) {
            let v = src[y * w + x];
            let n = [
                src[(y - 2) * w + (x - 2)],
                src[(y - 2) * w + x],
                src[(y - 2) * w + (x + 2)],
                src[y * w + (x - 2)],
                src[y * w + (x + 2)],
                src[(y + 2) * w + (x - 2)],
                src[(y + 2) * w + x],
                src[(y + 2) * w + (x + 2)],
            ];
            let mut max_n = f32::NEG_INFINITY;
            let mut min_n = f32::INFINITY;
            let mut sum = 0.0f32;
            for &nv in &n {
                max_n = max_n.max(nv);
                min_n = min_n.min(nv);
                sum += nv;
            }
            let mean = sum * 0.125;
            let spread = (max_n - min_n).max(0.015);
            // Hot pixel: strictly far above max neighbor
            if v > max_n + 4.5 * spread && v > 0.15 {
                row[x] = mean;
            } else if v < min_n - 4.5 * spread && mean > 0.08 && v < 0.005 {
                // Dead pixel stuck at black inside lit region
                row[x] = mean;
            }
        }
    });
}

fn apply_gain_maps(
    data: &mut [f32],
    w: usize,
    _h: usize,
    ch: usize,
    maps: &[luma_core::GainMap],
    x0: usize,
    y0: usize,
) {
    for gm in maps {
        let r_pitch = gm.row_pitch.max(1) as usize;
        let c_pitch = gm.col_pitch.max(1) as usize;
        let top = gm.top as usize;
        let left = gm.left as usize;
        let bottom = gm.bottom as usize;
        let right = gm.right as usize;
        data.par_chunks_mut(w * ch)
            .enumerate()
            .for_each(|(y, row)| {
                let sy = y + y0;
                if sy < top || sy >= bottom || (sy - top) % r_pitch != 0 {
                    return;
                }
                for x in 0..w {
                    let sx = x + x0;
                    if sx < left || sx >= right || (sx - left) % c_pitch != 0 {
                        continue;
                    }
                    for c in 0..ch {
                        if c >= gm.plane as usize && c < (gm.plane + gm.planes) as usize {
                            let p_idx = c - gm.plane as usize;
                            let gain = gm.sample(sy, sx, p_idx).clamp(0.2, 8.0);
                            row[x * ch + c] *= gain;
                        }
                    }
                }
            });
    }
}

fn apply_radial_vignette(data: &mut [f32], w: usize, h: usize, ch: usize, k: [f64; 7]) {
    let cx = k[5] * (w as f64);
    let cy = k[6] * (h as f64);
    let max_r2 = cx.max(w as f64 - cx).powi(2) + cy.max(h as f64 - cy).powi(2);
    let inv_max_r2 = 1.0 / max_r2.max(1.0);
    data.par_chunks_mut(w * ch)
        .enumerate()
        .for_each(|(y, row)| {
            let dy = y as f64 - cy;
            let dy2 = dy * dy;
            for x in 0..w {
                let dx = x as f64 - cx;
                let r2 = (dx * dx + dy2) * inv_max_r2;
                let g = 1.0
                    + r2 * (k[0] + r2 * (k[1] + r2 * (k[2] + r2 * (k[3] + r2 * k[4]))));
                let gf = (g as f32).clamp(0.5, 4.0);
                for c in 0..ch {
                    row[x * ch + c] *= gf;
                }
            }
        });
}

/// Apply white-balance multipliers in-place to `PreppedSensor` and return the effective
/// per-channel sensor saturation thresholds `[clip_r, clip_g, clip_b]` after WB scaling.
pub fn apply_wb_to_prepped(prepped: &mut PreppedSensor, wb: [f32; 3]) -> [f32; 3] {
    let w = prepped.width;
    let ch = prepped.channels;
    match &prepped.layout {
        SensorLayout::Bayer(pat) | SensorLayout::NonBayerCfa(pat) if ch == 1 => {
            let pat = pat.clone();
            prepped
                .data
                .par_chunks_mut(w)
                .enumerate()
                .for_each(|(y, row)| {
                    for (x, px) in row.iter_mut().enumerate() {
                        let c = pat.color_at(x, y);
                        *px *= wb[c];
                    }
                });
        }
        SensorLayout::LinearRgb if ch >= 3 => {
            prepped.data.par_chunks_mut(ch).for_each(|px| {
                px[0] *= wb[0];
                px[1] *= wb[1];
                px[2] *= wb[2];
            });
        }
        _ => {}
    }
    // Nominal sensor saturation was 1.0 before WB; after WB, channel c clips at ~0.995 * wb[c].
    [wb[0] * 0.995, wb[1] * 0.995, wb[2] * 0.995]
}
