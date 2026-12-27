/// Standard CIE white points (Y = 1.0).
pub const D50_XYZ: [f64; 3] = [0.96422, 1.00000, 0.82521];
pub const D65_XYZ: [f64; 3] = [0.95047, 1.00000, 1.08883];

/// Map EXIF/DNG CalibrationIlluminant light-source code to nominal CCT in Kelvin.
pub fn dng_illuminant_cct(code: u16) -> f64 {
    match code {
        1 => 5500.0,  // Daylight
        2 => 4200.0,  // Fluorescent
        3 => 2856.0,  // Tungsten (incandescent)
        4 => 5500.0,  // Flash
        9 => 5500.0,  // Fine weather
        10 => 6500.0, // Cloudy weather
        11 => 7500.0, // Shade
        12 => 6430.0, // Daylight fluorescent (D 5700 - 7100K)
        13 => 5000.0, // Day white fluorescent (N 4600 - 5400K)
        14 => 4200.0, // Cool white fluorescent (W 3900 - 4500K)
        15 => 3450.0, // White fluorescent (WW 3200 - 3700K)
        17 => 2856.0, // Standard light A
        18 => 4874.0, // Standard light B
        19 => 6774.0, // Standard light C
        20 => 5503.0, // D55
        21 => 6504.0, // D65
        22 => 7504.0, // D75
        23 => 5003.0, // D50
        24 => 3200.0, // ISO studio tungsten
        _ => 5500.0,
    }
}

#[inline]
pub fn xy_to_xyz(x: f64, y: f64) -> [f64; 3] {
    let y = y.max(1e-6);
    [x / y, 1.0, (1.0 - x - y) / y]
}

#[inline]
pub fn xyz_to_xy(xyz: [f64; 3]) -> (f64, f64) {
    let sum = xyz[0] + xyz[1] + xyz[2];
    if sum.abs() < 1e-12 {
        return (0.31271, 0.32902);
    }
    (xyz[0] / sum, xyz[1] / sum)
}

/// Convert CIE xy to CIE 1960 UCS (u, v).
#[inline]
fn xy_to_uv60(x: f64, y: f64) -> (f64, f64) {
    let denom = (-2.0 * x + 12.0 * y + 3.0).max(1e-9);
    (4.0 * x / denom, 6.0 * y / denom)
}

/// Convert CIE 1960 UCS (u, v) back to CIE xy.
#[inline]
fn uv60_to_xy(u: f64, v: f64) -> (f64, f64) {
    let denom = (2.0 * u - 8.0 * v + 4.0).max(1e-9);
    (3.0 * u / denom, 2.0 * v / denom)
}

/// Planckian / CIE daylight locus xy approximation (Kang et al. 2002 + CIE D-series blend).
pub fn cct_to_locus_xy(cct: f64) -> (f64, f64) {
    let t = cct.clamp(1667.0, 25000.0);
    let t2 = t * t;
    let t3 = t2 * t;

    // Planckian locus (Kang et al.)
    let xp = if t <= 4000.0 {
        -0.2661239e9 / t3 - 0.2343589e6 / t2 + 0.8776956e3 / t + 0.179910
    } else {
        -3.0258469e9 / t3 + 2.1070379e6 / t2 + 0.2226347e3 / t + 0.240390
    };
    let yp = if t <= 2222.0 {
        -1.1063814 * xp.powi(3) - 1.34811020 * xp.powi(2) + 2.18555832 * xp - 0.20219683
    } else if t <= 4000.0 {
        -0.9549476 * xp.powi(3) - 1.37418593 * xp.powi(2) + 2.09137015 * xp - 0.16748867
    } else {
        3.0817580 * xp.powi(3) - 5.87338670 * xp.powi(2) + 3.75112997 * xp - 0.37001483
    };

    if t < 4000.0 {
        return (xp, yp);
    }

    // CIE Daylight locus (4000K..25000K)
    let xd = if t <= 7000.0 {
        -4.6070e9 / t3 + 2.9678e6 / t2 + 0.09911e3 / t + 0.244063
    } else {
        -2.0064e9 / t3 + 1.9018e6 / t2 + 0.24748e3 / t + 0.237040
    };
    let yd = -3.000 * xd * xd + 2.870 * xd - 0.275;

    // Smooth blend between Planckian (<=4000K) and CIE daylight (>=5000K), matching DNG convention
    let w = ((t - 4000.0) / 1000.0).clamp(0.0, 1.0);
    (xp * (1.0 - w) + xd * w, yp * (1.0 - w) + yd * w)
}

/// Compute CIE xy from CCT (Kelvin) and Duv (perpendicular offset in CIE 1960 UCS, positive = green, negative = magenta).
pub fn cct_duv_to_xy(cct: f64, duv: f64) -> (f64, f64) {
    let t = cct.clamp(1667.0, 25000.0);
    let (x0, y0) = cct_to_locus_xy(t);
    if duv.abs() < 1e-8 {
        return (x0, y0);
    }
    let dt = (t * 0.002).max(1.0);
    let (x1, y1) = cct_to_locus_xy((t + dt).min(25000.0));
    let (u0, v0) = xy_to_uv60(x0, y0);
    let (u1, v1) = xy_to_uv60(x1, y1);
    let du = u1 - u0;
    let dv = v1 - v0;
    let len = (du * du + dv * dv).sqrt().max(1e-12);
    // Normal vector in UCS pointing toward green (+v direction as T increases -> u decreases, v decreases, so normal (-dv, du) points +v when du < 0)
    let mut nu = -dv / len;
    let mut nv = du / len;
    if nv < 0.0 {
        nu = -nu;
        nv = -nv;
    }
    uv60_to_xy(u0 + nu * duv, v0 + nv * duv)
}

/// Estimate CCT (Kelvin) and Duv from CIE xy chromaticity by minimizing CIE 1960 UCS distance to the locus.
pub fn xy_to_cct_duv(x: f64, y: f64) -> (f64, f64) {
    let (ut, vt) = xy_to_uv60(x, y);
    // Initial estimate via Hernandez-Andres (1999)
    let n = (x - 0.3320) / (0.1858 - y).clamp(-10.0, 10.0);
    let mut t_est = (-449.0 * n.powi(3) + 3525.0 * n.powi(2) - 6823.3 * n + 5520.33)
        .clamp(1800.0, 25000.0);

    let dist_sq_mired = |mired: f64| -> f64 {
        let t = (1e6 / mired).clamp(1667.0, 25000.0);
        let (lx, ly) = cct_to_locus_xy(t);
        let (lu, lv) = xy_to_uv60(lx, ly);
        (ut - lu).powi(2) + (vt - lv).powi(2)
    };
    let mut best_m = 1e6 / t_est;
    let mut best_d = dist_sq_mired(best_m);
    for step in 0..=40 {
        let m = 40.0 + (580.0 - 40.0) * (step as f64 / 40.0);
        let d = dist_sq_mired(m);
        if d < best_d {
            best_d = d;
            best_m = m;
        }
    }
    let mut lo = (best_m - 20.0).max(40.0);
    let mut hi = (best_m + 20.0).min(599.0);
    let phi = 0.6180339887498949;
    for _ in 0..32 {
        let m1 = hi - phi * (hi - lo);
        let m2 = lo + phi * (hi - lo);
        if dist_sq_mired(m1) < dist_sq_mired(m2) {
            hi = m2;
        } else {
            lo = m1;
        }
    }
    t_est = (1e6 / (0.5 * (lo + hi))).clamp(1667.0, 25000.0);

    let (lx, ly) = cct_to_locus_xy(t_est);
    let (lu, lv) = xy_to_uv60(lx, ly);
    let dist = ((ut - lu).powi(2) + (vt - lv).powi(2)).sqrt();
    let sign = if vt >= lv { 1.0 } else { -1.0 };
    (t_est, sign * dist)
}
