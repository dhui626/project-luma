use crate::adaptation::{adapt_matrix, AdaptationMethod};
use crate::illuminant::{cct_duv_to_xy, dng_illuminant_cct, xy_to_cct_duv, xy_to_xyz, xyz_to_xy, D50_XYZ, D65_XYZ};
use crate::matrix::{Mat3, Mat3f};
use crate::spaces::XYZ_D65_TO_REC2020;
use luma_core::RawMetadata;

/// Complete camera-to-working-space colorimetric transform.
#[derive(Debug, Clone)]
pub struct CameraColorTransform {
    /// Converts white-balanced camera RGB to working Linear Rec.2020 (D65).
    pub wb_cam_to_rec2020: Mat3f,
    /// Converts white-balanced camera RGB to CIE XYZ (D65).
    pub wb_cam_to_xyz_d65: Mat3f,
    /// Applied white balance multipliers [R, G, B] (normalized with min=1 or G=1).
    pub wb_multipliers: [f32; 3],
    /// Estimated or selected scene correlated color temperature in Kelvin.
    pub scene_cct_k: f32,
    /// Estimated or selected scene Duv tint offset.
    pub scene_duv: f32,
}

/// Default fallback XYZ_D50 -> Camera matrix (sRGB-like D50) when a file lacks ColorMatrix tags.
const FALLBACK_XYZ_D50_TO_CAM: Mat3 = Mat3([
    [3.1338561, -1.6168667, -0.4906146],
    [-0.9787684, 1.9161415, 0.0334540],
    [0.0719453, -0.2289914, 1.4052427],
]);

/// Interpolate a DNG dual-illuminant matrix pair by reciprocal color temperature (mireds).
fn interp_dual(
    m1: Option<Mat3>,
    m2: Option<Mat3>,
    t1: f64,
    t2: f64,
    cct: f64,
) -> Option<Mat3> {
    match (m1, m2) {
        (Some(a), Some(b)) => {
            let (lo_t, hi_t, lo_m, hi_m) = if t1 <= t2 {
                (t1, t2, a, b)
            } else {
                (t2, t1, b, a)
            };
            if (hi_t - lo_t).abs() < 1.0 {
                return Some(lo_m);
            }
            let inv_t = 1.0 / cct.clamp(lo_t, hi_t);
            let inv_lo = 1.0 / lo_t;
            let inv_hi = 1.0 / hi_t;
            let g = ((inv_t - inv_lo) / (inv_hi - inv_lo)).clamp(0.0, 1.0);
            Some(lo_m.lerp(hi_m, g))
        }
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}

/// Build camera-to-Rec.2020 transform according to the Adobe DNG 1.6/1.7 colorimetric pipeline.
///
/// - `wb_multipliers`: optional override multipliers `[R, G, B]`; if None, derived from `AsShotNeutral` or `as_shot_wb_multipliers`.
/// - `manual_cct_tint`: optional `(kelvin, tint_slider_neg100_to_100)`.
/// - `warmth_slider`: relative warmth shift `[-100, +100]` (positive = warmer).
/// - `adaptation_degree`: chromatic adaptation strength `[0, 1]` (1.0 = full adaptation).
pub fn build_camera_transform(
    meta: &RawMetadata,
    wb_multipliers_in: Option<[f32; 3]>,
    manual_cct_tint: Option<(f32, f32)>,
    warmth_slider: f32,
    adaptation_degree: f64,
) -> CameraColorTransform {
    let ab = Mat3::diag([
        meta.analog_balance[0].max(1e-4) as f64,
        meta.analog_balance[1].max(1e-4) as f64,
        meta.analog_balance[2].max(1e-4) as f64,
    ]);
    let cm1 = meta.color_matrix_1.map(Mat3::from_f32);
    let cm2 = meta.color_matrix_2.map(Mat3::from_f32);
    let cc1 = meta.camera_calibration_1.map(Mat3::from_f32);
    let cc2 = meta.camera_calibration_2.map(Mat3::from_f32);
    let fm1 = meta.forward_matrix_1.map(Mat3::from_f32);
    let fm2 = meta.forward_matrix_2.map(Mat3::from_f32);

    let t1 = meta
        .calibration_illuminant_1
        .map(dng_illuminant_cct)
        .unwrap_or(2856.0);
    let t2 = meta
        .calibration_illuminant_2
        .map(dng_illuminant_cct)
        .unwrap_or(6504.0);

    // Helper: XYZ_D50 -> Camera neutral matrix at a given CCT
    let xyz_to_cam_at = |cct: f64| -> Mat3 {
        let cm = interp_dual(cm1, cm2, t1, t2, cct).unwrap_or(FALLBACK_XYZ_D50_TO_CAM);
        let cc = interp_dual(cc1, cc2, t1, t2, cct).unwrap_or(Mat3::IDENTITY);
        ab.mul(cc).mul(cm)
    };

    // Determine camera neutral vector w_cam (camera response to neutral white surface)
    let base_cam_neutral: [f64; 3] = if let Some(m) = wb_multipliers_in {
        [
            1.0 / (m[0].max(1e-5) as f64),
            1.0 / (m[1].max(1e-5) as f64),
            1.0 / (m[2].max(1e-5) as f64),
        ]
    } else if let Some(asn) = meta.as_shot_neutral {
        [
            asn[0].max(1e-5) as f64,
            asn[1].max(1e-5) as f64,
            asn[2].max(1e-5) as f64,
        ]
    } else if let Some(wb) = meta.as_shot_wb_multipliers {
        [
            1.0 / (wb[0].max(1e-5) as f64),
            1.0 / (wb[1].max(1e-5) as f64),
            1.0 / (wb[2].max(1e-5) as f64),
        ]
    } else {
        // Neutral D65 camera response from ColorMatrix
        xyz_to_cam_at(6504.0).mul_vec(D65_XYZ)
    };

    // Iteratively solve for scene CCT & Duv from camera neutral (DNG Spec Section 6)
    let mut cct = 5500.0;
    let mut duv = 0.0;
    for _ in 0..8 {
        let xyz_to_cam = xyz_to_cam_at(cct);
        let cam_to_xyz = xyz_to_cam.invert().unwrap_or(Mat3::IDENTITY);
        let xyz = cam_to_xyz.mul_vec(base_cam_neutral);
        let (x, y) = xyz_to_xy(xyz);
        let (next_cct, next_duv) = xy_to_cct_duv(x, y);
        let diff = (next_cct - cct).abs();
        cct = next_cct;
        duv = next_duv;
        if diff < 0.5 {
            break;
        }
    }

    // Apply manual Kelvin/Tint or relative warmth adjustments
    let (target_cct, target_duv, cam_neutral) = if let Some((k, tint)) = manual_cct_tint {
        let tk = (k as f64).clamp(1800.0, 25000.0);
        // Tint slider [-100, +100] maps to Duv [-0.03, +0.03] (positive tint = magenta = negative Duv)
        let td = (-(tint as f64) * 0.0003).clamp(-0.04, 0.04);
        let (tx, ty) = cct_duv_to_xy(tk, td);
        let target_xyz = xy_to_xyz(tx, ty);
        let cn = xyz_to_cam_at(tk).mul_vec(target_xyz);
        (tk, td, cn)
    } else if warmth_slider.abs() > 1e-4 {
        // Warmth slider [-100, +100] shifts target illuminant in mireds (~ +/- 100 mireds)
        // Positive warmth => warmer image => assume a slightly higher illuminant CCT so more red/amber remains
        let mired = 1e6 / cct;
        let shifted_mired = (mired - (warmth_slider as f64) * 1.1).clamp(40.0, 580.0);
        let tk = (1e6 / shifted_mired).clamp(1800.0, 25000.0);
        let (tx, ty) = cct_duv_to_xy(tk, duv);
        let target_xyz = xy_to_xyz(tx, ty);
        let cn = xyz_to_cam_at(tk).mul_vec(target_xyz);
        (tk, duv, cn)
    } else {
        (cct, duv, base_cam_neutral)
    };

    // White balance multipliers normalized so Green = 1.0 (preserving scene luminance calibration)
    let g_ref = cam_neutral[1].max(1e-6);
    let wb_mult = [
        g_ref / cam_neutral[0].max(1e-6),
        1.0,
        g_ref / cam_neutral[2].max(1e-6),
    ];

    // Compute WB Camera -> CIE XYZ (D65) directly with consistent Bradford chromatic adaptation
    // (avoids CAT16-to-D50 / Bradford-to-D65 mismatch and prevents cool cast on daylight photos when adaptation_degree < 1).
    let d50_to_d65 = adapt_matrix(D50_XYZ, D65_XYZ, AdaptationMethod::Bradford, 1.0);
    let wb_cam_to_xyz_d65 = if let Some(fm) = interp_dual(fm1, fm2, t1, t2, target_cct) {
        // DNG ForwardMatrix maps ReferenceCameraRGB (white-balanced by CameraNeutral / AnalogBalance*CC) to XYZ_D50.
        let cc = interp_dual(cc1, cc2, t1, t2, target_cct).unwrap_or(Mat3::IDENTITY);
        let ab_cc = ab.mul(cc);
        let ab_cc_inv = ab_cc.invert().unwrap_or(Mat3::IDENTITY);
        let ref_neutral = ab_cc_inv.mul_vec(cam_neutral);
        let d_ref = Mat3::diag([
            1.0 / ref_neutral[0].max(1e-6),
            1.0 / ref_neutral[1].max(1e-6),
            1.0 / ref_neutral[2].max(1e-6),
        ]);
        // Input to our pipeline stage is already multiplied by `wb_mult`, so undo `wb_mult` first:
        let wb_inv = Mat3::diag([1.0 / wb_mult[0], 1.0 / wb_mult[1], 1.0 / wb_mult[2]]);
        let raw_to_xyz_d50 = fm.mul(d_ref).mul(ab_cc_inv);
        let m = raw_to_xyz_d50.mul(wb_inv);
        // Normalize Y row so [1, 1, 1] maps to D50_XYZ (Y = 1.0)
        let w_out = m.mul_vec([1.0, 1.0, 1.0]);
        let y_scale = 1.0 / w_out[1].max(1e-6);
        let wb_to_d50 = Mat3::diag([y_scale, y_scale, y_scale]).mul(m);
        d50_to_d65.mul(wb_to_d50)
    } else {
        // ColorMatrix path: XYZ -> Camera -> invert -> single-step Bradford adaptation directly to D65
        let xyz_to_cam = xyz_to_cam_at(target_cct);
        let cam_to_xyz = xyz_to_cam.invert().unwrap_or(Mat3::IDENTITY);
        let wb_inv = Mat3::diag([1.0 / wb_mult[0], 1.0 / wb_mult[1], 1.0 / wb_mult[2]]);
        let wb_to_xyz_scene = cam_to_xyz.mul(wb_inv);
        let scene_white_xyz = wb_to_xyz_scene.mul_vec([1.0, 1.0, 1.0]);
        let y_norm = 1.0 / scene_white_xyz[1].max(1e-6);
        let scene_white_norm = [
            scene_white_xyz[0] * y_norm,
            1.0,
            scene_white_xyz[2] * y_norm,
        ];
        // Direct single-step scene -> D65 adaptation: exact Identity at D65 (zero cool cast!),
        // and smooth partial preservation of warm tungsten/sunset ambiance when degree < 1.0.
        let cat_to_d65 = adapt_matrix(
            scene_white_norm,
            D65_XYZ,
            AdaptationMethod::Bradford,
            adaptation_degree,
        );
        cat_to_d65
            .mul(Mat3::diag([y_norm, y_norm, y_norm]))
            .mul(wb_to_xyz_scene)
    };

    let wb_cam_to_rec2020 = XYZ_D65_TO_REC2020.mul(wb_cam_to_xyz_d65);

    CameraColorTransform {
        wb_cam_to_rec2020: wb_cam_to_rec2020.to_f32(),
        wb_cam_to_xyz_d65: wb_cam_to_xyz_d65.to_f32(),
        wb_multipliers: [wb_mult[0] as f32, wb_mult[1] as f32, wb_mult[2] as f32],
        scene_cct_k: target_cct as f32,
        scene_duv: target_duv as f32,
    }
}
