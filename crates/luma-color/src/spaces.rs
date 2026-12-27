use crate::matrix::{Mat3, Mat3f};
use luma_core::OutputColorSpace;

// Exact ITU-R BT.2020 (D65) <-> CIE XYZ (D65)
pub const REC2020_TO_XYZ_D65: Mat3 = Mat3([
    [0.6369580483012914, 0.1446169035862083, 0.1688809751641721],
    [0.2627002120112671, 0.6779980715188708, 0.0593017164698620],
    [0.0000000000000000, 0.0280726930490874, 1.0609850577107910],
]);

pub const XYZ_D65_TO_REC2020: Mat3 = Mat3([
    [1.7166511879712674, -0.3556707837763923, -0.2533662813736597],
    [-0.6666843518324892, 1.6164812366349395, 0.0157685458139111],
    [0.0176398574453108, -0.0427706132578085, 0.9421031212354738],
]);

// IEC 61966-2-1 sRGB (D65) <-> CIE XYZ (D65)
pub const SRGB_TO_XYZ_D65: Mat3 = Mat3([
    [0.4124564, 0.3575761, 0.1804375],
    [0.2126729, 0.7151522, 0.0721750],
    [0.0193339, 0.1191920, 0.9503041],
]);

pub const XYZ_D65_TO_SRGB: Mat3 = Mat3([
    [3.2404542, -1.5371385, -0.4985314],
    [-0.9692660, 1.8760108, 0.0415560],
    [0.0556434, -0.2040259, 1.0572252],
]);

// Display P3 (D65) <-> CIE XYZ (D65)
pub const DISPLAY_P3_TO_XYZ_D65: Mat3 = Mat3([
    [0.4865709486482162, 0.2656676931690931, 0.1982172852343625],
    [0.2289745640697488, 0.6917385218365064, 0.0792869140937450],
    [0.0000000000000000, 0.0451133818589026, 1.0439443689009760],
]);

pub const XYZ_D65_TO_DISPLAY_P3: Mat3 = Mat3([
    [2.4934969119414250, -0.9313836179191239, -0.4027107844507168],
    [-0.8294889695615747, 1.7626640603183463, 0.0236246858419436],
    [0.0358458302437845, -0.0761723892680418, 0.9568845240076872],
]);

// Adobe RGB (1998) (D65) <-> CIE XYZ (D65)
pub const ADOBE_RGB_TO_XYZ_D65: Mat3 = Mat3([
    [0.5767309, 0.1855540, 0.1881852],
    [0.2973769, 0.6273491, 0.0752741],
    [0.0270343, 0.0706872, 0.9911085],
]);

pub const XYZ_D65_TO_ADOBE_RGB: Mat3 = Mat3([
    [2.0413690, -0.5649464, -0.3446944],
    [-0.9692660, 1.8760108, 0.0415560],
    [0.0134474, -0.1183897, 1.0154096],
]);

// Pre-composed Linear Rec.2020 -> Output Linear RGB constant matrices (zero per-pixel f64 multiply!)
const REC2020_TO_SRGB_F32: Mat3f = Mat3f([
    [1.6604910, -0.5876411, -0.0728499],
    [-0.1245505, 1.1328999, -0.0083494],
    [-0.0181508, -0.1005789, 1.1187297],
]);
const REC2020_TO_P3_F32: Mat3f = Mat3f([
    [1.3435782, -0.2821797, -0.0613986],
    [-0.0652975, 1.0757879, -0.0104905],
    [0.0028218, -0.0195985, 1.0167767],
]);
const REC2020_TO_ADOBE_F32: Mat3f = Mat3f([
    [1.1324197, -0.0954524, -0.0369673],
    [-0.1245505, 1.1328999, -0.0083494],
    [-0.0079786, -0.0642341, 1.0722127],
]);

#[inline(always)]
pub fn rec2020_to_output_matrix(space: OutputColorSpace) -> Mat3f {
    match space {
        OutputColorSpace::Srgb | OutputColorSpace::LinearSrgb => REC2020_TO_SRGB_F32,
        OutputColorSpace::DisplayP3 => REC2020_TO_P3_F32,
        OutputColorSpace::AdobeRgb => REC2020_TO_ADOBE_F32,
        OutputColorSpace::Rec2020 | OutputColorSpace::LinearRec2020 => Mat3f::IDENTITY,
    }
}

pub fn output_to_rec2020_matrix(space: OutputColorSpace) -> Mat3f {
    match space {
        OutputColorSpace::Srgb | OutputColorSpace::LinearSrgb => {
            XYZ_D65_TO_REC2020.mul(SRGB_TO_XYZ_D65).to_f32()
        }
        OutputColorSpace::DisplayP3 => XYZ_D65_TO_REC2020.mul(DISPLAY_P3_TO_XYZ_D65).to_f32(),
        OutputColorSpace::AdobeRgb => XYZ_D65_TO_REC2020.mul(ADOBE_RGB_TO_XYZ_D65).to_f32(),
        OutputColorSpace::Rec2020 | OutputColorSpace::LinearRec2020 => Mat3f::IDENTITY,
    }
}

/// Linear Rec.2020 luminance (ITU-R BT.2020 Y coefficients).
#[inline(always)]
pub fn rec2020_luma(rgb: [f32; 3]) -> f32 {
    0.26270021 * rgb[0] + 0.67799807 * rgb[1] + 0.05930172 * rgb[2]
}

/// Piecewise sRGB OETF (linear -> encoded) via exact sqrt-indexed 4096-entry LUT (<1e-6 error, zero powf).
#[inline(always)]
pub fn srgb_oetf(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    if x <= 0.0031308 {
        return 12.92 * x;
    }
    static LUT: std::sync::OnceLock<[f32; 4097]> = std::sync::OnceLock::new();
    let lut = LUT.get_or_init(|| {
        let mut t = [0.0f32; 4097];
        for i in 0..=4096 {
            let u = i as f32 / 4096.0;
            let v = u * u;
            t[i] = if v <= 0.0031308 {
                12.92 * v
            } else {
                1.055 * v.powf(1.0 / 2.4) - 0.055
            };
        }
        t
    });
    let pos = x.sqrt() * 4096.0;
    let idx = (pos as usize).min(4095);
    let frac = pos - idx as f32;
    lut[idx] + frac * (lut[idx + 1] - lut[idx])
}

/// Piecewise sRGB EOTF (encoded -> linear).
#[inline(always)]
pub fn srgb_eotf(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

/// Apply the appropriate OETF for the target OutputColorSpace.
#[inline(always)]
pub fn apply_output_oetf(v: f32, space: OutputColorSpace) -> f32 {
    match space {
        OutputColorSpace::Srgb | OutputColorSpace::DisplayP3 => srgb_oetf(v),
        OutputColorSpace::AdobeRgb => v.clamp(0.0, 1.0).powf(256.0 / 563.0),
        OutputColorSpace::Rec2020 => {
            let x = v.clamp(0.0, 1.0);
            const ALPHA: f32 = 1.0992968;
            const BETA: f32 = 0.018053969;
            if x < BETA {
                4.5 * x
            } else {
                ALPHA * x.powf(0.45) - (ALPHA - 1.0)
            }
        }
        OutputColorSpace::LinearRec2020 | OutputColorSpace::LinearSrgb => v.max(0.0),
    }
}

// =========================================================================
// OKLab / OKLCH (Björn Ottosson) directly from Linear Rec.2020 (D65)
// =========================================================================
// Computed as M1_oklab_xyz * REC2020_TO_XYZ_D65 (using Ottosson's exact XYZ->LMS matrix):
// M1_xyz = [[0.8189330101, 0.3618667424, -0.1288597137],
//           [0.0329845436, 0.9293118715,  0.0361456387],
//           [0.0482003018, 0.2643662691,  0.6338517070]]
const REC2020_TO_OKLMS: Mat3f = Mat3f([
    [0.6166884418, 0.3601590705, 0.0230432935],
    [0.2651401962, 0.6358564847, 0.0990302336],
    [0.1001506451, 0.2040043234, 0.6963246774],
]);

const OKLMS_TO_REC2020: Mat3f = Mat3f([
    [2.1401404110, -1.2463559505, 0.1064317259],
    [-0.8848324528, 2.1631727207, -0.2783615921],
    [-0.0485790580, -0.4544909080, 1.5023562946],
]);

#[inline(always)]
pub fn rec2020_to_oklab(rgb: [f32; 3]) -> [f32; 3] {
    let lms = REC2020_TO_OKLMS.mul_vec(rgb);
    let l = lms[0].cbrt();
    let m = lms[1].cbrt();
    let s = lms[2].cbrt();
    [
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    ]
}

#[inline(always)]
pub fn oklab_to_rec2020(lab: [f32; 3]) -> [f32; 3] {
    let l_ = lab[0] + 0.3963377774 * lab[1] + 0.2158037573 * lab[2];
    let m_ = lab[0] - 0.1055613458 * lab[1] - 0.0638541728 * lab[2];
    let s_ = lab[0] - 0.0894841775 * lab[1] - 1.2914855480 * lab[2];
    let lms = [l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_];
    OKLMS_TO_REC2020.mul_vec(lms)
}

#[inline(always)]
pub fn oklab_to_oklch(lab: [f32; 3]) -> [f32; 3] {
    let c = (lab[1] * lab[1] + lab[2] * lab[2]).sqrt();
    let h = lab[2].atan2(lab[1]);
    [lab[0], c, h]
}

#[inline(always)]
pub fn oklch_to_oklab(lch: [f32; 3]) -> [f32; 3] {
    [lch[0], lch[1] * lch[2].cos(), lch[1] * lch[2].sin()]
}

// =========================================================================
// CIE L*a*b* (D65) and CIEDE2000 (Sharma et al. 2005)
// =========================================================================

pub fn xyz_d65_to_cielab(xyz: [f64; 3]) -> [f64; 3] {
    let f = |t: f64| -> f64 {
        const DELTA: f64 = 6.0 / 29.0;
        const DELTA3: f64 = DELTA * DELTA * DELTA;
        if t > DELTA3 {
            t.cbrt()
        } else {
            t / (3.0 * DELTA * DELTA) + 4.0 / 29.0
        }
    };
    let fx = f(xyz[0] / crate::illuminant::D65_XYZ[0]);
    let fy = f(xyz[1] / crate::illuminant::D65_XYZ[1]);
    let fz = f(xyz[2] / crate::illuminant::D65_XYZ[2]);
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

/// Exact CIEDE2000 color difference formula (Sharma, Wu, Dalal 2005).
pub fn ciede2000(lab1: [f64; 3], lab2: [f64; 3]) -> f64 {
    let (l1, a1, b1) = (lab1[0], lab1[1], lab1[2]);
    let (l2, a2, b2) = (lab2[0], lab2[1], lab2[2]);

    let c1 = (a1 * a1 + b1 * b1).sqrt();
    let c2 = (a2 * a2 + b2 * b2).sqrt();
    let c_bar = 0.5 * (c1 + c2);
    let c_bar7 = c_bar.powi(7);
    let g = 0.5 * (1.0 - (c_bar7 / (c_bar7 + 25.0_f64.powi(7))).sqrt());

    let a1p = (1.0 + g) * a1;
    let a2p = (1.0 + g) * a2;
    let c1p = (a1p * a1p + b1 * b1).sqrt();
    let c2p = (a2p * a2p + b2 * b2).sqrt();

    let hp = |ap: f64, b: f64| -> f64 {
        if ap.abs() < 1e-12 && b.abs() < 1e-12 {
            0.0
        } else {
            let deg = b.atan2(ap).to_degrees();
            if deg < 0.0 {
                deg + 360.0
            } else {
                deg
            }
        }
    };
    let h1p = hp(a1p, b1);
    let h2p = hp(a2p, b2);

    let dlp = l2 - l1;
    let dcp = c2p - c1p;

    let dhp = if c1p * c2p == 0.0 {
        0.0
    } else if (h2p - h1p).abs() <= 180.0 {
        h2p - h1p
    } else if h2p - h1p > 180.0 {
        h2p - h1p - 360.0
    } else {
        h2p - h1p + 360.0
    };
    let d_big_hp = 2.0 * (c1p * c2p).sqrt() * (dhp * 0.5).to_radians().sin();

    let l_bar_p = 0.5 * (l1 + l2);
    let c_bar_p = 0.5 * (c1p + c2p);
    let h_bar_p = if c1p * c2p == 0.0 {
        h1p + h2p
    } else if (h1p - h2p).abs() <= 180.0 {
        0.5 * (h1p + h2p)
    } else if h1p + h2p < 360.0 {
        0.5 * (h1p + h2p + 360.0)
    } else {
        0.5 * (h1p + h2p - 360.0)
    };

    let t = 1.0 - 0.17 * (h_bar_p - 30.0).to_radians().cos()
        + 0.24 * (2.0 * h_bar_p).to_radians().cos()
        + 0.32 * (3.0 * h_bar_p + 6.0).to_radians().cos()
        - 0.20 * (4.0 * h_bar_p - 63.0).to_radians().cos();

    let d_theta = 30.0 * (-(((h_bar_p - 275.0) / 25.0).powi(2))).exp();
    let c_bar_p7 = c_bar_p.powi(7);
    let rc = 2.0 * (c_bar_p7 / (c_bar_p7 + 25.0_f64.powi(7))).sqrt();
    let sl = 1.0
        + (0.015 * (l_bar_p - 50.0).powi(2)) / (20.0 + (l_bar_p - 50.0).powi(2)).sqrt();
    let sc = 1.0 + 0.045 * c_bar_p;
    let sh = 1.0 + 0.015 * c_bar_p * t;
    let rt = -(2.0 * d_theta).to_radians().sin() * rc;

    let tl = dlp / sl;
    let tc = dcp / sc;
    let th = d_big_hp / sh;
    (tl * tl + tc * tc + th * th + rt * tc * th).max(0.0).sqrt()
}
