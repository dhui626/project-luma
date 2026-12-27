#!/usr/bin/env python3
"""
Independent Output Format, Color-Management, Metadata & CLI Safety Validator (Sections 11, 14, 15, 22).

Validates Luma outputs using independent external tools & libraries:
- ExifTool (ICC profiles, EXIF tags, GPS stripping, metadata stripping, bit depths)
- avifdec (libavif reference decoder for AVIF outputs)
- Pillow (JPEG, PNG, WebP)
- tifffile (TIFF 8-bit, 16-bit, 32-bit float)
- CLI batch safety, collision handling, stdin/stdout, recipes, presets, compare/sweep, subcommands
"""
from __future__ import annotations

import hashlib
import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path
from typing import Any

import numpy as np
import tifffile
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
LUMA = Path(os.environ.get("LUMA_BIN", str(ROOT / "target" / "release" / "luma")))


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(cmd: list[str], *, stdin_bytes: bytes | None = None) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, input=stdin_bytes, capture_output=True)


def exiftool_json(path: Path) -> dict[str, Any]:
    proc = subprocess.run(["exiftool", "-j", str(path)], capture_output=True, text=True, check=True)
    return json.loads(proc.stdout)[0]


def main() -> None:
    # Pick a real DNG with rich EXIF + synthetic fixtures
    real_dng = ROOT / "research" / "datasets" / "files" / "dev_google_pixel_dng_2_Google_Pixel_6_Pro.dng"
    synth_dng = ROOT / "research" / "datasets" / "synthetic" / "colorchecker_d65.dng"
    bad_dng = ROOT / "research" / "datasets" / "synthetic" / "malformed_garbage.dng"
    src_dng = real_dng if real_dng.exists() else synth_dng
    src_hash_before = sha256(src_dng)

    report: dict[str, Any] = {"source_raw": src_dng.name, "checks": {}}

    with tempfile.TemporaryDirectory(prefix="luma_val_") as td:
        tmp = Path(td)

        # 1. JPEG (sRGB + Display P3 + EXIF + ICC + strip-metadata + strip-location + no-icc)
        jpg_srgb = tmp / "out_srgb.jpg"
        p = run([str(LUMA), str(src_dng), "-o", str(jpg_srgb), "--resize", "1024", "--quality", "95"])
        assert p.returncode == 0, p.stderr.decode()
        im_j = Image.open(jpg_srgb)
        ex_j = exiftool_json(jpg_srgb)
        assert im_j.format == "JPEG" and max(im_j.size) == 1024
        assert "ProfileDescription" in ex_j or "ICCProfileName" in ex_j, f"Missing JPEG ICC: {ex_j.keys()}"
        assert "Model" in ex_j or "Make" in ex_j or "Software" in ex_j, f"Missing JPEG EXIF: {ex_j.keys()}"
        report["checks"]["jpeg_srgb"] = {
            "ok": True,
            "size": list(im_j.size),
            "icc": ex_j.get("ProfileDescription"),
            "camera": ex_j.get("Model"),
            "software": ex_j.get("Software"),
            "subsampling": ex_j.get("YCbCrSubSampling"),
        }

        jpg_p3 = tmp / "out_p3.jpg"
        p = run([str(LUMA), str(src_dng), "-o", str(jpg_p3), "--resize", "512", "--colorspace", "display-p3"])
        assert p.returncode == 0, p.stderr.decode()
        ex_p3 = exiftool_json(jpg_p3)
        assert "P3" in str(ex_p3.get("ProfileDescription", "")), f"Expected P3 ICC, got {ex_p3.get('ProfileDescription')}"
        report["checks"]["jpeg_display_p3"] = {"ok": True, "icc": ex_p3.get("ProfileDescription")}

        jpg_strip = tmp / "out_strip.jpg"
        p = run([str(LUMA), str(src_dng), "-o", str(jpg_strip), "--resize", "512", "--strip-metadata", "--no-icc"])
        assert p.returncode == 0, p.stderr.decode()
        ex_st = exiftool_json(jpg_strip)
        assert "Model" not in ex_st and "ProfileDescription" not in ex_st and "GPSLatitude" not in ex_st
        report["checks"]["jpeg_strip_metadata_no_icc"] = {"ok": True}

        jpg_loc = tmp / "out_striploc.jpg"
        p = run([str(LUMA), str(src_dng), "-o", str(jpg_loc), "--resize", "512", "--strip-location"])
        assert p.returncode == 0, p.stderr.decode()
        ex_loc = exiftool_json(jpg_loc)
        assert "GPSLatitude" not in ex_loc and "GPSLongitude" not in ex_loc
        assert "Software" in ex_loc
        report["checks"]["jpeg_strip_location"] = {"ok": True, "kept_software": ex_loc.get("Software")}

        # 2. PNG 8-bit and 16-bit (+ iCCP ICC)
        png8 = tmp / "out_8.png"
        png16 = tmp / "out_16.png"
        assert run([str(LUMA), str(synth_dng), "-o", str(png8), "--depth", "8"]).returncode == 0
        assert run([str(LUMA), str(synth_dng), "-o", str(png16), "--depth", "16", "--colorspace", "adobe-rgb"]).returncode == 0
        ex_p8 = exiftool_json(png8)
        ex_p16 = exiftool_json(png16)
        assert ex_p8.get("BitDepth") == 8 and "ProfileDescription" in ex_p8
        assert ex_p16.get("BitDepth") == 16 and "Adobe" in str(ex_p16.get("ProfileDescription", ""))
        assert Image.open(png8).format == "PNG"
        report["checks"]["png_8_and_16"] = {
            "ok": True,
            "png8_depth": ex_p8.get("BitDepth"),
            "png8_icc": ex_p8.get("ProfileDescription"),
            "png16_depth": ex_p16.get("BitDepth"),
            "png16_icc": ex_p16.get("ProfileDescription"),
        }

        # 3. TIFF 8-bit, 16-bit, and 32f float (Linear Rec.2020 + ICC)
        tif8 = tmp / "out_8.tiff"
        tif16 = tmp / "out_16.tiff"
        tif32 = tmp / "out_32f.tiff"
        assert run([str(LUMA), str(synth_dng), "-o", str(tif8), "--depth", "8"]).returncode == 0
        assert run([str(LUMA), str(synth_dng), "-o", str(tif16), "--depth", "16"]).returncode == 0
        assert run([str(LUMA), str(synth_dng), "-o", str(tif32), "--depth", "32f", "--colorspace", "linear-rec2020"]).returncode == 0
        a8 = tifffile.imread(tif8)
        a16 = tifffile.imread(tif16)
        a32 = tifffile.imread(tif32)
        ex_t16 = exiftool_json(tif16)
        ex_t32 = exiftool_json(tif32)
        assert a8.dtype == np.uint8 and a16.dtype == np.uint16 and a32.dtype == np.float32
        assert np.all(np.isfinite(a32))
        assert "ProfileDescription" in ex_t16
        report["checks"]["tiff_8_16_32f"] = {
            "ok": True,
            "dtypes": [str(a8.dtype), str(a16.dtype), str(a32.dtype)],
            "tif16_icc": ex_t16.get("ProfileDescription"),
            "tif32_icc": ex_t32.get("ProfileDescription"),
            "tif32_range": [round(float(a32.min()), 4), round(float(a32.max()), 4)],
        }

        # 4. AVIF validated with independent `avifdec`
        avif_p = tmp / "out.avif"
        avif_dec_png = tmp / "avif_decoded.png"
        p = run([str(LUMA), str(synth_dng), "-o", str(avif_p), "--quality", "85"])
        assert p.returncode == 0, p.stderr.decode()
        p_dec = run(["avifdec", str(avif_p), str(avif_dec_png)])
        assert p_dec.returncode == 0, p_dec.stderr.decode()
        im_av = Image.open(avif_dec_png)
        im_ref = Image.open(png8)
        assert im_av.size == im_ref.size
        psnr_av = float(-10.0 * np.log10(np.mean((np.asarray(im_av, dtype=np.float64) / 255.0 - np.asarray(im_ref, dtype=np.float64) / 255.0) ** 2) + 1e-12))
        assert psnr_av > 32.0, f"AVIF PSNR unexpectedly low: {psnr_av}"
        report["checks"]["avif_avifdec"] = {"ok": True, "size": list(im_av.size), "psnr_vs_png8_db": round(psnr_av, 2)}

        # 5. WebP validated with Pillow
        webp_p = tmp / "out.webp"
        p = run([str(LUMA), str(synth_dng), "-o", str(webp_p)])
        assert p.returncode == 0, p.stderr.decode()
        im_wp = Image.open(webp_p)
        assert im_wp.format == "WEBP" and im_wp.size == im_ref.size
        report["checks"]["webp_pillow"] = {"ok": True, "size": list(im_wp.size)}

        # 6. CLI Safety: Collision handling, Batch -r --jobs 2 + Corrupted isolation, Stdin/Stdout, Recipes, Compare, Sweep, Subcommands
        col_dir = tmp / "collision"
        col_dir.mkdir()
        raw_copy = col_dir / "shot.dng"
        shutil.copy2(synth_dng, raw_copy)
        assert run([str(LUMA), str(raw_copy)]).returncode == 0
        assert (col_dir / "shot.jpg").exists()
        h1 = sha256(col_dir / "shot.jpg")
        # Second run WITHOUT --overwrite must create shot_1.jpg and leave shot.jpg untouched!
        assert run([str(LUMA), str(raw_copy), "--mode", "vivid"]).returncode == 0
        assert (col_dir / "shot_1.jpg").exists() and sha256(col_dir / "shot.jpg") == h1
        # --skip-existing must not create shot_2.jpg
        assert run([str(LUMA), str(raw_copy), "--skip-existing"]).returncode == 0
        assert not (col_dir / "shot_2.jpg").exists()
        # --overwrite must update shot.jpg
        assert run([str(LUMA), str(raw_copy), "--mode", "vivid", "--overwrite"]).returncode == 0
        assert sha256(col_dir / "shot.jpg") != h1
        report["checks"]["collision_safety"] = {"ok": True}

        # Batch recursive + corrupted file isolation + template + dry-run
        batch_in = tmp / "batch_in"
        (batch_in / "sub").mkdir(parents=True)
        shutil.copy2(synth_dng, batch_in / "a.dng")
        shutil.copy2(synth_dng, batch_in / "sub" / "b.dng")
        shutil.copy2(bad_dng, batch_in / "corrupt.dng")
        batch_out = tmp / "batch_out"
        p_dry = run([str(LUMA), str(batch_in), "-r", "-o", str(batch_out), "--dry-run", "--json"])
        assert p_dry.returncode == 0 and not batch_out.exists()
        p_bat = run([str(LUMA), str(batch_in), "-r", "-o", str(batch_out), "--jobs", "2", "--template", "{stem}_{mode}.{ext}"])
        assert p_bat.returncode != 0  # corrupt.dng reported error
        assert (batch_out / "a_natural.jpg").exists() and (batch_out / "sub" / "b_natural.jpg").exists()
        report["checks"]["batch_recursive_and_fault_isolation"] = {"ok": True}

        # Stdin -> Stdout JPEG binary stream
        p_pipe = run([str(LUMA), "-", "-o", "-", "--format", "jpeg"], stdin_bytes=synth_dng.read_bytes())
        assert p_pipe.returncode == 0 and p_pipe.stdout[:2] == b"\xff\xd8"
        report["checks"]["stdin_stdout_pipe"] = {"ok": True, "bytes": len(p_pipe.stdout)}

        # Recipe exact determinism
        rec_p = tmp / "look.toml"
        r1 = tmp / "r1.png"
        r2 = tmp / "r2.png"
        assert run([str(LUMA), str(synth_dng), "-o", str(r1), "--mode", "vivid", "--strength", "72", "--exposure", "0.25", "--save-recipe", str(rec_p)]).returncode == 0
        assert run([str(LUMA), str(synth_dng), "-o", str(r2), "--recipe", str(rec_p)]).returncode == 0
        assert sha256(r1) == sha256(r2), "Recipe reproduction was not bit-identical!"
        report["checks"]["recipe_reproducibility"] = {"ok": True, "sha256": sha256(r1)[:16]}

        # Compare + diff + sweep + subcommands
        cmp_p = tmp / "cmp.jpg"
        swp_p = tmp / "swp.jpg"
        assert run([str(LUMA), str(synth_dng), "--compare", "natural,vivid", "--diff", "-o", str(cmp_p)]).returncode == 0
        assert run([str(LUMA), str(synth_dng), "--sweep", "exposure=-0.5:0.5:0.5", "-o", str(swp_p)]).returncode == 0
        assert cmp_p.exists() and swp_p.exists()

        for sub in (["info", str(src_dng), "--json"], ["algorithms", "--json"], ["presets", "--json"], ["doctor", "--json"], ["completions", "zsh"]):
            ps = run([str(LUMA)] + sub)
            assert ps.returncode == 0 and len(ps.stdout) > 20, f"Subcommand {sub} failed"

        # Preview list + extract on real DNG
        if real_dng.exists():
            p_pl = run([str(LUMA), "preview", str(real_dng), "--list", "--json"])
            assert p_pl.returncode == 0
            previews = json.loads(p_pl.stdout.decode())
            if previews:
                pv_out = tmp / "embedded.jpg"
                assert run([str(LUMA), "preview", str(real_dng), "-o", str(pv_out)]).returncode == 0
                assert Image.open(pv_out).format == "JPEG"
            report["checks"]["embedded_preview_extract"] = {"ok": True, "count": len(previews)}

        report["checks"]["compare_sweep_subcommands"] = {"ok": True}

    # Verify original RAW file was NEVER modified!
    assert sha256(src_dng) == src_hash_before, "CRITICAL: Source RAW file was modified!"
    report["checks"]["raw_immutability"] = {"ok": True}
    report["all_passed"] = True

    out_json = Path(
        os.environ.get(
            "LUMA_VAL_OUT",
            str(ROOT / "research" / "reports" / "format_and_cli_validation.json"),
        )
    )
    out_json.parent.mkdir(parents=True, exist_ok=True)
    out_json.write_text(json.dumps(report, indent=2))
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
