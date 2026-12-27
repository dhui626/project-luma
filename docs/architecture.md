# Luma Architecture

## Overview

Luma separates the computational photography development engine from every user-facing interface. The CLI, embeddable Rust library, and local Web UI all invoke the exact same `luma-pipeline` engine using the exact same `DevelopmentConfig` / `Recipe` representation.

```
RAW File (.dng, .arw, .cr2, .cr3, .nef, .raf, .rw2, .orf, .pef)
    │
    ▼
luma-decode        Native DNG/TIFF-EP parser + rawler multi-camera backend
    │              Outputs RawImage (Bayer CFA or Linear RGB, f32/u16) + RawMetadata
    ▼
luma-pipeline      1. Sensor Prep (Linearization, Black/White, ActiveArea, HotPixel, GainMap/LSC, CA)
                   2. Highlight Reconstruction (Clip / Ratio / Inpaint-Opposed / Guided-Laplacian)
                   3. Demosaicing (Bilinear / VNG / RCD / AMaZE / LMMSE; bypassed for Linear DNG)
                   4. White Balance & Camera-to-Working Calibration (DNG Dual-Illuminant -> XYZ -> Linear Rec.2020)
                   5. Sensor-Calibrated Denoising (Generalized Anscombe VST + Multiscale Wavelet / Guided NLM)
                   6. Scene-Referred Image Analysis & Automatic Decision Engine
                   7. Exposure, Tone Mapping (AgX / Sigmoid / Filmic / Reinhard) + Edge-Aware Local Adaptation
                   8. Creative Rendering Engine (Natural / Vivid in OKLab/OKLCH, Hue-Preserving Gamut Mapping)
                   9. Noise-Aware Detail Rendering (Capture RL Deconvolution, Halo-Suppressed Sharpening & Clarity)
                  10. Output Transform (Lanczos3 Resize, Working -> Target Gamut, OETF, Dithering)
    │
    ▼
luma-io            Encoders (JPEG, PNG 8/16, TIFF 8/16/32f, AVIF, WebP), ICC profiles, EXIF preservation/stripping
```

## Workspace Crates

| Crate | Role | Key Dependencies |
| :--- | :--- | :--- |
| `luma-core` | Linear float32 image buffers, `RawImage`, `RawMetadata`, `DevelopmentConfig`, versioned `Recipe` & `Preset`, error types | `serde`, `toml`, `thiserror` |
| `luma-decode` | Native DNG/TIFF-EP reader (Bayer, Linear, Float, Lossless/Lossy JPEG, Deflate, OpcodeList/GainMap, NoiseProfile, dual-illuminant matrices, embedded previews) + `rawler` backend | `rawler`, `flate2`, `zune-jpeg` |
| `luma-color` | Color matrices, dual-illuminant interpolation, Bradford/CAT16 adaptation, XYZ/Rec.2020/sRGB/P3/AdobeRGB/OKLab/OKLCH, gamut compression, ICC v2/v4 generation | `luma-core` |
| `luma-pipeline` | All RAW processing algorithms, image analysis, automatic decision engine, rendering modes (`natural`, `vivid`), quality tiers (`fast`, `normal`, `max`), proxy & stage caching | `luma-core`, `luma-color`, `rayon` |
| `luma-io` | Image encoders (JPEG/PNG/TIFF/AVIF/WebP), EXIF transfer/strip, contact sheets, comparison & sweep renderers | `jpeg-encoder`, `png`, `tiff`, `ravif`, `image-webp` |
| `luma-server` | Local `axum` server for `luma serve`, proxy/stage-cached preview engine, localhost/root/origin security, embedded offline Web UI | `axum`, `tokio`, `rust-embed` |
| `luma-cli` | Native `luma` executable: single/batch processing, `info`, `preview`, `algorithms`, `presets`, `doctor`, `benchmark`, `serve`, shell completions | `clap`, `clap_complete`, `rayon` |

## Cross-Platform Strategy

- **Primary dev/verification**: macOS ARM64 (Apple M4).
- **Linux & Windows compatibility**: Default build uses 100% portable Rust (`cargo build --release`) with zero mandatory C libraries, supporting x86_64 and ARM64 CPUs with automatic LLVM vectorization and explicit SIMD paths behind safe feature detection.
- **Determinism**: Fixed deterministic reduction order in image analysis and parallel row-wise tiling guarantees identical pixel results across thread counts on a given architecture.
