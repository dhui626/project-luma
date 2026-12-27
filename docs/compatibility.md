# Project Luma — Camera & RAW Format Compatibility Matrix

Every status below comes from executed runs against real CC0-1.0 RAW files (SHA-256 manifest in `research/datasets/real_raw_manifest.json`) and analytical synthetic DNG fixtures (`research/datasets/synthetic/`). We strictly distinguish:

- **Regression Tested**: Automated synthetic & integration test suite verifies exact behavior on every run.
- **Calibrated**: Verified against known ground-truth ColorChecker/linear reference (`CIEDE2000 < 0.02`).
- **Rendered (Clean)**: Real camera file decoded, developed, and visually audited clean against LibRaw (`dcraw_emu`) and Apple `CIRAWFilter`.
- **Partially Supported**: Decodes and renders main tones cleanly, with a documented edge-case defect.
- **Unsupported / Known Limitation**: Decodes with geometry/channel flaw or rejected cleanly without panic.

## 1. DNG Specification Feature Matrix

| Feature | Decoder | Status | Evidence |
| :--- | :--- | :--- | :--- |
| Standard Bayer CFA DNG (10/12/14/16-bit uncompressed & LJPEG) | `native-dng` | **Regression Tested & Calibrated** | Synthetic ColorChecker (`ΔE00 = 0.015` D65, `0.014` StdA), Pixel 4 XL, Pixel 6 Pro, Ricoh GR/GXR, iPhone 6s Plus/XS, DJI Mavic 3 Pro, Samsung GX10 |
| Linear DNG (pre-demosaiced 3-channel RGB, bypasses demosaicing) | `native-dng` | **Regression Tested & Rendered** | Synthetic `linear_16bit.dng` (`selected_demosaic: none (linear)`) + real **Samsung Galaxy S23 DNG 1.6** |
| ITU-T T.81 Lossless JPEG (`SOF3`) with `DRI` / `RST0..7` restart intervals | `native-dng` (`ljpeg.rs`) | **Rendered (Clean)** | Real **Samsung Galaxy S23 DNG** (`4000×2252`, 12-bit 3-ch LJPEG `DRI=64000`) — 100% crop verified seam-free |
| Floating-Point DNG (16-bit half & 32-bit IEEE float, Deflate + Predictor 3) | `native-dng` | **Regression Tested** | Synthetic `float32_ramps.dng` (`0` monotonicity violations) |
| DNG `OpcodeList` (`GainMap` Opcode 9, `FixVignetteRadial` Opcode 3, `FixBadPixelsList` Opcode 5) | `native-dng` | **Regression Tested & Rendered** | Synthetic `gainmap_oriented.dng` (corner/center `0.697 -> 0.996`) + real Pixel 6 Pro (4× `30×40` GainMaps) & DJI Mavic 3 Pro |
| Dual-Illuminant `ColorMatrix1/2`, `ForwardMatrix1/2`, `CameraCalibration1/2`, `AnalogBalance` | `native-dng` + `luma-color` | **Calibrated** | Synthetic StdA `ΔE00 = 0.014` (vs LibRaw `2.625`) |
| DNG `NoiseProfile` (Poisson-Gaussian VST) | `native-dng` + `luma-pipeline` | **Regression Tested** | Synthetic ISO 400 / 1600 / 6400 (`+6.4 dB` PSNR at ISO 6400, zero shadow bias) |
| EXIF `Orientation` (all 8 transforms) | `luma-core` + `luma-pipeline` | **Regression Tested** | Unit tests + `gainmap_oriented.dng` (`Orientation=6`: `320×240 -> 240×320`) |
| Embedded Preview Extraction (no recompression) | `native-dng` | **Regression Tested** | Bit-identical byte match vs `exiftool -b -PreviewImage` |
| DNG 1.7 JPEG XL (e.g. Samsung S23 Expert RAW JXL) | `rawler` (`jxl-oxide`) | **Untested on Real Device Sample** | Decoder path compiled via `rawler`; no public CC0 S23 Expert RAW JXL sample was available in `raw.pixls.us` — explicitly NOT claimed as verified |
| Malformed / Truncated / Mislabeled Files | `native-dng` + `rawler` | **Regression Tested** | Clean non-zero error with zero panics on empty, garbage, truncated DNGs and mislabeled JFIF `.dng` |

## 2. Real Camera Compatibility Matrix (22 Genuine CC0 RAWs + 1 Mislabeled File)

| Brand & Model | Format | Split | Decoder | Layout | Resolution | Status | Notes |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **Samsung Galaxy S23** | DNG 1.6 | `dev` | `native-dng` (`ljpeg`) | Linear RGB | 4000×2252 | **Rendered (Clean)** | 12-bit 3-ch LJPEG + `DRI=64000`; visually outperforms LibRaw & matches/edges Apple `CIRAWFilter` |
| **Google Pixel 6 Pro** | DNG | `dev` | `native-dng` | Bayer GBRG | 4064×3056 | **Rendered (Clean)** | 4× `30×40` GainMaps eliminate heavy corner vignetting; `0.00%` clip, `582 ms` |
| **Google Pixel 4 XL** | DNG | `dev` | `native-dng` | Bayer RGGB | 3684×2758 | **Rendered (Clean)** | Outperforms LibRaw & Apple `CIRAWFilter` in tonal/color balance |
| **Ricoh GR** | DNG | `dev` | `native-dng` | Bayer RGGB | 4928×3264 | **Rendered (Clean)** | Clean dual-matrix calibration; outperforms Apple `CIRAWFilter` |
| **Ricoh GXR (S10)** | DNG | `dev` | `native-dng` | Bayer RGGB | 2736×3648 | **Rendered (Clean)** | Note: camera's own embedded JPEG preview contains test stripes (exact bytes preserved by `luma preview`) |
| **Sony ILCE-7S** | ARW | `dev` | `rawler` | Bayer RGGB | 2768×1848 | **Rendered (Clean)** | `248 ms`; `0.00%` hi clip, `0.86%` lo clip; Vivid beats LibRaw & Apple |
| **Sony DSLR-A100** | ARW | `dev` | `rawler` | Bayer RGGB | 3880×2600 | **Rendered (Clean)** | Clean decode & rendering |
| **Canon EOS 40D** | CR2 (sRAW) | `dev` | `rawler` | Linear RGB | 1936×1288 | **Rendered (Clean)** | `248 ms` (1.9× faster than Apple `CIRAWFilter`) |
| **Canon PowerShot S2 IS** | CR2 | `dev` | `rawler` | Bayer RGGB | 2592×1944 | **Rendered (Clean)** | `377 ms` (2.3× faster than Apple `CIRAWFilter`) |
| **Samsung GX10** | DNG | `val` | `native-dng` | Bayer RGGB | 3872×2592 | **Rendered (Clean)** | Beats both LibRaw & Apple on backlit balcony dynamic range |
| **Apple iPhone 6s Plus** | DNG | `val` | `native-dng` | Bayer RGGB | 4032×3024 | **Rendered (Clean)** | Zero pink sun-flare artifacts, `0.00%` clip |
| **Apple iPhone XS** | DNG | `val` | `native-dng` | Bayer RGGB | 4032×3024 | **Rendered (Clean)** | Matches Apple `CIRAWFilter` while running faster (`584 ms` vs `834 ms`) |
| **DJI FC4382 (Mavic 3 Pro Cine)** | DNG | `val` | `native-dng` | Bayer GRBG | 4024×3016 | **Rendered (Clean)** | GainMap clean; decisively outperforms both LibRaw & Apple (which blew sky white) |
| **Nikon COOLSCAN IV ED** | NEF | `val` | `rawler` | Linear RGB | 869×593 | **Rendered (Clean)** | Decodes cleanly where **both** LibRaw (solid white) and Apple `CIRAWFilter` (failed) fail |
| **Nikon D2H** | NEF | `val` | `rawler` | Bayer GBRG | 2464×1632 | **Rendered (Clean)** | ColorChecker Classic 24-patch visual match; `200 ms` (2× faster than Apple) |
| **Panasonic DMC-LX7** | RW2 | `val` | `rawler` | Bayer GRBG | 1368×1368 | **Rendered (Clean)** | `112 ms` (1.9× faster than Apple), `0.00%` clip; fixed `rawler` white-level scaling bug during `val` |
| **Canon EOS R6** | CR3 | `held_out` | `rawler` | Bayer RGGB | 3408×2272 | **Rendered (Clean)** | Unseen modern CR3 generalized cleanly on first shot (`391 ms`, `0.00%` clip) |
| **Pentax K10D** | PEF | `held_out` | `rawler` | Bayer RGGB | 3872×2592 | **Rendered (Clean)** | Unseen PEF ColorChecker Passport generalized cleanly, beating LibRaw & Apple |
| **Leica M8** | DNG | `held_out` | `native-dng` | Bayer RGGB | 3916×2634 | **Partially Supported** | Geometry, exposure & unclipped tones clean; blown sky shows pale pink cast because effective clip sits below nominal `WhiteLevel` |
| **Leica M9** | DNG | `held_out` | `native-dng` | Bayer RGGB | 5212×3468 | **Partially Supported** | Geometry, exposure & interior tones clean; blown lamp shows magenta blob (same sub-`WhiteLevel` saturation plateau as M8) |
| **Fujifilm FinePix S5000** | RAF | `held_out` | `rawler` | SuperCCD 45° | 2012×1510 | **Unsupported (Legacy Layout)** | Decodes pixels & color, but 2003 45°-rotated SuperCCD honeycomb grid is not deskewed/cropped (Apple `CIRAWFilter` also fails completely) |
| **Olympus E-10** | ORF | `held_out` | `rawler` | Bayer (R↔B swap) | 2240×1680 | **Unsupported (Legacy CFA)** | Vintage 2000 CCD exhibits R↔B Bayer phase swap from `rawler` metadata (Apple `CIRAWFilter` also fails completely) |
| *Samsung SM-G973U (raw.pixls.us)* | *JFIF mislabeled `.dng`* | `val` | *Rejected* | *JPEG* | *4016×1892* | **Correctly Rejected** | Source file begins with `FF D8 FF E0 JFIF` (not a RAW/DNG); rejected gracefully without panic |

## 3. Output Format & Platform Compatibility

- **Output Formats Independently Validated** (`research/reports/format_and_cli_validation.json`):
  - **JPEG** (8-bit, 4:4:4 at Q≥90 / 4:2:0 below, ICC v2.4 for sRGB / Display P3 / Adobe RGB / Rec.2020, EXIF writer with `--strip-metadata`, `--strip-location`, `--no-icc`) — verified by `Pillow` + `ExifTool`.
  - **PNG** (8-bit & 16-bit, zlib `iCCP` ICC profile) — verified by `Pillow` + `ExifTool`.
  - **TIFF** (8-bit, 16-bit, 32-bit float including Linear Rec.2020 / Linear sRGB, ICC tag `34675`) — verified by `tifffile` + `ExifTool`.
  - **AVIF** (pure-Rust `ravif`, YCbCr/RGB) — verified by independent `avifdec` (`46.0 dB` PSNR vs 8-bit PNG).
  - **WebP** (pure-Rust `image-webp`) — verified by `Pillow`.
- **Platform Support**:
  - **Linux (`aarch64` & `x86_64`)**: **Verified** in Ubuntu 24.04.5 LTS (`Linux 6.8.0`): 14/14 Cargo tests, 14/14 independent format/CLI checks on both `aarch64-unknown-linux-musl` and `x86_64-unknown-linux-musl` (100% static ELF, zero external `.so` dependencies), **100.000% bit-exact pixel parity** across `aarch64` vs `x86_64` on 4 real camera RAWs, live `luma serve` API + CSRF/traversal security checks, real `sudo dpkg -i` `.deb` install test, zero-sudo `install.sh`, and runnable `AppDir` bundles (`research/reports/linux-verification-report.md`). *(Note: `x86_64` ran under Rosetta 2 `binfmt_misc` inside Linux; bare-metal x86_64 CI runner workflow is provided in `.github/workflows/ci.yml`.)*
  - **macOS (Apple Silicon ARM64, macOS 15.3.1)**: **Verified** full native CLI, benchmark, visual QA (against LibRaw & Apple `CIRAWFilter`), and live Chromium Web UI verification.
  - **Windows**: Pure-Rust codebase designed for portability; not yet compiled or runtime-tested on Windows.
