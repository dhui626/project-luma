# AGENTS.md — Persistent Engineering Protocol for Project Luma

## Mission
Build **Luma**, a production-quality, local-first, CLI-first RAW photography development engine with a modern local Web UI. Default user experience: `luma photo.dng` produces an excellent full-resolution sRGB JPEG with zero manual tuning.

## Environment & Platform Policy
- **Verified platforms**:
  - **Linux (`aarch64` & `x86_64`)**: Verified in Ubuntu 24.04.5 LTS (`aarch64` glibc + static `musl`, `x86_64` static-pie `musl`), including `.deb`, portable tarball, zero-sudo `install.sh`, `AppDir`, and GitHub Actions CI (`.github/workflows/ci.yml`).
  - **macOS**: Verified natively on Apple M4 (10-core ARM64, 16 GB RAM, macOS 15.3.1).
- **Portability**: 100% pure Rust with zero `unsafe` blocks and zero OS-specific dependencies in the core imaging pipeline.
- **Offline-first**: Normal `luma` runtime must never require network access, cloud APIs, accounts, or telemetry.

## Architecture Overview
Cargo workspace under `crates/`:
- `luma-core`: Image representations (`RawImage`, `ImageF32`, `ImageU16`, `ImageU8`), metadata (`RawMetadata`, DNG tags), versioned recipes/presets, error types, parameter bounds.
- `luma-decode`: Native pure-Rust DNG/TIFF-EP decoder (Bayer, Linear DNG, Float DNG, GainMap/OpcodeList, NoiseProfile, dual-illuminant matrices, embedded previews) + `rawler` for broad camera RAW support (ARW, CR2, CR3, NEF, RAF, RW2, ORF, PEF) + optional `libraw` FFI feature.
- `luma-color`: DNG dual-illuminant ColorMatrix/ForwardMatrix interpolation, Bradford & CAT16 chromatic adaptation, Linear Rec.2020 working space, CIE XYZ, CIELAB, OKLab/OKLCH, perceptual gamut compression, ICC profile generation (sRGB, Display P3, Adobe RGB, Rec.2020).
- `luma-pipeline`: Modular scene-referred linear float32 pipeline (sensor prep, highlight reconstruction, demosaicing, VST/multiscale denoising, white balance, auto image analysis & decision engine, tone mapping + edge-aware local adaptation, Natural/Vivid rendering, noise-aware detail/sharpening, resampling & output OETF).
- `luma-io`: Encoders (JPEG, PNG 8/16-bit, TIFF 8/16/32f, AVIF, WebP), ICC & EXIF metadata preservation/stripping, contact sheets, comparison & parameter-sweep generators.
- `luma-server`: Local `axum` HTTP server for `luma serve`, proxy/stage-cached preview engine, localhost-only security & authorized root enforcement, embedded offline Web UI assets.
- `luma-cli`: Native `luma` CLI executable (`clap`), batch processing, recipes/presets, `--explain`, `--compare`, `--sweep`, `info`, `preview`, `algorithms`, `presets`, `doctor`, `benchmark`, `serve`, shell completions.

## Session Resumption Checklist
1. Read `STATUS.md` and `ROADMAP.md`.
2. Inspect recent entries in `CHANGELOG.md` and `research/reports/`.
3. Run `cargo test --workspace` to verify green baseline.
4. Pick the highest-value unresolved quality, performance, or feature gap.
5. Follow the evidence-driven research loop: baseline -> hypothesis -> experiment -> quantitative + visual evaluation -> integrate or reject -> record findings -> rebenchmark.

## Hard Constraints
- **No complex neural networks** (no large DL models, diffusion, generative synthesis, cloud inference). Classical physics/signal-processing/color-science only (optional micro-models <= 1M params only with classical baseline + ablation).
- **Never modify original RAW files**; use atomic output writes; never silently overwrite existing files.
- **No fabricated benchmarks or fake metrics**: every reported number must come from an executed run.
- **Separate calibration accuracy from creative rendering**; never game a single metric (PSNR, saturation, entropy).
