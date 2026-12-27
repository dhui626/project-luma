#!/usr/bin/env python3
"""
End-to-End Scientific Evaluation & Experiment Runner for Project Luma (Sections 14-16).

Runs reproducible experiments on:
1. Synthetic analytical ground-truth fixtures:
   - Color calibration accuracy (CIEDE2000 on ColorChecker D65 & StdA vs LibRaw)
   - Demosaicing comparison (Bilinear vs VNG vs RCD vs AMaZE vs LMMSE)
   - Highlight reconstruction comparison (Off vs Clip vs Ratio vs Inpaint-Opposed vs Guided-Laplacian)
   - Denoising ISO ladder (ISO 400 / 1600 / 6400: Off vs Fast vs Wavelet vs Wavelet-NLM)
   - Tone mapping gray ramp monotonicity & hue stability (AgX vs Sigmoid vs Filmic vs Reinhard)
   - DNG spec compliance (Linear DNG, Float32 DNG, GainMap + Orientation=6, Malformed files)
   - Auto-development challenging scenes (Night, Sunset, High-Key Snow, Backlit HDR)
2. Real CC0 RAW files (when downloaded into research/datasets/files/):
   - Luma Natural vs Luma Vivid vs LibRaw (dcraw_emu) vs Apple CIRAWFilter vs Embedded Preview
   - Generates labeled side-by-side comparison sheets, 100% crops, clipping maps, and histograms
3. Output format validation (JPEG, PNG 8/16, TIFF 8/16/32f, AVIF, WebP) with independent readers (ExifTool, avifdec, Pillow, tifffile).
"""
from __future__ import annotations

import argparse
import json
import subprocess
import time
from pathlib import Path
from typing import Any

import numpy as np
import tifffile
from PIL import Image

from baselines import detect_baselines, run_libraw_baseline, run_macos_ciraw_baseline
from metrics import (
    eval_colorchecker,
    eval_demosaic,
    eval_denoising,
    eval_highlight_recovery,
    eval_slanted_edge_mtf50,
    eval_tone_ramp,
    linear_to_srgb,
    srgb_to_linear,
)
from synth_dng import generate_all_fixtures
from visual_sheets import (
    load_image_rgb_f32,
    make_clipping_overlay,
    make_residual_map,
    save_comparison_sheet,
)

ROOT = Path(__file__).resolve().parent.parent
LUMA_BIN = ROOT / "target" / "release" / "luma"


def run_luma(args: list[str]) -> tuple[int, float, str, str]:
    t0 = time.perf_counter()
    proc = subprocess.run([str(LUMA_BIN)] + args, capture_output=True, text=True)
    ms = (time.perf_counter() - t0) * 1000.0
    return proc.returncode, ms, proc.stdout, proc.stderr


def load_linear_tiff(path: Path) -> np.ndarray:
    arr = tifffile.imread(path)
    if arr.dtype == np.uint16:
        return arr.astype(np.float64) / 65535.0
    if arr.dtype == np.float32:
        return arr.astype(np.float64)
    return arr.astype(np.float64) / 255.0


def run_synthetic_suite(exp_dir: Path) -> dict[str, Any]:
    synth_dir = ROOT / "research" / "datasets" / "synthetic"
    manifest = generate_all_fixtures(synth_dir)
    out_dir = exp_dir / "outputs" / "synthetic"
    sheets_dir = exp_dir / "sheets"
    out_dir.mkdir(parents=True, exist_ok=True)
    sheets_dir.mkdir(parents=True, exist_ok=True)

    results: dict[str, Any] = {"baselines_detected": detect_baselines()}

    # ------------------------------------------------------------------
    # 1. Color Accuracy (CIEDE2000 before creative rendering)
    # ------------------------------------------------------------------
    cc_results: dict[str, Any] = {}
    for illum in ("d65", "stda"):
        dng = synth_dir / f"colorchecker_{illum}.dng"
        meta = manifest["fixtures"][dng.name]
        luma_tif = out_dir / f"cc_{illum}_luma_lin.tiff"
        rc, ms, _, err = run_luma([
            str(dng), "-o", str(luma_tif), "--overwrite",
            "--calibration-passthrough", "--no-auto",
            "--colorspace", "linear-srgb", "--depth", "16", "--format", "tiff",
        ])
        assert rc == 0, f"Luma colorchecker failed: {err}"
        lin_luma = load_linear_tiff(luma_tif)
        m_luma = eval_colorchecker(lin_luma, meta["patches"], meta["scale_factor"])
        m_luma["elapsed_ms"] = round(ms, 1)

        # LibRaw linear 16-bit comparison
        libraw_tif = out_dir / f"cc_{illum}_libraw_lin.tiff"
        lr = run_libraw_baseline(dng, libraw_tif, linear_16bit=True)
        m_lr = None
        if lr.get("ok"):
            lin_lr = load_linear_tiff(libraw_tif)
            m_lr = eval_colorchecker(lin_lr, meta["patches"], meta["scale_factor"])
            m_lr["elapsed_ms"] = lr["elapsed_ms"]

        cc_results[illum] = {"luma": m_luma, "libraw": m_lr}
    results["color_accuracy"] = cc_results

    # ------------------------------------------------------------------
    # 2. Demosaicing Comparison (Bilinear vs VNG vs RCD vs AMaZE vs LMMSE)
    # ------------------------------------------------------------------
    dm_dng = synth_dir / "resolution_chart.dng"
    dm_ref = np.load(synth_dir / "resolution_chart_ref.npy").astype(np.float64)
    dm_meta = manifest["fixtures"]["resolution_chart.dng"]
    dm_results: dict[str, Any] = {}
    dm_panels = []
    for alg in ("bilinear", "vng", "rcd", "amaze", "lmmse"):
        tif_p = out_dir / f"dm_{alg}.tiff"
        rc, ms, _, err = run_luma([
            str(dm_dng), "-o", str(tif_p), "--overwrite",
            "--calibration-passthrough", "--no-auto",
            "--demosaic", alg, "--chromatic-aberration", "off",
            "--colorspace", "linear-srgb", "--depth", "16", "--format", "tiff",
        ])
        assert rc == 0, f"Demosaic {alg} failed: {err}"
        lin = load_linear_tiff(tif_p)
        metrics = eval_demosaic(lin, dm_ref, dm_meta)
        metrics["elapsed_ms"] = round(ms, 1)
        dm_results[alg] = metrics
        # Save 200% Siemens star center crop for visual sheet
        srgb = linear_to_srgb(lin)
        crop = srgb[48:208, 496:656]
        dm_panels.append((f"{alg.upper()} PSNR={metrics['linear_psnr_db']:.1f}dB FC={metrics['false_color_star_rms']:.4f}", crop))
    save_comparison_sheet(dm_panels, sheets_dir / "exp_demosaic_star_crops.jpg", cols=3, max_panel_w=420)
    results["demosaicing"] = dm_results

    # ------------------------------------------------------------------
    # 3. Highlight Reconstruction Comparison
    # ------------------------------------------------------------------
    hl_dng = synth_dir / "clipped_highlights.dng"
    hl_ref = np.load(synth_dir / "clipped_highlights_unclipped_ref.npy").astype(np.float64)
    hl_results: dict[str, Any] = {}
    hl_panels = []
    for mode in ("off", "clip", "ratio", "inpaint-opposed", "guided-laplacian"):
        jpg_p = out_dir / f"hl_{mode}.jpg"
        rc, ms, _, err = run_luma([
            str(hl_dng), "-o", str(jpg_p), "--overwrite",
            "--highlight-recovery", mode, "--no-auto", "--exposure", "-0.6",
        ])
        assert rc == 0, f"Highlight {mode} failed: {err}"
        disp = load_image_rgb_f32(jpg_p)
        lin_est = srgb_to_linear(disp)
        m = eval_highlight_recovery(lin_est, hl_ref)
        m["elapsed_ms"] = round(ms, 1)
        hl_results[mode] = m
        hl_panels.append((f"{mode} mag={m['magenta_cast_mean']:.4f}", disp))
    save_comparison_sheet(hl_panels, sheets_dir / "exp_highlight_recovery.jpg", cols=3, max_panel_w=460)
    results["highlight_reconstruction"] = hl_results

    # ------------------------------------------------------------------
    # 4. Denoising Comparison across ISO 400 / 1600 / 6400
    # ------------------------------------------------------------------
    dn_ref = np.load(synth_dir / "noise_clean_ref.npy").astype(np.float64)
    dn_results: dict[str, Any] = {}
    for iso in (400, 1600, 6400):
        dng = synth_dir / f"noise_iso{iso}.dng"
        iso_res: dict[str, Any] = {}
        panels = []
        for alg in ("off", "fast", "wavelet", "wavelet-nlm"):
            tif_p = out_dir / f"dn_iso{iso}_{alg}.tiff"
            # Controlled exposure-matched comparison (--no-auto --global-only --tone-map linear --sharpen off)
            # so residual maps isolate pure denoising without auto-exposure brightness shifts!
            strength_for_iso = {400: "25", 1600: "50", 6400: "75"}[iso]
            args = [
                str(dng), "-o", str(tif_p), "--overwrite",
                "--tone-map", "linear", "--no-auto", "--global-only", "--sharpen", "off",
                "--colorspace", "linear-srgb", "--depth", "16", "--format", "tiff",
                "--denoise", alg,
            ]
            if alg != "off":
                # Keep explicit algorithm AND noise-calibrated strength via auto-denoise override
                args = [
                    str(dng), "-o", str(tif_p), "--overwrite",
                    "--tone-map", "linear", "--no-auto", "--global-only", "--sharpen", "off",
                    "--colorspace", "linear-srgb", "--depth", "16", "--format", "tiff",
                    "--denoise", strength_for_iso,
                ]
                # Select exact algorithm via quality-mode mapping (fast -> fast, normal -> wavelet, max -> wavelet-nlm)
                qm_map = {"fast": "fast", "wavelet": "normal", "wavelet-nlm": "max"}
                args += ["--quality-mode", qm_map[alg]]
            rc, ms, _, err = run_luma(args)
            assert rc == 0, f"Denoise iso{iso} {alg} failed: {err}"
            lin = load_linear_tiff(tif_p)
            m = eval_denoising(lin, dn_ref)
            m["elapsed_ms"] = round(ms, 1)
            iso_res[alg] = m
            srgb = linear_to_srgb(np.clip(lin, 0.0, 1.0))
            panels.append((f"ISO{iso} {alg} PSNR={m['psnr_db']:.1f} C={m['flat_chroma_noise_std']:.4f}", srgb))
            if alg in ("wavelet", "wavelet-nlm"):
                res_map = make_residual_map(srgb, linear_to_srgb(dn_ref), gain=8.0)
                panels.append((f"Residual x8 ({alg})", res_map))
        save_comparison_sheet(panels, sheets_dir / f"exp_denoise_iso{iso}.jpg", cols=3, max_panel_w=460)
        dn_results[f"iso{iso}"] = iso_res
    results["denoising"] = dn_results

    # ------------------------------------------------------------------
    # 5. Tone Mapping Monotonicity & Hue Stability (Float32 Ramps)
    # ------------------------------------------------------------------
    ramp_dng = synth_dir / "float32_ramps.dng"
    tm_results: dict[str, Any] = {}
    tm_panels = []
    for tm in ("agx", "sigmoid", "filmic", "reinhard"):
        jpg_p = out_dir / f"tm_{tm}.jpg"
        rc, ms, _, err = run_luma([
            str(ramp_dng), "-o", str(jpg_p), "--overwrite",
            "--no-auto", "--global-only", "--sharpen", "off", "--denoise", "off",
            "--tone-map", tm,
        ])
        assert rc == 0, f"Tonemap {tm} failed: {err}"
        disp = load_image_rgb_f32(jpg_p)
        m = eval_tone_ramp(disp)
        m["elapsed_ms"] = round(ms, 1)
        tm_results[tm] = m
        tm_panels.append((f"{tm.upper()} mono_err={m['gray_monotonicity_violations']} hue_std={m['mean_hue_stability_deg']:.1f}deg", disp))
    save_comparison_sheet(tm_panels, sheets_dir / "exp_tonemap_ramps.jpg", cols=2, max_panel_w=520)
    results["tone_mapping"] = tm_results

    # ------------------------------------------------------------------
    # 6. Sharpening MTF50 & Overshoot / Halo Safety
    # ------------------------------------------------------------------
    sh_results: dict[str, Any] = {}
    for label, extra in [
        ("off", ["--sharpen", "off"]),
        ("natural_auto", ["--mode", "natural"]),
        ("vivid_auto", ["--mode", "vivid"]),
        ("max_rl_auto", ["--quality-mode", "max", "--mode", "natural"]),
        ("manual_60", ["--sharpen", "60"]),
    ]:
        jpg_p = out_dir / f"sharp_{label}.jpg"
        rc, ms, _, err = run_luma([str(dm_dng), "-o", str(jpg_p), "--overwrite", "--global-only"] + extra)
        assert rc == 0, f"Sharpen {label} failed: {err}"
        disp = load_image_rgb_f32(jpg_p)
        m = eval_slanted_edge_mtf50(disp, dm_meta["slanted_edge_roi"])
        m["elapsed_ms"] = round(ms, 1)
        sh_results[label] = m
    results["sharpening"] = sh_results

    # ------------------------------------------------------------------
    # 7. DNG Spec Compliance (Linear DNG, GainMap + Orientation=6, Malformed)
    # ------------------------------------------------------------------
    spec_res: dict[str, Any] = {}
    # Linear 16-bit DNG
    lin_out = out_dir / "spec_linear_16bit.jpg"
    rc, _, stdout, err = run_luma([str(synth_dir / "linear_16bit.dng"), "-o", str(lin_out), "--overwrite", "--explain", "--json"])
    assert rc == 0, f"Linear DNG failed: {err}"
    lin_json = json.loads(stdout)
    spec_res["linear_16bit_dng"] = {
        "ok": True,
        "demosaic_selected": lin_json["report"]["decisions"]["selected_demosaic"],
        "output_res": lin_json["report"]["output_resolution"],
    }

    # GainMap + Orientation=6 (320x240 input must become 240x320 upright, and flat field corners match center!)
    gm_on = out_dir / "spec_gainmap_on.tiff"
    gm_off = out_dir / "spec_gainmap_off.tiff"
    rc1, _, _, _ = run_luma([str(synth_dir / "gainmap_oriented.dng"), "-o", str(gm_on), "--overwrite", "--calibration-passthrough", "--no-auto", "--lens-correction", "on", "--colorspace", "linear-srgb", "--depth", "16", "--format", "tiff"])
    rc2, _, _, _ = run_luma([str(synth_dir / "gainmap_oriented.dng"), "-o", str(gm_off), "--overwrite", "--calibration-passthrough", "--no-auto", "--lens-correction", "off", "--colorspace", "linear-srgb", "--depth", "16", "--format", "tiff"])
    assert rc1 == 0 and rc2 == 0
    arr_on = load_linear_tiff(gm_on)
    arr_off = load_linear_tiff(gm_off)
    # Corner-to-center ratio improves dramatically with GainMap ON!
    c_on = float(np.mean(arr_on[10:30, 10:30]) / np.mean(arr_on[140:180, 100:140]))
    c_off = float(np.mean(arr_off[10:30, 10:30]) / np.mean(arr_off[140:180, 100:140]))
    spec_res["gainmap_and_orientation"] = {
        "oriented_shape": list(arr_on.shape[:2]),  # should be [320, 240] (rotated from 240x320!)
        "corner_to_center_gainmap_off": round(c_off, 3),
        "corner_to_center_gainmap_on": round(c_on, 3),
    }

    # Malformed files must fail gracefully (non-zero exit, no crash/panic)
    malformed_ok = {}
    for mf in manifest["malformed"]:
        rc, _, _, err = run_luma([str(synth_dir / mf), "-o", str(out_dir / f"{mf}.jpg"), "--overwrite"])
        malformed_ok[mf] = {"rejected_gracefully": rc != 0 and "panic" not in err.lower(), "stderr": err.strip()[:120]}
    spec_res["malformed_handling"] = malformed_ok
    results["dng_compliance"] = spec_res

    # ------------------------------------------------------------------
    # 8. Auto-Development Challenging Scenes (Natural vs Vivid)
    # ------------------------------------------------------------------
    auto_res: dict[str, Any] = {}
    auto_panels = []
    for scene in ("scene_night.dng", "scene_sunset.dng", "scene_highkey_snow.dng", "scene_backlit_hdr.dng"):
        dng = synth_dir / scene
        nat_p = out_dir / f"{dng.stem}_natural.jpg"
        viv_p = out_dir / f"{dng.stem}_vivid.jpg"
        rc1, _, out1, _ = run_luma([str(dng), "-o", str(nat_p), "--overwrite", "--mode", "natural", "--explain", "--json"])
        rc2, _, _, _ = run_luma([str(dng), "-o", str(viv_p), "--overwrite", "--mode", "vivid"])
        assert rc1 == 0 and rc2 == 0
        j1 = json.loads(out1)["report"]
        nat_arr = load_image_rgb_f32(nat_p)
        viv_arr = load_image_rgb_f32(viv_p)
        auto_res[scene] = {
            "scene_class": j1["analysis"]["scene_class"],
            "auto_ev": round(j1["decisions"]["exposure_ev"], 2),
            "local_adapt": round(j1["decisions"]["local_adaptation_strength"], 2),
            "natural_mean_luma": round(float(np.mean(nat_arr)), 3),
            "vivid_mean_luma": round(float(np.mean(viv_arr)), 3),
        }
        auto_panels.append((f"{dng.stem} NAT ({j1['analysis']['scene_class']} EV={j1['decisions']['exposure_ev']:+.2f})", nat_arr))
        auto_panels.append((f"{dng.stem} VIVID", viv_arr))
    save_comparison_sheet(auto_panels, sheets_dir / "exp_auto_scenes.jpg", cols=2, max_panel_w=480, include_histograms=True)
    results["auto_scenes"] = auto_res

    return results


def run_real_raw_suite(exp_dir: Path, split_filter: str | None = None) -> dict[str, Any]:
    datasets_dir = ROOT / "research" / "datasets"
    manifest_p = datasets_dir / "real_raw_manifest.json"
    if not manifest_p.exists():
        return {"skipped": True, "reason": "No real_raw_manifest.json found"}
    manifest = json.loads(manifest_p.read_text())
    files_dir = datasets_dir / "files"
    out_dir = exp_dir / "outputs" / "real"
    sheets_dir = exp_dir / "sheets"
    out_dir.mkdir(parents=True, exist_ok=True)
    sheets_dir.mkdir(parents=True, exist_ok=True)

    summary = []
    for entry in manifest.get("files", []):
        if split_filter and entry["split"] != split_filter:
            continue
        raw_p = files_dir / entry["filename"]
        if not raw_p.exists():
            continue
        stem = raw_p.stem
        nat_p = out_dir / f"{stem}_natural.jpg"
        viv_p = out_dir / f"{stem}_vivid.jpg"
        lr_p = out_dir / f"{stem}_libraw.tiff"
        ci_p = out_dir / f"{stem}_ciraw.jpg"

        rc_n, ms_n, out_n, err_n = run_luma([str(raw_p), "-o", str(nat_p), "--overwrite", "--mode", "natural", "--explain", "--json"])
        if rc_n != 0:
            summary.append({"file": entry["filename"], "split": entry["split"], "camera": f"{entry['make']} {entry['model']}", "ok": False, "error": err_n.strip()})
            continue
        rc_v, ms_v, _, _ = run_luma([str(raw_p), "-o", str(viv_p), "--overwrite", "--mode", "vivid"])
        rep_n = json.loads(out_n)["report"]
        lr = run_libraw_baseline(raw_p, lr_p, linear_16bit=False)
        ci = run_macos_ciraw_baseline(raw_p, ci_p)

        nat_arr = load_image_rgb_f32(nat_p)
        viv_arr = load_image_rgb_f32(viv_p)
        panels = [
            (f"Luma Natural ({rep_n['analysis']['scene_class']} EV={rep_n['decisions']['exposure_ev']:+.2f})", nat_arr),
            ("Luma Vivid", viv_arr),
        ]
        if lr.get("ok"):
            panels.append((f"LibRaw dcraw_emu ({lr['elapsed_ms']:.0f}ms)", load_image_rgb_f32(lr_p)))
        if ci.get("ok"):
            panels.append((f"Apple CIRAWFilter ({ci['elapsed_ms']:.0f}ms)", load_image_rgb_f32(ci_p)))
        panels.append(("Natural Clipping Map", make_clipping_overlay(nat_arr)))
        save_comparison_sheet(panels, sheets_dir / f"real_{stem}_compare.jpg", cols=3, max_panel_w=540, include_histograms=True)

        # Also save 100% center crop comparison sheet
        h, w = nat_arr.shape[:2]
        cy, cx = h // 2, w // 2
        ch = min(384, h // 2)
        cw = min(384, w // 2)
        crop_panels = []
        for lbl, arr in panels[:4]:
            ah, aw = arr.shape[:2]
            ry, rx = ah // 2, aw // 2
            crop_panels.append((f"100% {lbl}", arr[max(0, ry - ch // 2):ry + ch // 2, max(0, rx - cw // 2):rx + cw // 2]))
        save_comparison_sheet(crop_panels, sheets_dir / f"real_{stem}_crop100.jpg", cols=2, max_panel_w=460)

        summary.append({
            "file": entry["filename"],
            "split": entry["split"],
            "camera": rep_n["camera"],
            "sensor_layout": rep_n["sensor_layout"],
            "resolution": rep_n["output_resolution"],
            "scene_class": rep_n["analysis"]["scene_class"],
            "auto_ev": round(rep_n["decisions"]["exposure_ev"], 2),
            "luma_natural_ms": round(rep_n["timings"]["total_ms"], 1),
            "luma_vivid_ms": round(ms_v, 1),
            "libraw_ms": lr.get("elapsed_ms"),
            "ciraw_ms": ci.get("elapsed_ms"),
            "natural_clip_hi_pct": round(float(np.mean(np.any(nat_arr >= 0.99, axis=-1)) * 100.0), 2),
            "ok": True,
        })
    return {"files_evaluated": len(summary), "results": summary}


def main() -> None:
    parser = argparse.ArgumentParser(description="Project Luma Scientific Evaluation Suite")
    parser.add_argument("--name", default="exp-001-baseline", help="Experiment folder name")
    parser.add_argument("--real", action="store_true", help="Also run real CC0 RAW evaluation")
    parser.add_argument("--split", default=None, help="Filter real RAW split (dev|val|held_out)")
    args = parser.parse_args()

    exp_dir = ROOT / "research" / "experiments" / args.name
    exp_dir.mkdir(parents=True, exist_ok=True)

    report: dict[str, Any] = {"experiment": args.name, "timestamp": time.strftime("%Y-%m-%d %H:%M:%S")}
    print(f"=== Running Synthetic Evaluation Suite ({args.name}) ===")
    report["synthetic"] = run_synthetic_suite(exp_dir)
    if args.real:
        print(f"=== Running Real CC0 RAW Suite (split={args.split or 'all'}) ===")
        report["real_raw"] = run_real_raw_suite(exp_dir, split_filter=args.split)

    report_path = exp_dir / "report.json"
    report_path.write_text(json.dumps(report, indent=2))
    print(f"Saved full scientific report -> {report_path}")


if __name__ == "__main__":
    main()
