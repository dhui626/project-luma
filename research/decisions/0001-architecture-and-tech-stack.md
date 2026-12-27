# ADR-0001: Core Architecture, Language Selection, and Platform Strategy

**Status**: Accepted  
**Date**: 2026-12-27

## Context
Project Luma requires a production-grade, local-first RAW photography development engine with:
- Full-resolution 12+ MP CPU performance targets (Fast <= 0.25s, Normal <= 1.0s, Max <= 10s).
- Memory safety when parsing untrusted/malformed RAW and DNG binary containers.
- Complete programmatic control over every processing stage (sensor prep, highlight reconstruction, demosaicing, denoising, color calibration, automatic development, tone mapping, Natural/Vivid rendering, detail rendering).
- Broad RAW format support (DNG Bayer/Linear/Float/Compressed/GainMap as top priority, plus ARW, CR2, CR3, NEF, RAF, RW2, ORF, PEF).
- Output support for JPEG, PNG (8/16-bit), TIFF (8/16/32f), AVIF, ICC profiles, and EXIF preservation/stripping.
- Single native CLI executable with embedded offline Web UI (`luma serve`).
- Primary development and verification on macOS Apple Silicon (M4), with clean source & build compatibility for Linux (x86_64 and ARM64) and Windows.

## Decision
1. **Implementation Language**: **Rust** (Cargo workspace, 7 modular crates).
   - LLVM backend delivers native performance parity with C++20 (NEON auto-vectorization on Apple M4, AVX2 on Linux x86_64) while eliminating memory-safety vulnerabilities on malformed TIFF/DNG streams.
   - `rayon` provides deterministic work-stealing parallelism without thread oversubscription.
   - Pure-Rust core + `clap` + `serde`/`toml` + `axum` + `rust-embed` produces a single self-contained native binary with zero external runtime dependencies and trivial cross-platform builds on Linux and macOS.
2. **RAW Decoding Strategy (Layered)**:
   - **Layer 1 — Native DNG/TIFF-EP engine (`luma-decode::dng`)**: Full direct control over TIFF/IFD/SubIFD trees, Bayer & Linear DNG, integer (8/10/12/14/16-bit) & floating-point (16/24/32-bit) DNG, Lossless JPEG (ITU-T T.81), Deflate/Uncompressed, Baseline JPEG lossy DNG, `BlackLevelRepeatDim`, `LinearizationTable`, `ActiveArea`, `DefaultCropOrigin/Size`, `NoiseProfile`, dual-illuminant `ColorMatrix1/2`, `ForwardMatrix1/2`, `CameraCalibration1/2`, `AnalogBalance`, `BaselineExposure`, `OpcodeList1/2/3` (`GainMap`, `FixVignetteRadial`, `FixBadPixelsList`), and exact raw extraction of embedded JPEG previews without recompression.
   - **Layer 2 — `rawler` (pure Rust)**: Broad support for proprietary camera RAW formats (Sony ARW, Canon CR2/CR3, Nikon NEF, Fujifilm RAF, Panasonic RW2, Olympus ORF, Pentax PEF) and exotic DNG compressions without C++ build friction on Linux/macOS.
   - **Layer 3 — Optional `libraw` integration / baseline**: System `libraw` (`dcraw_emu`) used in the evaluation suite as an independent reference RAW processor, and optionally linkable for verification.
3. **Working Color Space**: **Scene-referred Linear Rec.2020 (f32, D65)** for linear photographic operations (WB, highlight recovery, exposure, denoising, tone mapping), with **OKLab / OKLCH** for perceptual chroma shaping, gamut compression, and Natural/Vivid color rendering, and **CIE XYZ (D50/D65)** with Bradford/CAT16 chromatic adaptation for DNG camera calibration.
4. **Research & Evaluation Tooling**: Isolated Python environment (`eval/.venv` via `uv`) for analytical synthetic DNG generation, objective metrics (`CIEDE2000`, `SSIM`, `MS-SSIM`, `MTF50`, noise PSD, false color), baseline comparison runners, and visual comparison sheet generation. Never required by end users of `luma`.

## Consequences
- Zero mandatory C library installation required to compile `luma` on Linux or macOS (`cargo build --release`).
- Fast iteration on computational photography algorithms in clean, unit-tested, SIMD-friendly Rust modules.
- Strict separation between core library (`luma-core` / `luma-pipeline`) and frontends (`luma-cli`, `luma-server`, `web/`).
