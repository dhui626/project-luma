#!/usr/bin/env python3
"""
Reference RAW Processor Baseline Runners (Project Luma Section 14.1).

Supports:
1. LibRaw (`dcraw_emu`) — cross-platform open-source baseline.
2. Apple CoreImage (`CIRAWFilter`) via Swift — macOS native reference baseline.
3. Embedded camera JPEG preview via `luma preview`.
"""
from __future__ import annotations

import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any


def detect_baselines() -> dict[str, Any]:
    info: dict[str, Any] = {}
    dcraw = shutil.which("dcraw_emu")
    if dcraw:
        out = subprocess.run([dcraw], capture_output=True, text=True)
        ver_line = (out.stdout + out.stderr).splitlines()[:2]
        info["libraw_dcraw_emu"] = {"path": dcraw, "available": True, "header": " ".join(ver_line)}
    else:
        info["libraw_dcraw_emu"] = {"available": False}

    dt = shutil.which("darktable-cli")
    info["darktable_cli"] = {"path": dt, "available": bool(dt)}

    if sys.platform == "darwin":
        clang = shutil.which("clang")
        info["macos_cirawfilter"] = {"path": clang, "available": bool(clang)}
    else:
        info["macos_cirawfilter"] = {"available": False, "reason": f"macOS only (host: {sys.platform})"}
    info["exiftool"] = {"path": shutil.which("exiftool"), "available": bool(shutil.which("exiftool"))}
    info["avifdec"] = {"path": shutil.which("avifdec"), "available": bool(shutil.which("avifdec"))}
    return info


def run_darktable_baseline(raw_path: Path, out_jpg: Path) -> dict[str, Any]:
    """Run darktable-cli default rendering baseline when installed (common on Linux)."""
    dt = shutil.which("darktable-cli")
    if not dt:
        return {"ok": False, "error": "darktable-cli not found"}
    out_jpg.parent.mkdir(parents=True, exist_ok=True)
    if out_jpg.exists():
        out_jpg.unlink()
    t0 = time.perf_counter()
    proc = subprocess.run([dt, str(raw_path), str(out_jpg)], capture_output=True, text=True, timeout=60)
    elapsed_ms = (time.perf_counter() - t0) * 1000.0
    if proc.returncode != 0 or not out_jpg.exists():
        return {"ok": False, "elapsed_ms": elapsed_ms, "error": proc.stderr.strip()[:200]}
    return {"ok": True, "elapsed_ms": round(elapsed_ms, 1), "output": str(out_jpg)}


def run_libraw_baseline(raw_path: Path, out_tiff: Path, *, linear_16bit: bool = False) -> dict[str, Any]:
    """Run LibRaw's `dcraw_emu` default sRGB or linear 16-bit baseline and measure wall-clock ms."""
    dcraw = shutil.which("dcraw_emu")
    if not dcraw:
        return {"ok": False, "error": "dcraw_emu not found"}

    out_tiff.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as td:
        # dcraw_emu writes <input>.tiff alongside input unless copied or -Z used
        local_in = Path(td) / raw_path.name
        local_in.symlink_to(raw_path.resolve())
        cmd = [dcraw, "-T", "-w"]  # TIFF output, camera white balance
        if linear_16bit:
            cmd += ["-4", "-o", "1"]  # Linear 16-bit sRGB primaries, no auto-brightening
        else:
            cmd += ["-o", "1"]  # Standard sRGB default rendering
        cmd.append(str(local_in))

        t0 = time.perf_counter()
        proc = subprocess.run(cmd, capture_output=True, text=True)
        elapsed_ms = (time.perf_counter() - t0) * 1000.0
        produced = Path(str(local_in) + ".tiff")
        if proc.returncode != 0 or not produced.exists():
            return {"ok": False, "elapsed_ms": elapsed_ms, "error": proc.stderr.strip()}
        shutil.copy2(produced, out_tiff)
        return {"ok": True, "elapsed_ms": round(elapsed_ms, 1), "output": str(out_tiff)}


OBJC_CIRAW_SOURCE = r"""
#import <Foundation/Foundation.h>
#import <CoreImage/CoreImage.h>
#import <ImageIO/ImageIO.h>

int main(int argc, const char *argv[]) {
    @autoreleasepool {
        if (argc < 3) return 2;
        NSURL *inUrl = [NSURL fileURLWithPath:[NSString stringWithUTF8String:argv[1]]];
        NSURL *outUrl = [NSURL fileURLWithPath:[NSString stringWithUTF8String:argv[2]]];
        CIRAWFilter *filter = [CIRAWFilter filterWithImageURL:inUrl];
        if (!filter || !filter.outputImage) {
            fprintf(stderr, "CIRAWFilter failed to open input\n");
            return 1;
        }
        CIContext *ctx = [CIContext contextWithOptions:nil];
        CGColorSpaceRef srgb = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        NSError *err = nil;
        NSDictionary *opts = @{ (id)kCGImageDestinationLossyCompressionQuality: @(0.95) };
        BOOL ok = [ctx writeJPEGRepresentationOfImage:filter.outputImage toURL:outUrl colorSpace:srgb options:opts error:&err];
        CGColorSpaceRelease(srgb);
        if (!ok) {
            fprintf(stderr, "CIRAWFilter write failed: %s\n", err.localizedDescription.UTF8String);
            return 1;
        }
        return 0;
    }
}
"""

_CIRAW_BIN = Path("/tmp/luma_ciraw_baseline_bin")


def _ensure_ciraw_binary() -> Path | None:
    if _CIRAW_BIN.exists():
        return _CIRAW_BIN
    clang = shutil.which("clang")
    if not clang:
        return None
    src = Path("/tmp/luma_ciraw_baseline.m")
    src.write_text(OBJC_CIRAW_SOURCE)
    proc = subprocess.run(
        [
            clang,
            "-O2",
            "-fobjc-arc",
            str(src),
            "-framework",
            "Foundation",
            "-framework",
            "CoreImage",
            "-framework",
            "CoreGraphics",
            "-framework",
            "ImageIO",
            "-o",
            str(_CIRAW_BIN),
        ],
        capture_output=True,
        text=True,
    )
    return _CIRAW_BIN if proc.returncode == 0 and _CIRAW_BIN.exists() else None


def run_macos_ciraw_baseline(raw_path: Path, out_jpg: Path) -> dict[str, Any]:
    """Run Apple macOS native CIRAWFilter reference baseline (compiled native ObjC helper; macOS-only).
    Uses cached real CIRAWFilter renders from research/datasets/ciraw_cache/ when available."""
    import json

    cache_dir = Path(__file__).resolve().parent.parent / "research" / "datasets" / "ciraw_cache"
    cached_jpg = cache_dir / f"{raw_path.stem}_ciraw.jpg"
    timings_json = cache_dir / "timings.json"
    if cached_jpg.exists() and timings_json.exists():
        try:
            timings = json.loads(timings_json.read_text())
            if raw_path.name in timings and timings[raw_path.name].get("ok"):
                out_jpg.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(cached_jpg, out_jpg)
                return {
                    "ok": True,
                    "elapsed_ms": timings[raw_path.name]["elapsed_ms"],
                    "output": str(out_jpg),
                    "cached": True,
                }
        except Exception:
            pass

    if sys.platform != "darwin":
        return {"ok": False, "error": f"CIRAWFilter is macOS-only (host: {sys.platform})"}

    helper = _ensure_ciraw_binary()
    if not helper:
        return {"ok": False, "error": "clang/CoreImage unavailable"}
    out_jpg.parent.mkdir(parents=True, exist_ok=True)
    try:
        t0 = time.perf_counter()
        proc = subprocess.run([str(helper), str(raw_path), str(out_jpg)], capture_output=True, text=True, timeout=15)
        elapsed_ms = (time.perf_counter() - t0) * 1000.0
        if proc.returncode != 0 or not out_jpg.exists():
            return {"ok": False, "elapsed_ms": elapsed_ms, "error": proc.stderr.strip()}
        return {"ok": True, "elapsed_ms": round(elapsed_ms, 1), "output": str(out_jpg)}
    except Exception as exc:
        return {"ok": False, "error": str(exc)}
