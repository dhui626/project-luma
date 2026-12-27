use crate::matrix::Mat3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdaptationMethod {
    Cat16,
    Bradford,
}

/// CAT16 cone response matrix (CIE 2016 / CAM16).
pub const M_CAT16: Mat3 = Mat3([
    [0.401288, 0.650173, -0.051461],
    [-0.250268, 1.204414, 0.045854],
    [-0.002079, 0.048952, 0.953127],
]);

/// Bradford cone response matrix (ICC v2/v4 standard).
pub const M_BRADFORD: Mat3 = Mat3([
    [0.8951000, 0.2664000, -0.1614000],
    [-0.7502000, 1.7135000, 0.0367000],
    [0.0389000, -0.0685000, 1.0296000],
]);

/// Build a 3x3 chromatic adaptation matrix in CIE XYZ from `src_white` to `dst_white`.
/// `degree` in `[0.0, 1.0]` controls partial adaptation (1.0 = full adaptation, 0.0 = identity).
pub fn adapt_matrix(
    src_white: [f64; 3],
    dst_white: [f64; 3],
    method: AdaptationMethod,
    degree: f64,
) -> Mat3 {
    let d = degree.clamp(0.0, 1.0);
    if d <= 1e-9 {
        return Mat3::IDENTITY;
    }
    let m = match method {
        AdaptationMethod::Cat16 => M_CAT16,
        AdaptationMethod::Bradford => M_BRADFORD,
    };
    let m_inv = m.invert().unwrap_or(Mat3::IDENTITY);
    let src_lms = m.mul_vec(src_white);
    let dst_lms = m.mul_vec(dst_white);

    let scale = [
        1.0 + d * (dst_lms[0] / src_lms[0].max(1e-9) - 1.0),
        1.0 + d * (dst_lms[1] / src_lms[1].max(1e-9) - 1.0),
        1.0 + d * (dst_lms[2] / src_lms[2].max(1e-9) - 1.0),
    ];

    m_inv.mul(Mat3::diag(scale)).mul(m)
}
