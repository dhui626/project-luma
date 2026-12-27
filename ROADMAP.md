# Project Luma — Engineering Roadmap

## Phase 0 — Research & Environment *(Completed)*
- [x] Inspect macOS Apple M4 development environment
- [x] Select Rust workspace architecture (macOS primary, pure-Rust portable Linux build compatibility)
- [x] Initialize repository structure and persistent engineering records
- [x] Install Rust toolchain, `libraw`, `little-cms2`, `libavif`, `exiftool`, `pkg-config`
- [x] Set up isolated Python evaluation environment (`eval/.venv`)
- [x] Acquire 23 SHA-256-verified CC0 public RAW/DNG samples (`dev` / `val` / `held_out` camera-isolated splits)

## Phase 1 — Functional Vertical Slice Baseline *(Completed)*
- [x] 7-crate Cargo workspace (`luma-core`, `luma-decode`, `luma-color`, `luma-pipeline`, `luma-io`, `luma-server`, `luma-cli`)
- [x] Native pure-Rust DNG/TIFF-EP decoder + ITU-T T.81 LJPEG `SOF3`/`DRI` decoder + `rawler` integration
- [x] Baseline linear pipeline (`Linear Rec.2020`, DNG matrices, AgX tone mapping, ICC + EXIF JPEG export)
- [x] Working `luma photo.dng` CLI, unit/integration tests, and initial performance benchmark

## Phase 2 — Scientific Evaluation Infrastructure *(Completed)*
- [x] 14 analytical synthetic DNG ground-truth fixtures + 3 malformed DNG fixtures (`eval/synth_dng.py`)
- [x] Objective metrics library (`eval/metrics.py`: PSNR, SSIM, MS-SSIM, CIEDE2000, MTF50, overshoot/halo, false color, zipper, monotonicity, shadow bias, texture retention)
- [x] Automated reference baselines (`LibRaw dcraw_emu`, macOS `CIRAWFilter`, embedded camera preview)
- [x] Labeled visual comparison sheets, 100%/200% crops, 8× residuals, clipping maps, and histograms (`eval/visual_sheets.py`)
- [x] Baseline `exp-001-baseline` quantitative & visual report recorded before upgrades

## Phase 3 — High-Quality RAW Processing Engine *(Completed)*
- [x] Full DNG sensor prep (LinearizationTable, BlackLevelRepeatDim, ActiveArea/DefaultCrop with CFA phase shift, hot/dead pixel suppression, `GainMap` & `FixVignetteRadial`)
- [x] Multi-algorithm demosaicing (`bilinear`, `vng`, `fast-ha`, `rcd 20.01 dB`, `amaze 20.24 dB`, `lmmse 20.01 dB`, non-Bayer CFA; auto-bypassed for Linear DNG)
- [x] Highlight reconstruction (`off`, `clip`, `ratio`, `inpaint-opposed`, `guided-laplacian`)
- [x] Physically grounded denoising (DNG `NoiseProfile` + MAD, exact algebraic GAT VST, Cauchy² edge-guided chroma wavelet + Garrote luma wavelet + Buades NLM)
- [x] White balance (`camera`, `auto`, `gray-world`, `shades-of-gray`, `gray-edge`, `robust-neutral`, Kelvin/Tint/Warmth) & single-step Bradford dual-illuminant calibration (`D65 ΔE00=0.016`, `StdA ΔE00=0.015`)
- [x] Perceptual OKLab/OKLCH gamut compression + capture Richardson-Lucy deconvolution + halo-suppressed USM & Guided Filter clarity

## Phase 4 — Automatic Development & Rendering Modes *(Completed)*
- [x] Scene-referred analyzer & soft scene classifier (`night`, `low-key`, `high-key`, `backlit-hdr`, `sunset-warm`, `fog-low-contrast`, `portrait`, `high-dr`, `indoor`, `daylight`)
- [x] Bounded automatic decision engine + reduced-resolution proxy candidate optimization + C¹ cubic Hermite shadow toe
- [x] Tone mapping (`agx`, `sigmoid`, `filmic`, `reinhard`, `linear`) + Guided Filter local adaptation (`--global-only` toggle)
- [x] Distinctive `natural` & Leica-inspired `vivid` OKLab/OKLCH rendering with `--strength 0..100` & skin-tone protection
- [x] Iterative visual + quantitative tuning (`EXP-001` through `EXP-005`)

## Phase 5 — Complete CLI & Workflow Ecosystem *(Completed)*
- [x] Full photographic adjustments, output formats (JPEG, PNG 8/16, TIFF 8/16/32f, AVIF, WebP), ICC profiles (6 spaces), Lanczos resize, metadata preservation/strip/strip-location, stdin & stdout `-`
- [x] Versioned TOML Recipes (`--save-recipe`, `--recipe` bit-identical reproduction) & 7 built-in Presets (`--preset`, `luma presets`)
- [x] Inspection & diagnostic tools (`info`, `--explain`, `preview`, `algorithms`, `--compare`, `--sweep`, `--diff`, `doctor`, `benchmark`, `completions`)
- [x] Parallel batch processing (`-r`, `--jobs`, atomic writes, safe collision policies, fault isolation, `--dry-run`, `--json`) — **14/14 independent checks PASS**

## Phase 6 — Modern Local Web UI *(Completed)*
- [x] `luma serve` localhost-only Axum server with root sandboxing, origin checks, bounded 6-image proxy cache, and embedded offline assets (`rust-embed`)
- [x] Dark-neutral studio Web UI: drag-and-drop, filmstrip, fit/100% pan/zoom, Develop/Split/Before/Embedded compare, live RGB histogram & clipping overlays, Natural/Vivid, Fast/Normal/Max, collapsible Advanced Algorithms, Undo/Redo, Copy CLI, single/batch Export modal
- [x] Live Chromium verification (`1440×900` & `1050×900`): zero JS errors, zero external requests, `33–67 ms` server (`46–81 ms` RTT) cached preview latency

## Phase 7 — Performance Engineering *(Completed)*
- [x] Apple M4 5-run benchmark suite & profiling (`docs/performance.md`)
- [x] `const` color matrices, `sqrt`-indexed exact LUTs, branchless `median9`, Cauchy² rational edge weights, trig-free `Natural` fast path, `Fast-HA` demosaic, 1/8-grid Fast local tone map, low-ISO denoise gating
- [x] Verified **all targets PASS**: `Fast 232.6 ms` (≤250 ms), `Normal 426.6 ms` (≤1000 ms), `Max 653.3 ms` (≤10000 ms), `638.1 MB` peak memory footprint

## Phase 8 — Compatibility, Held-Out Evaluation & Release Readiness *(Completed)*
- [x] `val` split compatibility audit (7/7 genuine cameras GREEN; fixed `rawler` RW2 white-level scaling bug)
- [x] Single-shot unseen `held_out` evaluation (6/6 decoded; Canon R6 CR3 & Pentax K10D PEF clean pass; Leica M8/M9 & vintage Fuji/Olympus limitations documented honestly)
- [x] Licenses (`MIT`/`Apache-2.0`, `THIRD_PARTY_LICENSES.md`), Homebrew formula (`packaging/homebrew/luma.rb`), portable Linux build script (`packaging/linux/build-portable.sh`), and Final Engineering Report (`research/reports/final-engineering-report.md`)
- [x] Full Linux (`aarch64` glibc/musl + `x86_64` static musl) build, 14/14 Cargo tests, 14/14 independent format/CLI checks, 100.000% cross-arch real-RAW parity, live `luma serve` QA, `.deb` (`dpkg -i`), `install.sh`, `AppDir`, XDG presets/desktop integration, and GitHub Actions CI/Release workflows (`research/reports/linux-verification-report.md`)

## v0.2 Future Roadmap
- [ ] Empirical sub-`WhiteLevel` saturation plateau detection (Leica M8/M9 magenta highlight fix)
- [ ] Fujifilm SuperCCD 45° deskew, X-Trans Markesteijn demosaicing, vintage Olympus E-series CFA override
- [ ] Real-device CC0 Samsung S23 Expert RAW JXL DNG 1.7 regression fixture
- [ ] Bare-metal x86_64 Linux benchmark verification & optional GPU compute backend for 50–100 MP batch workloads
