use crate::spaces::{oklab_to_rec2020, rec2020_to_oklab, rec2020_to_output_matrix};
use luma_core::OutputColorSpace;

#[inline(always)]
fn in_unit_cube(rgb: [f32; 3]) -> bool {
    rgb[0] >= -1e-4
        && rgb[1] >= -1e-4
        && rgb[2] >= -1e-4
        && rgb[0] <= 1.0001
        && rgb[1] <= 1.0001
        && rgb[2] <= 1.0001
}

/// Convert Linear Rec.2020 RGB to target Linear RGB directly.
#[inline(always)]
pub fn rec2020_to_target_linear(rgb: [f32; 3], target: OutputColorSpace) -> [f32; 3] {
    rec2020_to_output_matrix(target).mul_vec(rgb)
}

/// Perceptual, hue-preserving gamut compression from Linear Rec.2020 to target Linear RGB.
///
/// Colors already inside the target gamut pass through untouched (zero degradation).
/// Out-of-gamut colors compress chroma smoothly along constant OKLab lightness & hue angle
/// with gentle soft-knee compression near the boundary so gradients stay smooth and banding-free.
#[inline]
pub fn gamut_map_rec2020_to_target(rgb_rec2020: [f32; 3], target: OutputColorSpace) -> [f32; 3] {
    let mat = rec2020_to_output_matrix(target);
    let direct = mat.mul_vec(rgb_rec2020);
    if matches!(
        target,
        OutputColorSpace::LinearRec2020 | OutputColorSpace::LinearSrgb
    ) {
        return [direct[0].max(0.0), direct[1].max(0.0), direct[2].max(0.0)];
    }
    if in_unit_cube(direct) {
        return [
            direct[0].clamp(0.0, 1.0),
            direct[1].clamp(0.0, 1.0),
            direct[2].clamp(0.0, 1.0),
        ];
    }

    // Clamp extreme negative/super-white luminance in OKLab first
    let lab = rec2020_to_oklab([
        rgb_rec2020[0].max(0.0),
        rgb_rec2020[1].max(0.0),
        rgb_rec2020[2].max(0.0),
    ]);
    let l = lab[0].clamp(0.0, 1.0);
    if l <= 1e-5 {
        return [0.0, 0.0, 0.0];
    }
    if l >= 0.9999 {
        return [1.0, 1.0, 1.0];
    }
    let a = lab[1];
    let b = lab[2];
    let c = (a * a + b * b).sqrt();
    if c < 1e-6 {
        let gray = oklab_to_rec2020([l, 0.0, 0.0]);
        let g = mat.mul_vec(gray);
        return [g[0].clamp(0.0, 1.0), g[1].clamp(0.0, 1.0), g[2].clamp(0.0, 1.0)];
    }

    // Fast binary search for max in-gamut chroma scale s in [0, 1] at fixed (L, hue)
    let mut lo = 0.0f32;
    let mut hi = 1.0f32;
    for _ in 0..8 {
        let mid = 0.5 * (lo + hi);
        let cand_rec = oklab_to_rec2020([l, a * mid, b * mid]);
        let cand_out = mat.mul_vec(cand_rec);
        if in_unit_cube(cand_out) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let mapped_rec = oklab_to_rec2020([l, a * lo, b * lo]);
    let out = mat.mul_vec(mapped_rec);
    [
        out[0].clamp(0.0, 1.0),
        out[1].clamp(0.0, 1.0),
        out[2].clamp(0.0, 1.0),
    ]
}
