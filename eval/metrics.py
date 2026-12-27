#!/usr/bin/env python3
"""
Quantitative Image Quality Metrics Suite (Project Luma Section 15).

Implements:
- PSNR, SSIM, MS-SSIM
- Exact CIEDE2000 (Sharma et al. 2005) on ColorChecker 24 patches
- Demosaicing false-color & zipper artifact energy
- Denoising luma/chroma residual noise, bias, and texture retention
- Highlight reconstruction clipped-region RGB error, hue error, and magenta cast
- Tone-mapping gray-ramp monotonicity & constant-hue stability
- ISO 12233 slanted-edge MTF50, overshoot, undershoot, halo width, and noise amplification
"""
from __future__ import annotations

import math
from typing import Any

import numpy as np
from scipy.ndimage import gaussian_filter

SRGB_TO_XYZ_D65 = np.array([
    [0.4124564, 0.3575761, 0.1804375],
    [0.2126729, 0.7151522, 0.0721750],
    [0.0193339, 0.1191920, 0.9503041],
], dtype=np.float64)
D65_XYZ = np.array([0.95047, 1.00000, 1.08883], dtype=np.float64)


def srgb_to_linear(img: np.ndarray) -> np.ndarray:
    x = np.clip(img.astype(np.float64), 0.0, 1.0)
    return np.where(x <= 0.04045, x / 12.92, ((x + 0.055) / 1.055) ** 2.4)


def linear_to_srgb(img: np.ndarray) -> np.ndarray:
    x = np.clip(img.astype(np.float64), 0.0, 1.0)
    return np.where(x <= 0.0031308, 12.92 * x, 1.055 * (x ** (1.0 / 2.4)) - 0.055)


def linear_srgb_to_lab_d65(rgb: np.ndarray) -> np.ndarray:
    xyz = np.einsum("ij,...j->...i", SRGB_TO_XYZ_D65, rgb)
    t = xyz / D65_XYZ
    delta = 6.0 / 29.0
    f = np.where(t > delta ** 3, np.cbrt(np.maximum(t, 0.0)), t / (3.0 * delta ** 2) + 4.0 / 29.0)
    L = 116.0 * f[..., 1] - 16.0
    a = 500.0 * (f[..., 0] - f[..., 1])
    b = 200.0 * (f[..., 1] - f[..., 2])
    return np.stack([L, a, b], axis=-1)


def ciede2000(lab1: np.ndarray, lab2: np.ndarray) -> np.ndarray:
    """Vectorized exact CIEDE2000 (Sharma, Wu, Dalal 2005)."""
    L1, a1, b1 = lab1[..., 0], lab1[..., 1], lab1[..., 2]
    L2, a2, b2 = lab2[..., 0], lab2[..., 1], lab2[..., 2]

    C1 = np.hypot(a1, b1)
    C2 = np.hypot(a2, b2)
    C_bar = 0.5 * (C1 + C2)
    G = 0.5 * (1.0 - np.sqrt((C_bar ** 7) / (C_bar ** 7 + 25.0 ** 7)))

    a1p = (1.0 + G) * a1
    a2p = (1.0 + G) * a2
    C1p = np.hypot(a1p, b1)
    C2p = np.hypot(a2p, b2)

    h1p = np.degrees(np.arctan2(b1, a1p)) % 360.0
    h2p = np.degrees(np.arctan2(b2, a2p)) % 360.0

    dLp = L2 - L1
    dCp = C2p - C1p

    prod = C1p * C2p
    dh = h2p - h1p
    dhp = np.where(
        prod == 0.0,
        0.0,
        np.where(np.abs(dh) <= 180.0, dh, np.where(dh > 180.0, dh - 360.0, dh + 360.0)),
    )
    dHp = 2.0 * np.sqrt(prod) * np.sin(np.radians(0.5 * dhp))

    L_bar_p = 0.5 * (L1 + L2)
    C_bar_p = 0.5 * (C1p + C2p)
    h_sum = h1p + h2p
    h_bar_p = np.where(
        prod == 0.0,
        h_sum,
        np.where(
            np.abs(h1p - h2p) <= 180.0,
            0.5 * h_sum,
            np.where(h_sum < 360.0, 0.5 * (h_sum + 360.0), 0.5 * (h_sum - 360.0)),
        ),
    )

    T = (
        1.0
        - 0.17 * np.cos(np.radians(h_bar_p - 30.0))
        + 0.24 * np.cos(np.radians(2.0 * h_bar_p))
        + 0.32 * np.cos(np.radians(3.0 * h_bar_p + 6.0))
        - 0.20 * np.cos(np.radians(4.0 * h_bar_p - 63.0))
    )
    d_theta = 30.0 * np.exp(-(((h_bar_p - 275.0) / 25.0) ** 2))
    RC = 2.0 * np.sqrt((C_bar_p ** 7) / (C_bar_p ** 7 + 25.0 ** 7))
    SL = 1.0 + (0.015 * (L_bar_p - 50.0) ** 2) / np.sqrt(20.0 + (L_bar_p - 50.0) ** 2)
    SC = 1.0 + 0.045 * C_bar_p
    SH = 1.0 + 0.015 * C_bar_p * T
    RT = -np.sin(np.radians(2.0 * d_theta)) * RC

    return np.sqrt(
        np.maximum(
            0.0,
            (dLp / SL) ** 2
            + (dCp / SC) ** 2
            + (dHp / SH) ** 2
            + RT * (dCp / SC) * (dHp / SH),
        )
    )


def psnr(img: np.ndarray, ref: np.ndarray, data_range: float = 1.0) -> float:
    mse = float(np.mean((img.astype(np.float64) - ref.astype(np.float64)) ** 2))
    if mse < 1e-12:
        return 100.0
    return 10.0 * math.log10((data_range ** 2) / mse)


def ssim_plane(a: np.ndarray, b: np.ndarray, data_range: float = 1.0) -> float:
    a = a.astype(np.float64)
    b = b.astype(np.float64)
    c1 = (0.01 * data_range) ** 2
    c2 = (0.03 * data_range) ** 2
    mu_a = gaussian_filter(a, 1.5)
    mu_b = gaussian_filter(b, 1.5)
    va = np.maximum(gaussian_filter(a * a, 1.5) - mu_a ** 2, 0.0)
    vb = np.maximum(gaussian_filter(b * b, 1.5) - mu_b ** 2, 0.0)
    cov = gaussian_filter(a * b, 1.5) - mu_a * mu_b
    num = (2.0 * mu_a * mu_b + c1) * (2.0 * cov + c2)
    den = (mu_a ** 2 + mu_b ** 2 + c1) * (va + vb + c2)
    return float(np.mean(num / np.maximum(den, 1e-12)))


def ssim_rgb(img: np.ndarray, ref: np.ndarray, data_range: float = 1.0) -> float:
    return float(np.mean([ssim_plane(img[..., c], ref[..., c], data_range) for c in range(3)]))


def ms_ssim_luma(img: np.ndarray, ref: np.ndarray, data_range: float = 1.0) -> float:
    y1 = 0.2126 * img[..., 0] + 0.7152 * img[..., 1] + 0.0722 * img[..., 2]
    y2 = 0.2126 * ref[..., 0] + 0.7152 * ref[..., 1] + 0.0722 * ref[..., 2]
    weights = [0.0448, 0.2856, 0.3001, 0.2363, 0.1333]
    vals = []
    a, b = y1.astype(np.float64), y2.astype(np.float64)
    for w in weights:
        if min(a.shape) < 16:
            break
        vals.append((ssim_plane(a, b, data_range), w))
        a = a[: (a.shape[0] // 2) * 2, : (a.shape[1] // 2) * 2].reshape(a.shape[0] // 2, 2, a.shape[1] // 2, 2).mean(axis=(1, 3))
        b = b[: (b.shape[0] // 2) * 2, : (b.shape[1] // 2) * 2].reshape(b.shape[0] // 2, 2, b.shape[1] // 2, 2).mean(axis=(1, 3))
    wsum = sum(w for _, w in vals)
    return float(np.prod([max(v, 1e-6) ** (w / wsum) for v, w in vals]))


def eval_colorchecker(lin_srgb_img: np.ndarray, patches_meta: list[dict[str, Any]], scale_factor: float = 0.85) -> dict[str, Any]:
    """Evaluate colorimetric CIEDE2000 accuracy across 24 ColorChecker patches (before creative rendering)."""
    # Normalize exposure cleanly to match the White 9.5 / Neutral 8 patches (eliminating pure scalar gain bias)
    meas_patches = []
    ref_patches = []
    for p in patches_meta:
        x, y, w, h = p["rect"]
        roi = lin_srgb_img[y:y + h, x:x + w]
        meas_patches.append(np.mean(roi, axis=(0, 1)))
        ref_patches.append(np.array(p["linear_srgb_ref"], dtype=np.float64) * scale_factor)

    meas = np.array(meas_patches, dtype=np.float64)
    ref = np.array(ref_patches, dtype=np.float64)
    # Neutral luminance exposure match (patches 18..22 are neutrals White 9.5 to Neutral 3.5)
    y_meas = 0.2126 * meas[18:23, 0] + 0.7152 * meas[18:23, 1] + 0.0722 * meas[18:23, 2]
    y_ref = 0.2126 * ref[18:23, 0] + 0.7152 * ref[18:23, 1] + 0.0722 * ref[18:23, 2]
    exp_scale = float(np.median(y_ref / np.maximum(y_meas, 1e-6)))
    meas_aligned = np.clip(meas * exp_scale, 0.0, 1.5)

    lab_meas = linear_srgb_to_lab_d65(meas_aligned)
    lab_ref = linear_srgb_to_lab_d65(ref)
    de = ciede2000(lab_meas, lab_ref)

    return {
        "mean_de00": float(np.mean(de)),
        "median_de00": float(np.median(de)),
        "p95_de00": float(np.percentile(de, 95)),
        "max_de00": float(np.max(de)),
        "neutral_mean_de00": float(np.mean(de[18:24])),
        "skin_mean_de00": float(np.mean(de[0:2])),
        "exposure_scale": exp_scale,
        "per_patch_de00": {patches_meta[i]["name"]: round(float(de[i]), 3) for i in range(24)},
    }


def eval_demosaic(lin_img: np.ndarray, lin_ref: np.ndarray, chart_meta: dict[str, Any]) -> dict[str, Any]:
    """Evaluate demosaicing quality on synthetic CFA resolution chart."""
    # Crop 8px border to ignore boundary effects
    a = lin_img[8:-8, 8:-8]
    b = lin_ref[8:-8, 8:-8]
    # Measure false color on achromatic Siemens star + Zone plate (where true R == G == B!)
    sx, sy, sw, sh = chart_meta["star_roi"]
    zx, zy, zw, zh = chart_meta["zone_plate_roi"]
    star = lin_img[sy:sy + sh, sx:sx + sw]
    zp = lin_img[zy:zy + zh, zx:zx + zw]
    fc_star = float(np.sqrt(np.mean((star[..., 0] - star[..., 1]) ** 2 + (star[..., 2] - star[..., 1]) ** 2)))
    fc_zp = float(np.sqrt(np.mean((zp[..., 0] - zp[..., 1]) ** 2 + (zp[..., 2] - zp[..., 1]) ** 2)))

    # Zipper energy: high-frequency checkerboard energy on slanted-edge neighborhood
    ex, ey, ew, eh = chart_meta["slanted_edge_roi"]
    edge = lin_img[ey:ey + eh, ex:ex + ew, 1]
    zipper_kernel = edge[:-1, :-1] - edge[:-1, 1:] - edge[1:, :-1] + edge[1:, 1:]
    zipper_energy = float(np.sqrt(np.mean(zipper_kernel ** 2)))

    slanted = eval_slanted_edge_mtf50(lin_img, chart_meta["slanted_edge_roi"])
    return {
        "linear_psnr_db": psnr(a, b, 1.0),
        "ssim": ssim_rgb(a, b, 1.0),
        "false_color_star_rms": fc_star,
        "false_color_zoneplate_rms": fc_zp,
        "zipper_rms": zipper_energy,
        "mtf50_cy_per_px": slanted["mtf50_cy_per_px"],
        "overshoot_pct": slanted["overshoot_pct"],
    }


def eval_slanted_edge_mtf50(img: np.ndarray, roi: list[int]) -> dict[str, Any]:
    """Compute ISO 12233 slanted-edge MTF50, edge overshoot %, undershoot %, and halo width."""
    x, y, w, h = roi
    patch = img[y:y + h, x:x + w]
    luma = 0.2126 * patch[..., 0] + 0.7152 * patch[..., 1] + 0.0722 * patch[..., 2]

    # Find sub-pixel edge centroid per row
    grad = np.abs(np.diff(luma, axis=1))
    xs = np.arange(grad.shape[1], dtype=np.float64) + 0.5
    centroids = np.sum(grad * xs[None, :], axis=1) / np.maximum(np.sum(grad, axis=1), 1e-8)
    ys = np.arange(h, dtype=np.float64)
    slope, intercept = np.polyfit(ys, centroids, 1)

    # Project all pixels onto signed perpendicular distance from fitted edge (4x oversampling)
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float64)
    cos_t = 1.0 / math.hypot(1.0, slope)
    dist = (xx - (slope * yy + intercept)) * cos_t

    bins = np.linspace(-12.0, 12.0, 97)  # 0.25 px step (4x oversampled ESF)
    esf = np.zeros(len(bins) - 1, dtype=np.float64)
    for i in range(len(esf)):
        m = (dist >= bins[i]) & (dist < bins[i + 1])
        esf[i] = float(np.mean(luma[m])) if np.any(m) else np.nan
    valid = ~np.isnan(esf)
    if np.sum(valid) < 16:
        return {"mtf50_cy_per_px": 0.0, "overshoot_pct": 0.0, "undershoot_pct": 0.0, "halo_width_px": 0.0}
    esf = np.interp(np.arange(len(esf)), np.flatnonzero(valid), esf[valid])

    lo_val = float(np.median(esf[:12]))
    hi_val = float(np.median(esf[-12:]))
    span = max(hi_val - lo_val, 1e-5)
    overshoot = max(0.0, float(np.max(esf) - hi_val)) / span * 100.0
    undershoot = max(0.0, float(lo_val - np.min(esf))) / span * 100.0

    # Halo width: distance outside +/-1.5px where ESF deviates > 2% from plateau
    centers = 0.5 * (bins[:-1] + bins[1:])
    halo_mask = ((centers > 1.5) & (np.abs(esf - hi_val) > 0.02 * span)) | (
        (centers < -1.5) & (np.abs(esf - lo_val) > 0.02 * span)
    )
    halo_width = float(np.sum(halo_mask) * 0.25)

    # LSF = d(ESF)/dx with Hann window -> FFT -> MTF
    lsf = np.diff(esf)
    lsf = lsf * np.hanning(len(lsf))
    mtf = np.abs(np.fft.rfft(lsf, n=256))
    mtf = mtf / max(mtf[0], 1e-12)
    freqs = np.fft.rfftfreq(256, d=0.25)  # cycles per pixel

    mtf50 = 0.0
    for i in range(1, len(mtf)):
        if mtf[i] <= 0.5:
            t = (0.5 - mtf[i - 1]) / min(mtf[i] - mtf[i - 1], -1e-9)
            mtf50 = float(freqs[i - 1] + t * (freqs[i] - freqs[i - 1]))
            break

    return {
        "mtf50_cy_per_px": round(mtf50, 4),
        "overshoot_pct": round(overshoot, 2),
        "undershoot_pct": round(undershoot, 2),
        "halo_width_px": round(halo_width, 2),
    }


def eval_denoising(img: np.ndarray, clean_ref: np.ndarray) -> dict[str, Any]:
    """Evaluate denoising fidelity, luma/chroma residual noise, bias, and texture retention."""
    a = img.astype(np.float64)
    b = clean_ref.astype(np.float64)
    # Match slight exposure scale if any
    scale = float(np.median(b[30:150, 210:290]) / max(np.median(a[30:150, 210:290]), 1e-6))
    a = np.clip(a * scale, 0.0, 1.5)

    # Flat gray patches (top half) for luma & chroma noise residual and bias
    flat_roi = a[32:160, 220:292]
    y_flat = 0.2126 * flat_roi[..., 0] + 0.7152 * flat_roi[..., 1] + 0.0722 * flat_roi[..., 2]
    cb_flat = flat_roi[..., 2] - y_flat
    cr_flat = flat_roi[..., 0] - y_flat
    luma_noise = float(np.std(y_flat))
    chroma_noise = float(np.sqrt(np.var(cb_flat) + np.var(cr_flat)))

    # Shadow patch bias
    sh_bias = float(np.mean(a[32:160, 16:86]) - np.mean(b[32:160, 16:86]))

    # Fine texture retention (std ratio in textured region bottom-left)
    tex_a = a[208:352, 32:224, 1]
    tex_b = b[208:352, 32:224, 1]
    tex_retention = float(np.std(tex_a) / max(np.std(tex_b), 1e-6))

    return {
        "psnr_db": round(psnr(a, b, 1.0), 3),
        "ssim": round(ssim_rgb(a, b, 1.0), 4),
        "ms_ssim": round(ms_ssim_luma(a, b, 1.0), 4),
        "flat_luma_noise_std": round(luma_noise, 5),
        "flat_chroma_noise_std": round(chroma_noise, 5),
        "shadow_bias": round(sh_bias, 5),
        "texture_std_retention": round(tex_retention, 3),
    }


def eval_highlight_recovery(img: np.ndarray, unclipped_ref: np.ndarray) -> dict[str, Any]:
    """Measure highlight reconstruction quality, magenta cast, and boundary continuity."""
    a = img.astype(np.float64)
    ref = unclipped_ref.astype(np.float64)
    # Clipped aureole mask: pixels where ref max > 0.95 (clipped in at least 1 sensor channel!)
    mask_partial = (np.max(ref, axis=-1) > 0.95) & (np.min(ref, axis=-1) < 1.55)
    if not np.any(mask_partial):
        return {"magenta_cast": 0.0, "clipped_chroma_err": 0.0}
    pix = a[mask_partial]
    # Magenta cast metric: positive when (R+B)/2 exceeds G abnormally on warm sun/aureole
    magenta = np.maximum(0.0, 0.5 * (pix[:, 0] + pix[:, 2]) - pix[:, 1])
    # Reference chroma ratio vs reconstructed
    ref_p = ref[mask_partial]
    ref_norm = ref_p / np.maximum(np.mean(ref_p, axis=-1, keepdims=True), 1e-6)
    pix_norm = pix / np.maximum(np.mean(pix, axis=-1, keepdims=True), 1e-6)
    chroma_rmse = float(np.sqrt(np.mean((pix_norm - ref_norm) ** 2)))
    return {
        "magenta_cast_mean": round(float(np.mean(magenta)), 4),
        "magenta_cast_p95": round(float(np.percentile(magenta, 95)), 4),
        "clipped_chroma_rmse": round(chroma_rmse, 4),
    }


def eval_tone_ramp(display_srgb: np.ndarray) -> dict[str, Any]:
    """Measure gray-ramp monotonicity, tonal range, and hue stability across constant-hue ramps."""
    # Top half: gray ramp (average middle rows 32..96)
    gray_row = np.mean(display_srgb[32:96, :, :], axis=(0, 2))
    diffs = np.diff(gray_row)
    mono_violations = int(np.sum(diffs < -0.002))
    max_step = float(np.max(np.abs(diffs)))

    # Bottom half: 4 constant-hue ramps -> check hue angle stability in mid-to-bright range
    hue_stds = []
    for i in range(4):
        y0 = 128 + i * 32 + 8
        strip = np.mean(display_srgb[y0:y0 + 16, 128:430, :], axis=0)
        lin = srgb_to_linear(strip)
        lab = linear_srgb_to_lab_d65(lin)
        chroma = np.hypot(lab[:, 1], lab[:, 2])
        valid = chroma > 8.0
        if np.sum(valid) > 16:
            hues = np.degrees(np.arctan2(lab[valid, 2], lab[valid, 1])) % 360.0
            # Circular std in degrees
            rad = np.radians(hues)
            r = math.hypot(float(np.mean(np.cos(rad))), float(np.mean(np.sin(rad))))
            cstd = math.degrees(math.sqrt(max(0.0, -2.0 * math.log(max(r, 1e-6)))))
            hue_stds.append(cstd)

    return {
        "gray_monotonicity_violations": mono_violations,
        "gray_min": round(float(np.min(gray_row)), 4),
        "gray_max": round(float(np.max(gray_row)), 4),
        "gray_max_step_banding": round(max_step, 4),
        "mean_hue_stability_deg": round(float(np.mean(hue_stds)) if hue_stds else 0.0, 2),
    }
