#!/usr/bin/env python3
"""
Visual Quality Evaluation Sheet Generator (Project Luma Section 16).

Produces:
- Side-by-side labeled comparison sheets
- 100% / 200% diagnostic crops
- Amplified residual maps
- False-color highlight/shadow clipping maps
- RGB histogram strips
"""
from __future__ import annotations

from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont


def load_image_rgb_f32(path: Path) -> np.ndarray:
    if path.suffix.lower() in (".tif", ".tiff"):
        import tifffile
        arr = tifffile.imread(path)
        if arr.dtype == np.uint16:
            return arr.astype(np.float32) / 65535.0
        if arr.dtype == np.uint8:
            return arr.astype(np.float32) / 255.0
        return np.clip(arr.astype(np.float32), 0.0, 1.0)
    im = Image.open(path).convert("RGB")
    return np.asarray(im, dtype=np.float32) / 255.0


def to_pil(arr: np.ndarray) -> Image.Image:
    u8 = np.clip(np.round(arr * 255.0), 0, 255).astype(np.uint8)
    return Image.fromarray(u8, mode="RGB")


def make_clipping_overlay(arr: np.ndarray) -> np.ndarray:
    """False-color clipping diagnostic: red = highlight clip (>=0.99), cyan-blue = shadow crush (<=0.01)."""
    out = arr.copy() * 0.65
    hi = np.any(arr >= 0.99, axis=-1)
    lo = np.all(arr <= 0.012, axis=-1)
    out[hi] = [1.0, 0.12, 0.12]
    out[lo] = [0.10, 0.55, 1.0]
    return out


def make_residual_map(cand: np.ndarray, ref: np.ndarray, gain: float = 8.0) -> np.ndarray:
    if cand.shape != ref.shape:
        c_im = to_pil(cand).resize((ref.shape[1], ref.shape[0]), Image.Resampling.BILINEAR)
        cand = np.asarray(c_im, dtype=np.float32) / 255.0
    return np.clip(np.abs(cand - ref) * gain, 0.0, 1.0)


def draw_histogram_tile(arr: np.ndarray, w: int = 360, h: int = 120) -> Image.Image:
    im = Image.new("RGB", (w, h), (18, 19, 22))
    draw = ImageDraw.Draw(im)
    colors = [(230, 80, 80), (80, 210, 110), (90, 145, 240)]
    u8 = np.clip(np.round(arr * 255.0), 0, 255).astype(np.uint8)
    max_v = 1.0
    hists = []
    for c in range(3):
        hc, _ = np.histogram(u8[..., c], bins=64, range=(0, 256))
        hists.append(hc.astype(np.float64))
        max_v = max(max_v, float(np.percentile(hc, 98)))
    for c, hc in enumerate(hists):
        pts = []
        for i, v in enumerate(hc):
            x = int(i / 63.0 * (w - 1))
            y = int(h - 6 - min(v / max_v, 1.0) * (h - 14))
            pts.append((x, y))
        draw.line(pts, fill=colors[c], width=2)
    return im


def save_comparison_sheet(
    panels: list[tuple[str, np.ndarray]],
    out_path: Path,
    *,
    cols: int | None = None,
    max_panel_w: int = 560,
    include_histograms: bool = False,
) -> None:
    """Create a dark-neutral labeled visual evaluation sheet."""
    if not panels:
        return
    n = len(panels)
    if cols is None:
        cols = min(n, 3 if n <= 6 else 4)
    rows = (n + cols - 1) // cols

    base_h, base_w = panels[0][1].shape[:2]
    scale = min(1.0, max_panel_w / max(base_w, 1))
    pw = max(120, int(round(base_w * scale)))
    ph = max(90, int(round(base_h * scale)))

    pad = 16
    label_h = 30
    hist_h = 84 if include_histograms else 0
    cell_w = pw + pad
    cell_h = ph + label_h + hist_h + pad
    canvas = Image.new("RGB", (cols * cell_w + pad, rows * cell_h + pad), (20, 21, 24))
    draw = ImageDraw.Draw(canvas)
    font = ImageFont.load_default()

    for idx, (label, arr) in enumerate(panels):
        r, c = divmod(idx, cols)
        x0 = pad + c * cell_w
        y0 = pad + r * cell_h
        im = to_pil(arr)
        if im.size != (pw, ph):
            im = im.resize((pw, ph), Image.Resampling.LANCZOS)
        canvas.paste(im, (x0, y0))
        draw.rectangle([x0, y0 + ph, x0 + pw, y0 + ph + label_h], fill=(28, 30, 35))
        draw.text((x0 + 8, y0 + ph + 8), label, fill=(235, 236, 240), font=font)
        if include_histograms:
            h_im = draw_histogram_tile(arr, pw, hist_h)
            canvas.paste(h_im, (x0, y0 + ph + label_h))

    out_path.parent.mkdir(parents=True, exist_ok=True)
    canvas.save(out_path, quality=94)
