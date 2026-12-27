#!/usr/bin/env python3
"""
Analytical Synthetic DNG Fixture Generator with Exact Mathematical Ground Truth.

Generates standards-compliant DNG 1.4/1.6 files readable by Luma, LibRaw (dcraw_emu),
ExifTool, and Apple CoreImage, alongside exact float32 linear ground-truth references (.npy/.json).
"""
from __future__ import annotations

import json
import math
import struct
from pathlib import Path
from typing import Any

import numpy as np

# Exact BabelColor X-Rite ColorChecker Classic 24 patch CIE L*a*b* (D50) -> linear sRGB (D65) references
# Source: Pascale (2006) BabelColor ColorChecker D65/sRGB reference values (linearized)
COLORCHECKER_24_NAMES = [
    "Dark Skin", "Light Skin", "Blue Sky", "Foliage", "Blue Flower", "Bluish Green",
    "Orange", "Purplish Blue", "Moderate Red", "Purple", "Yellow Green", "Orange Yellow",
    "Blue", "Green", "Red", "Yellow", "Magenta", "Cyan",
    "White 9.5", "Neutral 8", "Neutral 6.5", "Neutral 5", "Neutral 3.5", "Black 2",
]

COLORCHECKER_24_SRGB8 = np.array([
    [115, 82, 68], [194, 150, 130], [98, 122, 157], [87, 108, 67], [133, 128, 177], [103, 189, 170],
    [214, 126, 44], [80, 91, 166], [193, 90, 99], [94, 60, 108], [157, 188, 64], [224, 163, 46],
    [56, 61, 150], [70, 148, 73], [175, 54, 60], [231, 199, 31], [187, 86, 149], [8, 133, 161],
    [243, 243, 242], [200, 200, 200], [160, 160, 160], [122, 122, 121], [85, 85, 85], [52, 52, 52],
], dtype=np.float64)

# Standard matrices
SRGB_TO_XYZ_D65 = np.array([
    [0.4124564, 0.3575761, 0.1804375],
    [0.2126729, 0.7151522, 0.0721750],
    [0.0193339, 0.1191920, 0.9503041],
], dtype=np.float64)

D65_XYZ = np.array([0.95047, 1.00000, 1.08883], dtype=np.float64)
D50_XYZ = np.array([0.96422, 1.00000, 0.82521], dtype=np.float64)
STDA_XYZ = np.array([1.09850, 1.00000, 0.35585], dtype=np.float64)

M_BRADFORD = np.array([
    [0.8951000, 0.2664000, -0.1614000],
    [-0.7502000, 1.7135000, 0.0367000],
    [0.0389000, -0.0685000, 1.0296000],
], dtype=np.float64)


def bradford_adapt(src_w: np.ndarray, dst_w: np.ndarray) -> np.ndarray:
    m_inv = np.linalg.inv(M_BRADFORD)
    src_l = M_BRADFORD @ src_w
    dst_l = M_BRADFORD @ dst_w
    return m_inv @ np.diag(dst_l / src_l) @ M_BRADFORD


# Physically realistic CMOS sensor XYZ -> Camera matrices (modeled on real smartphone/mirrorless CFA
# spectral sensitivities where all visible ColorChecker patches produce strictly positive photon counts).
CAM_XYZ_TO_CAM_D65 = np.array([
    [0.7764, -0.1914, -0.1172],
    [-0.5840, 1.4561, 0.0908],
    [-0.1709, 0.3232, 0.4463],
], dtype=np.float64)

CAM_XYZ_TO_CAM_STDA = np.array([
    [1.0500, -0.4200, -0.0950],
    [-0.5200, 1.4100, 0.0650],
    [-0.1100, 0.2400, 0.4950],
], dtype=np.float64)


def srgb_to_linear(x: np.ndarray) -> np.ndarray:
    return np.where(x <= 0.04045, x / 12.92, ((x + 0.055) / 1.055) ** 2.4)


def linear_srgb_to_cam(lin_srgb: np.ndarray, illuminant: str = "D65") -> tuple[np.ndarray, np.ndarray]:
    """Map linear sRGB (D65) -> physical camera linear RGB and return (cam_rgb, as_shot_neutral)."""
    if illuminant == "StdA":
        d65_to_a = bradford_adapt(D65_XYZ, STDA_XYZ)
        xyz_scene = np.einsum("ij,...j->...i", d65_to_a @ SRGB_TO_XYZ_D65, lin_srgb)
        cam = np.einsum("ij,...j->...i", CAM_XYZ_TO_CAM_STDA, xyz_scene)
        white_cam = CAM_XYZ_TO_CAM_STDA @ STDA_XYZ
    else:
        xyz_scene = np.einsum("ij,...j->...i", SRGB_TO_XYZ_D65, lin_srgb)
        cam = np.einsum("ij,...j->...i", CAM_XYZ_TO_CAM_D65, xyz_scene)
        white_cam = CAM_XYZ_TO_CAM_D65 @ D65_XYZ

    # Normalize exposure so a 1.0 white reflector reaches ~0.92 in the brightest sensor channel (G)
    gain = 0.92 / max(float(white_cam[1]), 1e-6)
    cam_scaled = np.maximum(cam * gain, 0.0)
    as_shot_neutral = white_cam / max(float(white_cam[1]), 1e-6)
    return cam_scaled, as_shot_neutral


def mosaic_rggb(cam_rgb: np.ndarray) -> np.ndarray:
    h, w, _ = cam_rgb.shape
    cfa = np.zeros((h, w), dtype=np.float64)
    cfa[0::2, 0::2] = cam_rgb[0::2, 0::2, 0]  # R
    cfa[0::2, 1::2] = cam_rgb[0::2, 1::2, 1]  # G
    cfa[1::2, 0::2] = cam_rgb[1::2, 0::2, 1]  # G
    cfa[1::2, 1::2] = cam_rgb[1::2, 1::2, 2]  # B
    return cfa


def write_dng(
    path: Path,
    pixels: np.ndarray,
    *,
    is_linear_dng: bool = False,
    is_float32: bool = False,
    bits_per_sample: int = 16,
    black_level: list[float] | float = 512.0,
    white_level: float = 16383.0,
    as_shot_neutral: tuple[float, float, float] = (0.58, 1.0, 0.64),
    color_matrix_1: np.ndarray | None = None,
    color_matrix_2: np.ndarray | None = None,
    forward_matrix_1: np.ndarray | None = None,
    forward_matrix_2: np.ndarray | None = None,
    illuminant_1: int = 17,
    illuminant_2: int = 21,
    iso: int = 100,
    exposure_time: tuple[int, int] = (1, 125),
    f_number: tuple[int, int] = (28, 10),
    focal_length: tuple[int, int] = (240, 10),
    orientation: int = 1,
    noise_profile: list[float] | None = None,
    gain_map_opcode: bytes | None = None,
    active_area: list[int] | None = None,
    model_name: str = "Luma Synthetic Reference Sensor",
    make_name: str = "Project Luma",
) -> None:
    """Write a complete, standards-compliant Little-Endian DNG 1.4 file (readable by Luma & LibRaw)."""
    if is_linear_dng:
        assert pixels.ndim == 3 and pixels.shape[2] == 3
        h, w, spp = pixels.shape
        photometric = 34892  # LinearRaw
    else:
        assert pixels.ndim == 2
        h, w = pixels.shape
        spp = 1
        photometric = 32803  # CFA

    if is_float32:
        raw_bytes = np.ascontiguousarray(pixels.astype("<f4")).tobytes()
        bps = 32
        sample_fmt = 3
    else:
        raw_bytes = np.ascontiguousarray(pixels.astype("<u2")).tobytes()
        bps = bits_per_sample
        sample_fmt = 1

    if color_matrix_1 is None:
        color_matrix_1 = CAM_XYZ_TO_CAM_STDA
        color_matrix_2 = CAM_XYZ_TO_CAM_D65

    def pack_srational(vals: list[float], scale: int = 10000) -> bytes:
        b = bytearray()
        for v in vals:
            b.extend(struct.pack("<ii", int(round(v * scale)), scale))
        return bytes(b)

    def pack_rational(vals: list[float], scale: int = 10000) -> bytes:
        b = bytearray()
        for v in vals:
            b.extend(struct.pack("<II", max(0, int(round(v * scale))), scale))
        return bytes(b)

    def pack_ascii(s: str) -> bytes:
        return s.encode("ascii") + b"\x00"

    # Build EXIF SubIFD tags
    exif_tags: list[tuple[int, int, int, bytes]] = [
        (33434, 5, 1, struct.pack("<II", exposure_time[0], exposure_time[1])),
        (33437, 5, 1, struct.pack("<II", f_number[0], f_number[1])),
        (34855, 3, 1, struct.pack("<H", iso)),
        (36867, 2, 20, pack_ascii("2026:12:27 12:00:00")),
        (37386, 5, 1, struct.pack("<II", focal_length[0], focal_length[1])),
        (42036, 2, len("Luma Synth 24mm f/2.8") + 1, pack_ascii("Luma Synth 24mm f/2.8")),
    ]

    # Build IFD0 (single-IFD DNG valid per DNG 1.4 spec and accepted cleanly by LibRaw & Luma!)
    if isinstance(black_level, list):
        bl_vals = black_level
    else:
        bl_vals = [black_level]

    tags: list[tuple[int, int, int, bytes]] = [
        (254, 4, 1, struct.pack("<I", 0)),  # NewSubfileType = full-res
        (256, 4, 1, struct.pack("<I", w)),  # ImageWidth
        (257, 4, 1, struct.pack("<I", h)),  # ImageLength
        (258, 3, spp, struct.pack(f"<{spp}H", *([bps] * spp))),  # BitsPerSample
        (259, 3, 1, struct.pack("<H", 1)),  # Compression = Uncompressed
        (262, 3, 1, struct.pack("<H", photometric)),  # PhotometricInterpretation
        (271, 2, len(make_name) + 1, pack_ascii(make_name)),
        (272, 2, len(model_name) + 1, pack_ascii(model_name)),
        (273, 4, 1, struct.pack("<I", 0)),  # StripOffsets (patched)
        (274, 3, 1, struct.pack("<H", orientation)),
        (277, 3, 1, struct.pack("<H", spp)),  # SamplesPerPixel
        (278, 4, 1, struct.pack("<I", h)),  # RowsPerStrip
        (279, 4, 1, struct.pack("<I", len(raw_bytes))),  # StripByteCounts
        (284, 3, 1, struct.pack("<H", 1)),  # PlanarConfiguration = Chunky
        (305, 2, len("Luma SynthGen 1.0") + 1, pack_ascii("Luma SynthGen 1.0")),
        (339, 3, spp, struct.pack(f"<{spp}H", *([sample_fmt] * spp))),  # SampleFormat
        (34665, 4, 1, struct.pack("<I", 0)),  # EXIF SubIFD offset (patched)
        (50706, 1, 4, bytes([1, 4, 0, 0])),  # DNGVersion 1.4.0.0
        (50707, 1, 4, bytes([1, 4, 0, 0])),  # DNGBackwardVersion
        (50708, 2, len(model_name) + 1, pack_ascii(model_name)),  # UniqueCameraModel
        (50714, 5, len(bl_vals), pack_rational(bl_vals, 100)),  # BlackLevel
        (50717, 4, 1, struct.pack("<I", int(round(white_level))) if not is_float32 else struct.pack("<I", 1)),  # WhiteLevel
        (50721, 10, 9, pack_srational(color_matrix_1.flatten().tolist())),  # ColorMatrix1
        (50727, 5, 3, pack_rational([1.0, 1.0, 1.0], 10000)),  # AnalogBalance
        (50728, 5, 3, pack_rational(list(as_shot_neutral), 100000)),  # AsShotNeutral
        (50730, 10, 1, pack_srational([0.0], 100)),  # BaselineExposure
        (50778, 3, 1, struct.pack("<H", illuminant_1)),  # CalibrationIlluminant1
    ]

    if not is_linear_dng:
        tags.append((33421, 3, 2, struct.pack("<HH", 2, 2)))  # CFARepeatPatternDim
        tags.append((33422, 1, 4, bytes([0, 1, 1, 2])))  # CFAPattern RGGB
    if len(bl_vals) == 4:
        tags.append((50713, 3, 2, struct.pack("<HH", 2, 2)))  # BlackLevelRepeatDim
    if color_matrix_2 is not None:
        tags.append((50722, 10, 9, pack_srational(color_matrix_2.flatten().tolist())))
        tags.append((50779, 3, 1, struct.pack("<H", illuminant_2)))
    if forward_matrix_1 is not None:
        tags.append((50964, 10, 9, pack_srational(forward_matrix_1.flatten().tolist())))
    if forward_matrix_2 is not None:
        tags.append((50965, 10, 9, pack_srational(forward_matrix_2.flatten().tolist())))
    if active_area is not None:
        tags.append((50829, 4, 4, struct.pack("<4I", *active_area)))
    if noise_profile is not None:
        tags.append((51041, 12, len(noise_profile), struct.pack(f"<{len(noise_profile)}d", *noise_profile)))
    if gain_map_opcode is not None:
        tags.append((51009, 7, len(gain_map_opcode), gain_map_opcode))  # OpcodeList2

    tags.sort(key=lambda t: t[0])
    exif_tags.sort(key=lambda t: t[0])

    # Serialize TIFF container
    out = bytearray()
    out.extend(b"II")
    out.extend(struct.pack("<HI", 42, 8))

    def write_ifd(entries: list[tuple[int, int, int, bytes]]) -> dict[int, int]:
        start = len(out)
        table_len = 2 + len(entries) * 12 + 4
        data_off = start + table_len
        overflow = bytearray()
        patch_pos: dict[int, int] = {}

        out.extend(struct.pack("<H", len(entries)))
        for tag, ftype, count, payload in entries:
            out.extend(struct.pack("<HHI", tag, ftype, count))
            if tag in (273, 34665):
                patch_pos[tag] = len(out)
                out.extend(struct.pack("<I", 0))
            elif len(payload) <= 4:
                out.extend(payload + b"\x00" * (4 - len(payload)))
            else:
                out.extend(struct.pack("<I", data_off))
                overflow.extend(payload)
                if len(overflow) % 2 != 0:
                    overflow.append(0)
                data_off = start + table_len + len(overflow)
        out.extend(struct.pack("<I", 0))  # Next IFD = 0
        out.extend(overflow)
        if len(out) % 4 != 0:
            out.extend(b"\x00" * (4 - (len(out) % 4)))
        return patch_pos

    patches = write_ifd(tags)
    exif_offset = len(out)
    write_ifd(exif_tags)

    strip_offset = len(out)
    out.extend(raw_bytes)

    struct.pack_into("<I", out, patches[273], strip_offset)
    struct.pack_into("<I", out, patches[34665], exif_offset)

    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(out)


def build_gain_map_opcode(w: int, h: int, grid_h: int = 9, grid_w: int = 9, corner_boost: float = 1.6) -> bytes:
    """Build a valid DNG Opcode 9 (GainMap) binary payload correcting radial vignetting."""
    gains = []
    for r in range(grid_h):
        vy = (r / (grid_h - 1)) - 0.5
        for c in range(grid_w):
            vx = (c / (grid_w - 1)) - 0.5
            r2 = (vx * vx + vy * vy) * 2.0  # 0 at center, 1 at corners
            gains.append(float(1.0 + (corner_boost - 1.0) * r2))
    params = bytearray()
    params.extend(struct.pack(">IIIIIIIII", 0, 0, h, w, 0, 1, 1, 1, grid_h))
    params.extend(struct.pack(">I", grid_w))
    params.extend(struct.pack(">dddd", 1.0 / (grid_h - 1), 1.0 / (grid_w - 1), 0.0, 0.0))
    params.extend(struct.pack(">I", 1))
    for g in gains:
        params.extend(struct.pack(">f", g))

    opcode_list = bytearray()
    opcode_list.extend(struct.pack(">I", 1))  # 1 opcode
    opcode_list.extend(struct.pack(">IIII", 9, 0x01030000, 0, len(params)))
    opcode_list.extend(params)
    return bytes(opcode_list)


def generate_all_fixtures(out_dir: Path) -> dict[str, Any]:
    out_dir.mkdir(parents=True, exist_ok=True)
    manifest: dict[str, Any] = {"fixtures": {}}
    rng = np.random.default_rng(20261227)

    # ------------------------------------------------------------------
    # 1. ColorChecker 24 (D65 & Tungsten StdA) — Calibration Ground Truth
    # ------------------------------------------------------------------
    for illum in ("D65", "StdA"):
        patch_sz = 96
        gap = 12
        cols, rows = 6, 4
        w = cols * patch_sz + (cols + 1) * gap
        h = rows * patch_sz + (rows + 1) * gap
        lin_ref = np.full((h, w, 3), 0.18, dtype=np.float64)
        patch_rects = []
        cc_lin = srgb_to_linear(COLORCHECKER_24_SRGB8 / 255.0)
        for idx in range(24):
            r = idx // cols
            c = idx % cols
            y0 = gap + r * (patch_sz + gap)
            x0 = gap + c * (patch_sz + gap)
            lin_ref[y0:y0 + patch_sz, x0:x0 + patch_sz] = cc_lin[idx]
            patch_rects.append({
                "index": idx,
                "name": COLORCHECKER_24_NAMES[idx],
                "rect": [x0 + 16, y0 + 16, patch_sz - 32, patch_sz - 32],
                "srgb8_ref": COLORCHECKER_24_SRGB8[idx].tolist(),
                "linear_srgb_ref": cc_lin[idx].tolist(),
            })

        cam, asn = linear_srgb_to_cam(lin_ref * 0.85, illuminant=illum)
        cfa = mosaic_rggb(cam)
        u16 = np.clip(np.round(512.0 + cfa * (16383.0 - 512.0)), 0, 16383).astype(np.uint16)
        fname = f"colorchecker_{illum.lower()}.dng"
        write_dng(out_dir / fname, u16, as_shot_neutral=tuple(asn.tolist()), iso=100)
        np.save(out_dir / f"colorchecker_{illum.lower()}_ref.npy", (lin_ref * 0.85).astype(np.float32))
        manifest["fixtures"][fname] = {
            "category": "color_accuracy",
            "illuminant": illum,
            "scale_factor": 0.85,
            "patches": patch_rects,
        }

    # ------------------------------------------------------------------
    # 2. Resolution / Demosaicing Chart (Slanted Edge, Siemens Star, Zone Plate, Checker)
    # ------------------------------------------------------------------
    w, h = 768, 512
    lin_chart = np.full((h, w, 3), 0.18, dtype=np.float64)
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float64)

    # Quadrant TL (0..384, 0..256): ISO 12233 5-degree slanted high-contrast edge (exact MTF50!)
    angle = math.radians(5.0)
    dist_edge = (xx[:256, :384] - 192.0) * math.cos(angle) + (yy[:256, :384] - 128.0) * math.sin(angle)
    # Analytical smooth anti-aliased edge (sigma = 0.35 px)
    edge_val = 0.08 + 0.68 * 0.5 * (1.0 + np.tanh(dist_edge / 0.35))
    lin_chart[:256, :384, :] = edge_val[:, :, None]

    # Quadrant TR (384..768, 0..256): Siemens Star (36 cycles) for moire/false-color/aliasing
    sx = xx[:256, 384:] - 576.0
    sy = yy[:256, 384:] - 128.0
    rad = np.hypot(sx, sy)
    theta = np.arctan2(sy, sx)
    star = 0.40 + 0.32 * np.cos(36.0 * theta) * np.clip(rad / 12.0, 0.0, 1.0)
    mask_star = rad < 110.0
    lin_chart[:256, 384:][mask_star] = star[mask_star, None]

    # Quadrant BL (0..384, 256..512): Frequency-swept Zone Plate (false color & zipper stress test)
    zx = (xx[256:, :384] - 192.0) / 160.0
    zy = (yy[256:, :384] - 384.0) / 120.0
    zp = 0.40 + 0.30 * np.cos(math.pi * 68.0 * (zx * zx + zy * zy))
    lin_chart[256:, :384, :] = zp[:, :, None]

    # Quadrant BR (384..768, 256..512): Colored diagonal stripes & fine colored edges
    bx = xx[256:, 384:] - 384.0
    by = yy[256:, 384:] - 256.0
    diag = np.sin(0.65 * (bx + by))
    lin_chart[256:, 384:, 0] = np.clip(0.38 + 0.28 * diag, 0.04, 0.85)
    lin_chart[256:, 384:, 1] = np.clip(0.35 + 0.20 * np.cos(0.45 * (bx - by)), 0.04, 0.85)
    lin_chart[256:, 384:, 2] = np.clip(0.30 - 0.22 * diag, 0.04, 0.85)

    cam_ch, asn_ch = linear_srgb_to_cam(lin_chart, "D65")
    cfa_ch = mosaic_rggb(cam_ch)
    u16_ch = np.clip(np.round(512.0 + cfa_ch * (16383.0 - 512.0)), 0, 16383).astype(np.uint16)
    write_dng(out_dir / "resolution_chart.dng", u16_ch, as_shot_neutral=tuple(asn_ch.tolist()), iso=100)
    np.save(out_dir / "resolution_chart_ref.npy", lin_chart.astype(np.float32))
    manifest["fixtures"]["resolution_chart.dng"] = {
        "category": "demosaic_and_sharpen",
        "slanted_edge_roi": [128, 32, 128, 192],
        "star_roi": [460, 16, 232, 224],
        "zone_plate_roi": [32, 272, 320, 224],
    }

    # ------------------------------------------------------------------
    # 3. Poisson-Gaussian Noise Ladder (ISO 400, 1600, 6400) with NoiseProfile
    # ------------------------------------------------------------------
    nw, nh = 512, 384
    nyy, nxx = np.mgrid[0:nh, 0:nw].astype(np.float64)
    clean_scene = np.full((nh, nw, 3), 0.16, dtype=np.float64)
    # Uniform dark/mid/bright patches (top half) for residual noise & bias measurement
    patch_vals = [0.02, 0.06, 0.18, 0.42, 0.72]
    pw = nw // len(patch_vals)
    for i, pv in enumerate(patch_vals):
        clean_scene[16:176, i * pw + 8:(i + 1) * pw - 8, :] = pv
    # Fine texture + slanted edge + colored patch (bottom half) for detail retention measurement
    tex = 0.22 + 0.10 * np.sin(nxx[192:368, 16:240] * 0.75) * np.cos(nyy[192:368, 16:240] * 0.55)
    clean_scene[192:368, 16:240, :] = tex[:, :, None]
    # Sharp step edge + skin/foliage color patches
    clean_scene[192:368, 256:380, :] = np.where(nxx[192:368, 256:380, None] > 318, 0.52, 0.08)
    clean_scene[192:280, 392:496, :] = srgb_to_linear(np.array([194, 150, 130]) / 255.0) * 0.65
    clean_scene[288:368, 392:496, :] = srgb_to_linear(np.array([87, 108, 67]) / 255.0) * 0.65

    cam_clean, asn_n = linear_srgb_to_cam(clean_scene, "D65")
    cfa_clean = mosaic_rggb(cam_clean)
    np.save(out_dir / "noise_clean_ref.npy", clean_scene.astype(np.float32))

    for iso, (a_shot, b_read) in [
        (400, (0.00018, 0.000004)),
        (1600, (0.00072, 0.000020)),
        (6400, (0.00280, 0.000100)),
    ]:
        sigma = np.sqrt(np.maximum(a_shot * np.maximum(cfa_clean, 0.0) + b_read, 1e-10))
        noisy = cfa_clean + rng.normal(0.0, sigma)
        u16_n = np.clip(np.round(512.0 + noisy * (16383.0 - 512.0)), 0, 16383).astype(np.uint16)
        fname = f"noise_iso{iso}.dng"
        write_dng(
            out_dir / fname,
            u16_n,
            as_shot_neutral=tuple(asn_n.tolist()),
            iso=iso,
            noise_profile=[a_shot, b_read, a_shot, b_read, a_shot, b_read],
        )
        manifest["fixtures"][fname] = {
            "category": "denoising",
            "iso": iso,
            "noise_a": a_shot,
            "noise_b": b_read,
        }

    # ------------------------------------------------------------------
    # 4. Clipped Highlights Fixture (+2.2 EV push -> partial & full saturation)
    # ------------------------------------------------------------------
    hw, hh = 512, 384
    hyy, hxx = np.mgrid[0:hh, 0:hw].astype(np.float64)
    # Smooth sky + bright glowing sun orb + warm clouds + dark foreground
    r_sun = np.hypot(hxx - 256.0, hyy - 120.0)
    sky = np.zeros((hh, hw, 3), dtype=np.float64)
    sky[:, :, 0] = 0.24 + 0.14 * (hyy / hh)
    sky[:, :, 1] = 0.42 + 0.10 * (hyy / hh)
    sky[:, :, 2] = 0.78 - 0.15 * (hyy / hh)
    # Glowing sun & aureole peaking at 3.2 linear (partial G-only clip in aureole, full RGB clip at core!)
    sun = 2.8 * np.exp(-(r_sun / 55.0) ** 2)
    sky[:, :, 0] += sun * 1.10
    sky[:, :, 1] += sun * 0.96
    sky[:, :, 2] += sun * 0.72
    # Foreground hills
    fg = hyy > (265.0 + 18.0 * np.sin(hxx * 0.02))
    sky[fg] = np.array([0.07, 0.11, 0.05])

    cam_hl, asn_hl = linear_srgb_to_cam(sky, "D65")
    cfa_hl = mosaic_rggb(cam_hl)
    # Clip at sensor white level 1.0 (so G clips first, then R/B -> classic magenta trap without recovery!)
    u16_hl = np.clip(np.round(512.0 + np.clip(cfa_hl, 0.0, 1.0) * (16383.0 - 512.0)), 0, 16383).astype(np.uint16)
    write_dng(out_dir / "clipped_highlights.dng", u16_hl, as_shot_neutral=tuple(asn_hl.tolist()), iso=100)
    np.save(out_dir / "clipped_highlights_unclipped_ref.npy", sky.astype(np.float32))
    manifest["fixtures"]["clipped_highlights.dng"] = {
        "category": "highlight_reconstruction",
        "sun_center": [256, 120],
    }

    # ------------------------------------------------------------------
    # 5. Gray & Color Ramps (-8 EV to +4 EV) — Tone Mapping Monotonicity & Hue Stability
    # ------------------------------------------------------------------
    rw, rh = 512, 256
    ramp_img = np.zeros((rh, rw, 3), dtype=np.float64)
    ev = np.linspace(-7.0, 3.0, rw)
    lin_ramp = 0.18 * (2.0 ** ev)
    # Top half: neutral logarithmic gray ramp
    ramp_img[0:128, :, :] = lin_ramp[None, :, None]
    # Bottom half: 4 constant-hue exposure ramps (Red, Green, Blue, Skin)
    hues = [
        np.array([0.85, 0.15, 0.12]),
        np.array([0.18, 0.72, 0.20]),
        np.array([0.14, 0.30, 0.88]),
        np.array([0.78, 0.48, 0.34]),
    ]
    for i, col in enumerate(hues):
        y0 = 128 + i * 32
        ramp_img[y0:y0 + 32, :, :] = lin_ramp[None, :, None] * col[None, None, :]
    # Write as 32-bit Floating-Point Linear DNG so full [-7, +3] EV range is preserved unclipped!
    cam_r, asn_r = linear_srgb_to_cam(ramp_img, "D65")
    write_dng(
        out_dir / "float32_ramps.dng",
        cam_r.astype(np.float32),
        is_linear_dng=True,
        is_float32=True,
        black_level=0.0,
        white_level=1.0,
        as_shot_neutral=tuple(asn_r.tolist()),
        model_name="Luma Synthetic Float32 HDR",
    )
    manifest["fixtures"]["float32_ramps.dng"] = {"category": "tonemap_and_float_dng"}

    # ------------------------------------------------------------------
    # 6. 16-bit Linear DNG (Samsung Expert RAW style) & GainMap + Orientation=6 DNG
    # ------------------------------------------------------------------
    lin_u16 = np.clip(np.round(cam_ch * 65535.0), 0, 65535).astype(np.uint16)
    write_dng(
        out_dir / "linear_16bit.dng",
        lin_u16,
        is_linear_dng=True,
        bits_per_sample=16,
        black_level=0.0,
        white_level=65535.0,
        as_shot_neutral=tuple(asn_ch.tolist()),
        model_name="Luma Synthetic Linear DNG (Expert RAW style)",
    )
    manifest["fixtures"]["linear_16bit.dng"] = {"category": "linear_dng"}

    # Vignetted flat field + GainMap opcode + Orientation=6 (90° rotation)
    gw, gh = 320, 240
    gyy, gxx = np.mgrid[0:gh, 0:gw].astype(np.float64)
    vr2 = (((gxx / (gw - 1)) - 0.5) ** 2 + ((gyy / (gh - 1)) - 0.5) ** 2) * 2.0
    vignetted = np.full((gh, gw, 3), 0.35, dtype=np.float64) / (1.0 + 0.6 * vr2[:, :, None])
    cam_v, asn_v = linear_srgb_to_cam(vignetted, "D65")
    cfa_v = mosaic_rggb(cam_v)
    u16_v = np.clip(np.round(512.0 + cfa_v * (16383.0 - 512.0)), 0, 16383).astype(np.uint16)
    gm_op = build_gain_map_opcode(gw, gh, 9, 9, corner_boost=1.6)
    write_dng(
        out_dir / "gainmap_oriented.dng",
        u16_v,
        as_shot_neutral=tuple(asn_v.tolist()),
        gain_map_opcode=gm_op,
        orientation=6,
    )
    manifest["fixtures"]["gainmap_oriented.dng"] = {"category": "dng_opcode_and_orientation"}

    # ------------------------------------------------------------------
    # 7. Auto-Development Challenging Scene Suite (Night, Sunset, High-Key Snow, Backlit HDR)
    # ------------------------------------------------------------------
    sw, sh = 512, 384
    syy, sxx = np.mgrid[0:sh, 0:sw].astype(np.float64)

    # 7a. Night streetlamp (dark background ~0.015, bright warm lamp ~1.2, ISO 3200)
    night = np.full((sh, sw, 3), [0.012, 0.014, 0.022], dtype=np.float64)
    lamp_r = np.hypot(sxx - 340.0, syy - 110.0)
    lamp = 1.3 * np.exp(-(lamp_r / 22.0) ** 2) + 0.18 * np.exp(-(lamp_r / 95.0) ** 2)
    night[:, :, 0] += lamp * 1.15
    night[:, :, 1] += lamp * 0.85
    night[:, :, 2] += lamp * 0.45
    cam_nt, asn_nt = linear_srgb_to_cam(night, "D65")
    cfa_nt = mosaic_rggb(cam_nt) + rng.normal(0.0, 0.008, size=(sh, sw))
    write_dng(
        out_dir / "scene_night.dng",
        np.clip(np.round(512.0 + cfa_nt * (16383.0 - 512.0)), 0, 16383).astype(np.uint16),
        as_shot_neutral=tuple(asn_nt.tolist()),
        iso=3200,
    )

    # 7b. Warm Sunset landscape (warm golden sky, dark silhouetted horizon)
    sunset = np.zeros((sh, sw, 3), dtype=np.float64)
    t_sky = np.clip(syy / 250.0, 0.0, 1.0)
    sunset[:, :, 0] = 0.18 + 0.72 * t_sky
    sunset[:, :, 1] = 0.08 + 0.36 * (t_sky ** 1.4)
    sunset[:, :, 2] = 0.12 + 0.10 * (1.0 - t_sky)
    sunset[syy > 250.0] = [0.025, 0.022, 0.020]
    cam_ss, asn_ss = linear_srgb_to_cam(sunset, "StdA")
    write_dng(
        out_dir / "scene_sunset.dng",
        np.clip(np.round(512.0 + mosaic_rggb(cam_ss) * (16383.0 - 512.0)), 0, 16383).astype(np.uint16),
        as_shot_neutral=tuple(asn_ss.tolist()),
        iso=100,
    )

    # 7c. High-key snow scene (bright snow 0.55..0.82 + subtle shadows)
    snow = np.full((sh, sw, 3), 0.66, dtype=np.float64)
    snow[:, :, 2] += 0.04
    snow += (0.10 * np.sin(sxx * 0.015) * np.cos(syy * 0.02))[:, :, None]
    snow[220:320, 180:260] = [0.14, 0.18, 0.22]  # cabin / trees
    cam_sn, asn_sn = linear_srgb_to_cam(snow, "D65")
    write_dng(
        out_dir / "scene_highkey_snow.dng",
        np.clip(np.round(512.0 + mosaic_rggb(cam_sn) * (16383.0 - 512.0)), 0, 16383).astype(np.uint16),
        as_shot_neutral=tuple(asn_sn.tolist()),
        iso=100,
    )

    # 7d. Backlit HDR window (dark interior 0.025, bright outdoor window 0.95)
    hdr = np.full((sh, sw, 3), [0.032, 0.028, 0.025], dtype=np.float64)
    hdr[60:240, 140:370] = [0.78, 0.86, 0.95]
    hdr[280:360, 80:430] = [0.06, 0.045, 0.035]
    cam_h, asn_h = linear_srgb_to_cam(hdr, "D65")
    write_dng(
        out_dir / "scene_backlit_hdr.dng",
        np.clip(np.round(512.0 + mosaic_rggb(cam_h) * (16383.0 - 512.0)), 0, 16383).astype(np.uint16),
        as_shot_neutral=tuple(asn_h.tolist()),
        iso=200,
    )

    for fn in ("scene_night.dng", "scene_sunset.dng", "scene_highkey_snow.dng", "scene_backlit_hdr.dng"):
        manifest["fixtures"][fn] = {"category": "auto_development"}

    # ------------------------------------------------------------------
    # 8. Malformed / Corrupted Files (Robustness & Memory-Safety Tests)
    # ------------------------------------------------------------------
    (out_dir / "malformed_empty.dng").write_bytes(b"")
    (out_dir / "malformed_garbage.dng").write_bytes(b"NOT_A_RAW_FILE_1234567890" * 4)
    # Truncated valid DNG header
    valid_bytes = (out_dir / "gainmap_oriented.dng").read_bytes()
    (out_dir / "malformed_truncated.dng").write_bytes(valid_bytes[:512])
    manifest["malformed"] = [
        "malformed_empty.dng",
        "malformed_garbage.dng",
        "malformed_truncated.dng",
    ]

    (out_dir / "manifest.json").write_text(json.dumps(manifest, indent=2))
    return manifest


if __name__ == "__main__":
    out = Path(__file__).resolve().parent.parent / "research" / "datasets" / "synthetic"
    m = generate_all_fixtures(out)
    print(f"Generated {len(m['fixtures'])} synthetic DNG fixtures + {len(m['malformed'])} malformed fixtures in {out}")
