# Project Luma — Final Engineering Report (v0.1.0)

**Date**: 2026-12-27  
**Primary Verified Platform**: macOS 15.3.1 (Apple M4, 10-core ARM64, 16 GB RAM)  
**Linux Portability**: Pure-Rust workspace with zero `unsafe` blocks and zero macOS-only dependencies (`packaging/linux/build-portable.sh`)  
**Release Binary**: `target/release/luma` (`10 MB`, SHA-256 `88907223244a7e10ef47eae7e93187b1e7c379f864fd1cc2517959cd4e4461cd`)

---

## 1. Architecture, Language & Tech Stack Rationale

Project Luma is built as a modular 7-crate pure-Rust Cargo workspace (`crates/luma-{core,decode,color,pipeline,io,server,cli}`) with zero `unsafe` code, zero neural network dependencies, zero external runtime libraries, and a zero-dependency offline dark-neutral Web UI embedded directly inside the single `10 MB` native binary via `rust-embed`.

- **Why Rust**: Native compiled performance (`232.6 ms` Fast / `426.6 ms` Normal on 12 MP CPU via Rayon data-parallelism + LLVM NEON auto-vectorization), memory safety, bit-exact determinism, single-binary distribution, and portable macOS + Linux source compatibility.
- **Native DNG + `rawler` Dual-Backend Strategy**: A dedicated pure-Rust DNG/TIFF-EP parser (`luma-decode/src/dng.rs` + native ITU-T T.81 Lossless JPEG `SOF3` with `DRI`/`RST0..7` restart intervals in `ljpeg.rs`) gives full control over DNG 1.6/1.7 features (Linear DNG, Float 16/32-bit, Deflate + Predictors 2 & 3, Lossy JPEG tiles, `OpcodeList` `GainMap`/vignette/bad pixels, `NoiseProfile`, dual matrices, exact non-recompressed embedded preview extraction), while `rawler` provides broad multi-brand camera RAW support (`ARW`, `CR2`, `CR3`, `NEF`, `RW2`, `RAF`, `ORF`, `PEF`).
- **Color Science**: Scene-referred `f32` **Linear Rec.2020 (D65)** working space, DNG dual-illuminant mired interpolation + single-step Bradford chromatic adaptation, perceptual **OKLab/OKLCH** creative rendering and constant-hue gamut compression, and built-in ICC v2.4 binary profile synthesis for all 6 target color spaces.

---

## 2. Algorithms Implemented, Evaluated & Selected

| Pipeline Stage | Implemented Algorithms | Default (`Fast` / `Normal` / `Max`) | Key Selection Evidence |
| :--- | :--- | :--- | :--- |
| **Sensor Prep** | LinearizationTable, BlackLevelRepeatDim, ActiveArea/DefaultCrop (CFA phase-preserving), Hot/Dead Pixel, DNG `GainMap` & `FixVignetteRadial` | Always on (`--lens-correction`) | Synthetic GainMap corner/center `0.697 -> 0.996`; removes >2.2 EV vignetting on Pixel 6 Pro & DJI Mavic 3 Pro |
| **Demosaicing** | `bilinear`, `vng`, `fast-ha`, `rcd`, `amaze`, `lmmse`, generic non-Bayer CFA; auto-bypassed for Linear DNG | `fast-ha` / `rcd` / `amaze` (or `lmmse` at ISO≥1600) | `bilinear 16.45` < `vng 18.46` < **`rcd 20.01 dB`** (`FC=0.036`, `153 ms`) < `amaze 20.24 dB`; `lmmse 20.01 dB` lowest false color (`0.027`) |
| **Highlight Recovery** | `off`, `clip`, `ratio`, `inpaint-opposed`, `guided-laplacian` | `inpaint-opposed` / `inpaint-opposed` / `guided-laplacian` | Magenta cast reduced 7× (`0.0561 -> 0.0081`), clipped chroma RMSE `0.0675 -> 0.0384` |
| **White Balance** | `camera`, `auto`, `gray-world`, `shades-of-gray`, `gray-edge`, `robust-neutral` + manual Kelvin/Tint/Warmth | `camera` | Dual-illuminant calibration `D65 ΔE00 = 0.016`, `StdA ΔE00 = 0.015` vs LibRaw `2.625` |
| **Denoising** | `off`, `fast` (half-res guided chroma), `wavelet` (GAT + Cauchy² guided chroma + Garrote luma), `wavelet-nlm` (2-lvl Garrote + Cauchy² Buades NLM) | `fast` / `wavelet` / `wavelet-nlm` (auto-skipped at clean ISO 40–100) | ISO 1600 `33.79 -> 37.85 dB` (`+4.06 dB`), ISO 6400 `28.52 -> 34.92 dB` (`+6.40 dB`, `98.1%` texture retention, `-0.00002` shadow bias) |
| **Tone Mapping & Local** | `agx`, `sigmoid`, `filmic`, `reinhard`, `linear` + Guided Filter log2-luma local adaptation + C¹ cubic Hermite shadow toe | `agx` + adaptive local (`--global-only` toggle) | `0` monotonicity violations, smooth `[0.0039, 0.9221]` ramp, `2.78°` hue stability |
| **Creative Rendering** | `natural`, `vivid` (OKLab/OKLCH sculpted contrast, hue-dependent chroma, skin protection, non-neon greens, `--strength 0..100`) | `natural` | Visual QA confirmed `Vivid` beats LibRaw & Apple on S23, Pixel 4 XL, Sony A7S, Ricoh GR, DJI, Samsung GX10 |
| **Detail & Sharpening** | Capture damped Richardson-Lucy (`Max`), Guided Filter clarity, noise-gated texture, halo-suppressed USM | Noise-aware auto USM (`+RL` in `Max`) | `halo_width_px = 0.0` in `natural_auto` & `vivid_auto`; `overshoot = 1.10%` in `natural_auto` |

*(Rejected approaches — asymptotic inverse GAT, hard linear black-point subtraction, even/odd-only RCD gradients, `max_sample > 1.15*wl` rescaling, 2-step CAT16+Bradford adaptation, NLM-before-1-level-wavelet — are documented in full in `docs/research.md`.)*

---

## 3. Quantitative Evaluation Results (Synthetic Ground Truth)

From `research/experiments/exp-005-val-compat/report.json` (executed against analytical ground-truth fixtures):

- **Color Calibration (before creative rendering)**:
  - **D65 ColorChecker 24**: Luma mean **`ΔE00 = 0.016`** (max `0.124`, skin `0.022`, neutral `0.033`) vs LibRaw `0.016`.
  - **Tungsten StdA ColorChecker 24**: Luma mean **`ΔE00 = 0.015`** (max `0.038`, skin `0.014`) vs LibRaw **`2.625`** (max `6.265`) — **170× lower error** thanks to true DNG dual-illuminant matrix interpolation.
- **Demosaicing (`resolution_chart.dng`)**:
  - `bilinear`: `16.45 dB`, SSIM `0.788`, star FC `0.1067`, zipper `0.0214`
  - `vng`: `18.46 dB`, SSIM `0.859`, star FC `0.0815`, zipper `0.0167`
  - **`rcd`**: **`20.01 dB`**, SSIM `0.882`, star FC `0.0360`, zipper `0.0066`, MTF50 `0.600 cy/px`
  - **`amaze`**: **`20.24 dB`**, SSIM `0.884`, star FC `0.0332`, zipper `0.0066`, MTF50 `0.600 cy/px`
  - **`lmmse`**: **`20.01 dB`**, SSIM `0.865`, star FC **`0.0273`**, zipper `0.0065`, MTF50 `0.591 cy/px`
- **Denoising ISO Ladder (`noise_iso{400,1600,6400}.dng`, exposure-matched)**:
  - **ISO 400**: `off 37.90` -> `fast 40.96` / `wavelet 38.91` / **`wavelet-nlm 39.52 dB`** (`SSIM 0.966`, `shadow_bias -0.00007`)
  - **ISO 1600**: `off 33.79` -> `fast 35.82` -> `wavelet 36.16` -> **`wavelet-nlm 37.85 dB`** (`SSIM 0.941`, `shadow_bias +0.00001`)
  - **ISO 6400**: `off 28.52` -> `fast 31.06` -> `wavelet 34.25` -> **`wavelet-nlm 34.92 dB`** (`SSIM 0.905`, `texture_std_retention 0.981`, `shadow_bias -0.00002`)
- **DNG Compliance**: Linear 16-bit DNG bypasses demosaic (`none (linear)`), GainMap corner/center ratio improves `0.697 -> 0.996`, `Orientation=6` rotates `320×240 -> 240×320`, and all 3 malformed DNGs are rejected cleanly without panic.

---

## 4. Visual Evaluation Findings & Comparison Sheets

Independent photographic visual QA was performed at every iteration (`EXP-001` through `EXP-006`) across labeled comparison sheets, 100%/200% crops, 8× residual maps, histograms, and false-color clipping maps comparing **Luma Natural**, **Luma Vivid**, **LibRaw (`dcraw_emu`)**, and **Apple `CIRAWFilter`**:

- **Development Split (`dev`, 9 cameras — `research/experiments/exp-004-quality-and-speed/sheets/`)**:
  - **Samsung Galaxy S23 DNG** (`real_dev_samsung_s23_dng_1_Samsung_Galaxy_S23_compare.jpg` & `_crop100.jpg`): Native LJPEG `SOF3` + `DRI=64000` decode verified 100% seam-free; visually beat LibRaw and edged out Apple `CIRAWFilter` on cloud highlight contour.
  - **Google Pixel 4 XL, Ricoh GR, Sony ILCE-7S**: Luma visually beat or matched both LibRaw and Apple `CIRAWFilter` (`EXP-005` follow-up dropped Sony A7S shadow clip to `0.86%` and Pixel 6 Pro cloud highlight clip from red to `0.000%` with `lo_clip=0.000%`).
- **Validation Split (`val`, 7 genuine cameras — `research/experiments/exp-005-val-compat/sheets/`)**:
  - **7/7 GREEN** after catching & fixing a real `rawler` white-level scaling bug on **Panasonic DMC-LX7 `.RW2`** (`real_val_panasonic_rw2_1_Panasonic_DMC-LX7_compare.jpg`).
  - **DJI Mavic 3 Pro Cine DNG** (`real_val_dji_dng_1_DJI_FC4382_compare.jpg`), **Samsung GX10 DNG**, and **Panasonic LX7 RW2** visually beat both LibRaw & Apple `CIRAWFilter`; **Nikon COOLSCAN IV ED NEF** decoded cleanly where **both** LibRaw (solid white) and Apple (failed) failed.
- **Single-Shot Unseen `held_out` Split (6 never-tuned cameras — `research/experiments/exp-006-held-out-final/sheets/`)**:
  - **6/6 decoded** (vs Apple `4/6`), **zero tuning performed on `held_out`**.
  - **Canon EOS R6 `.CR3`** and **Pentax K10D `.PEF`** passed cleanly, matching/beating LibRaw & Apple.
  - **Leica M8 & M9 `.DNG`** rendered cleanly in geometry, exposure, and unclipped tones, with pink/magenta clipped sky/lamp highlights (effective saturation plateau below nominal `WhiteLevel`).
  - **Fujifilm FinePix S5000 `.RAF` (2003)** and **Olympus E-10 `.ORF` (2000)** exposed legacy SuperCCD 45° honeycomb rotation and vintage Olympus CFA phase limitations (Apple `CIRAWFilter` failed both outright).

---

## 5. Performance, Memory, CLI, Format & Web UI Verification

- **Apple M4 12 MP Benchmarks (5-run median / p95)**:
  - `Fast`: **`232.6 ms`** (`p95 277.1 ms`, target `≤ 250 ms`) — **PASS**
  - `Normal`: **`426.6 ms`** (`p95 457.5 ms`, target `≤ 1000 ms`) — **PASS**
  - `Max`: **`653.3 ms`** (`p95 712.7 ms`, target `≤ 10000 ms`) — **PASS**
- **Peak Memory**: `638.1 MB` footprint (`931 MB` max RSS) on 12.4 MP Pixel 6 Pro DNG.
- **CLI, Recipes & Independent Output Format Validation** (`research/reports/format_and_cli_validation.json`): **14/14 checks PASS (`all_passed: true`)** — verified JPEG sRGB & Display P3 ICC + EXIF + `--strip-metadata` + `--strip-location` + `--no-icc` (`ExifTool`), PNG 8/16-bit `iCCP` (`ExifTool` + `Pillow`), TIFF 8/16/32f (`tifffile` + `ExifTool`), AVIF (`avifdec`, `46.0 dB` PSNR), WebP (`Pillow`), bit-identical recipe reproducibility, collision safety (`_1.jpg` default, never overwrites RAW), batch `-r --jobs 2` fault isolation, stdin/stdout pipe, `--compare`/`--sweep`, and all subcommands.
- **Live Browser Web UI Verification (`http://127.0.0.1:7860`)**: Verified at `1440×900` and `1050×900` — dark-neutral aesthetic, photo dominates `1122×750` stage viewport, live RGB histogram, Split/Before/Embedded compare, 100%/Fit zoom, clipping overlays, Advanced Algorithms collapsible disclosure, Undo/Redo, Copy CLI, Export modal, **zero JS errors**, **zero external network requests (100% offline)**, and cached `/api/preview` latencies of **`33–67 ms` server (`46–81 ms` RTT)** (beating the `< 100 ms` target).
- **Automated Test Suite**: `cargo test --workspace --offline` — **13/13 tests PASS**, zero compiler warnings.

---

## 6. Honest Remaining Limitations & Concrete v0.2 Roadmap

1. **Empirical Sub-`WhiteLevel` Highlight Clip Detection (Leica M8/M9 Fix)**: Detect per-channel saturation plateaus below nominal DNG `WhiteLevel` (e.g. post-`LinearizationTable` flat ceiling) before WB so `inpaint-opposed` / `guided-laplacian` eliminate magenta highlights on Leica M8/M9 and similar DNG cameras.
2. **Legacy & Non-Standard Sensor Geometry**: Implement 45° deskew + inscribed crop for legacy Fujifilm SuperCCD honeycomb sensors (`RAF`), explicit X-Trans 6×6 Markesteijn demosaicing for modern Fujifilm X-Trans sensors, and vintage Olympus E-series CFA phase overrides.
3. **DNG 1.7 JPEG XL Real-Device Verification**: Acquire a verified CC0 Samsung Galaxy S23 Expert RAW JXL DNG 1.7 sample and add it to the automated decode/visual regression suite.
4. **Optional Native Linux CI & GPU Compute Backend**: Add GitHub Actions Linux `x86_64`/`aarch64` test runners and evaluate an optional `wgpu`/Metal backend for 50–100 MP medium-format batch throughput while keeping pure-Rust CPU as the reference path.
5. **ColorChecker Lens/Camera Profile Calibration Tooling**: Add a `luma calibrate` workflow for generating custom dual-illuminant DCP/matrix profiles from user ColorChecker RAW captures.
