# Third-Party Licenses & Notices

Project Luma is dual-licensed under the MIT License (`LICENSE-MIT`) and Apache License 2.0 (`LICENSE-APACHE`).
Normal `luma` runtime is 100% offline, pure Rust, and requires no proprietary runtime binaries or cloud services.

## Core Rust Dependencies

| Crate | Purpose | License |
| :--- | :--- | :--- |
| `rawler` | Broad camera RAW decoding (ARW, CR2, CR3, NEF, RAF, RW2, ORF, PEF, JXL DNG) | LGPL-2.1 |
| `rayon` | Data-parallel multi-threaded CPU pipeline execution | MIT OR Apache-2.0 |
| `clap` / `clap_complete` | Command-line interface parsing & shell completion generation | MIT OR Apache-2.0 |
| `serde` / `serde_json` / `toml` | Versioned recipes, presets, and structured JSON output | MIT OR Apache-2.0 |
| `jpeg-encoder` | High-quality JPEG encoding (4:4:4 & 4:2:0, ICC embedding) | MIT OR Apache-2.0 |
| `zune-jpeg` | Fast JPEG / Lossy DNG tile decoding | MIT OR Apache-2.0 OR Zlib |
| `png` | Standards-compliant 8/16-bit PNG encoding | MIT OR Apache-2.0 |
| `tiff` | 8/16/32-bit float TIFF encoding | MIT |
| `ravif` / `rgb` | Pure-Rust AVIF image encoding | BSD-3-Clause / MIT |
| `image-webp` | Pure-Rust WebP image encoding | MIT OR Apache-2.0 |
| `flate2` | Deflate / zlib decompression for DNG tiles & PNG `iCCP` chunks | MIT OR Apache-2.0 |
| `axum` / `tokio` / `tower-http` | Localhost-only Web UI HTTP server (`luma serve`) | MIT |
| `rust-embed` / `mime_guess` | Offline embedding of Web UI assets directly in the `luma` binary | MIT |
| `walkdir` / `ctrlc` / `thiserror` / `base64` | Directory traversal, graceful cancellation, error handling, preview encoding | MIT OR Apache-2.0 / Unlicense |

## Evaluation & Verification Datasets (Development Only — Not Distributed in Binary)

- **Real CC0-1.0 RAW Samples**: Downloaded during evaluation from [raw.pixls.us](https://raw.pixls.us) under `CC0-1.0` public-domain dedication; verified via SHA-256 manifest in `research/datasets/real_raw_manifest.json` and excluded from git/release artifacts.
- **External Validation Tools (Dev/QA Only)**: `LibRaw` (`dcraw_emu`, LGPL-2.1/CDDL), `ExifTool` (Artistic/GPL), `libavif` (`avifdec`, BSD-2-Clause), Apple macOS `CIRAWFilter` (system reference baseline on macOS).
