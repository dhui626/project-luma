use crate::MAX_DECODE_PIXELS;
use luma_core::{
    CfaPattern, LumaError, Orientation, RawData, RawImage, RawMetadata, Result, SensorLayout,
};
use rawler::decoders::RawDecodeParams;
use rawler::rawsource::RawSource;
use rawler::RawImageData;
use std::path::Path;

pub fn decode_with_rawler(bytes: &[u8], hint_path: &Path) -> Result<RawImage> {
    let rawsource = RawSource::new_from_slice(bytes);
    let decoder = rawler::get_decoder(&rawsource)
        .map_err(|e| LumaError::Decode(format!("rawler decoder init failed: {e}")))?;

    let params = RawDecodeParams::default();
    let raw = decoder
        .raw_image(&rawsource, &params, false)
        .map_err(|e| LumaError::Decode(format!("rawler decode failed: {e}")))?;
    let md = decoder.raw_metadata(&rawsource, &params).ok();

    let w = raw.width;
    let h = raw.height;
    let cpp = raw.cpp.max(1);
    if w == 0 || h == 0 || w.saturating_mul(h) > MAX_DECODE_PIXELS {
        return Err(LumaError::Decode(format!(
            "Invalid decoded RAW dimensions: {w}x{h}"
        )));
    }

    let ext = hint_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("RAW")
        .to_ascii_uppercase();

    let mut meta = RawMetadata::default();
    meta.make = Some(raw.clean_make.clone()).filter(|s| !s.is_empty());
    meta.model = Some(raw.clean_model.clone()).filter(|s| !s.is_empty());
    meta.input_format = ext;
    meta.decoder_backend = "rawler".to_string();
    meta.raw_width = w;
    meta.raw_height = h;
    meta.orientation = Orientation::from_exif(raw.orientation.to_u16());
    meta.is_linear_dng = cpp >= 3;

    // Black & white levels
    let bl = &raw.blacklevel.levels;
    if !bl.is_empty() {
        for i in 0..4 {
            let r = bl[i % bl.len()];
            meta.black_level[i] = r.as_f32();
        }
    }
    let wl = &raw.whitelevel.0;
    if !wl.is_empty() {
        for i in 0..4 {
            meta.white_level[i] = wl[i % wl.len()] as f32;
        }
    }

    // Active area / crop rect from rawler
    if let Some(crop) = raw.crop_area {
        meta.active_area = Some([
            crop.p.y,
            crop.p.x,
            crop.p.y + crop.d.h,
            crop.p.x + crop.d.w,
        ]);
    }

    // Camera white balance multipliers
    let wb = raw.wb_coeffs;
    if wb[0].is_finite() && wb[1].is_finite() && wb[2].is_finite() && wb[1] > 0.0 && wb[0] > 0.0 {
        let g = wb[1];
        meta.as_shot_wb_multipliers = Some([wb[0] / g, 1.0, wb[2] / g, 1.0]);
        meta.as_shot_neutral = Some([g / wb[0], 1.0, g / wb[2]]);
    }

    // Color matrix (XYZ_D65 or D50 -> Camera) from rawler
    // Note: rawler's `color_matrix` maps XYZ_D65 -> Cam in standard D65 illuminant key
    if let Some(cm_d65) = raw.color_matrix.get(&rawler::imgop::xyz::Illuminant::D65) {
        if cm_d65.len() >= 9 {
            meta.color_matrix_1 = Some([
                [cm_d65[0], cm_d65[1], cm_d65[2]],
                [cm_d65[3], cm_d65[4], cm_d65[5]],
                [cm_d65[6], cm_d65[7], cm_d65[8]],
            ]);
            meta.calibration_illuminant_1 = Some(21); // D65
        }
    } else if let Some((_, cm_any)) = raw.color_matrix.iter().next() {
        if cm_any.len() >= 9 {
            meta.color_matrix_1 = Some([
                [cm_any[0], cm_any[1], cm_any[2]],
                [cm_any[3], cm_any[4], cm_any[5]],
                [cm_any[6], cm_any[7], cm_any[8]],
            ]);
            meta.calibration_illuminant_1 = Some(21);
        }
    }

    if let Some(md) = md {
        if let Some(iso) = md.exif.iso_speed_ratings {
            meta.iso = Some(iso as u32);
        }
        if let Some(exp) = md.exif.exposure_time {
            meta.exposure_time_s = Some(exp.as_f32() as f64);
        }
        if let Some(fnm) = md.exif.fnumber {
            meta.f_number = Some(fnm.as_f32() as f64);
        }
        if let Some(fl) = md.exif.focal_length {
            meta.focal_length_mm = Some(fl.as_f32() as f64);
        }
        if let Some(bias) = md.exif.exposure_bias {
            if bias.d != 0 {
                meta.exposure_bias_ev = Some(bias.n as f64 / bias.d as f64);
            }
        }
        if let Some(dt) = md.exif.date_time_original {
            meta.datetime_original = Some(dt);
        }
        if let Some(lens) = md.exif.lens_model {
            meta.lens_model = Some(lens);
        }
    }

    let layout = if cpp >= 3 {
        SensorLayout::LinearRgb
    } else {
        let cfa = &raw.photometric;
        match cfa {
            rawler::rawimage::RawPhotometricInterpretation::Cfa(cfg) => {
                let cfa_pat = &cfg.cfa;
                let cw = cfa_pat.width;
                let ch = cfa_pat.height;
                if cw == 2 && ch == 2 {
                    let mut p = [1u8; 4];
                    for y in 0..2 {
                        for x in 0..2 {
                            p[y * 2 + x] = cfa_pat.color_at(y, x).min(2) as u8;
                        }
                    }
                    SensorLayout::Bayer(CfaPattern::from_2x2(p))
                } else {
                    let mut p = Vec::with_capacity(cw * ch);
                    for y in 0..ch {
                        for x in 0..cw {
                            p.push(cfa_pat.color_at(y, x).min(2) as u8);
                        }
                    }
                    SensorLayout::NonBayerCfa(CfaPattern::Custom {
                        width: cw,
                        height: ch,
                        pattern: p,
                    })
                }
            }
            rawler::rawimage::RawPhotometricInterpretation::LinearRaw => SensorLayout::LinearRgb,
            rawler::rawimage::RawPhotometricInterpretation::BlackIsZero => SensorLayout::LinearGray,
        }
    };

    let data = match raw.data {
        RawImageData::Integer(v) => {
            meta.is_floating_point = false;
            // Guard ONLY against genuine bit-depth shifts (e.g. 12-bit WhiteLevel=4095 on a 16-bit
            // left-shifted 0..65535 bitstream) using a sampled 99th percentile (> 2.5x wl_max) so
            // normal sensor clipping/border pixels (e.g. Panasonic RW2 4095 vs wl=3995) NEVER falsely rescale!
            let wl_max = meta.white_level.iter().copied().fold(0.0f32, f32::max);
            if wl_max > 0.0 && !v.is_empty() {
                let step = (v.len() / 8192).max(1);
                let mut sample: Vec<u16> = v.iter().step_by(step).copied().collect();
                sample.sort_unstable();
                let p99 = sample[(sample.len() * 99) / 100] as f32;
                if p99 > wl_max * 2.5 {
                    let target_wl = if p99 > 16383.0 {
                        65535.0f32
                    } else if p99 > 4095.0 {
                        16383.0f32
                    } else {
                        4095.0f32
                    };
                    let scale = target_wl / wl_max;
                    for c in 0..4 {
                        meta.white_level[c] = (meta.white_level[c] * scale).min(65535.0);
                        meta.black_level[c] *= scale;
                    }
                }
            }
            RawData::U16(v)
        }
        RawImageData::Float(v) => {
            meta.is_floating_point = true;
            RawData::F32(v)
        }
    };

    Ok(RawImage {
        data,
        width: w,
        height: h,
        channels: cpp,
        layout,
        metadata: meta,
    })
}

pub fn extract_rawler_preview(bytes: &[u8]) -> Result<Option<Vec<u8>>> {
    let rawsource = RawSource::new_from_slice(bytes);
    let decoder = rawler::get_decoder(&rawsource)
        .map_err(|e| LumaError::Decode(format!("rawler preview init failed: {e}")))?;
    let params = RawDecodeParams::default();
    if let Ok(Some(img)) = decoder.full_image(&rawsource, &params) {
        let _ = img;
    }
    Ok(None)
}
