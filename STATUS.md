# Project Luma — Current Status

**Last updated**: 2026-12-27  
**Current Release**: **v0.1.0 — Full macOS + Linux (`aarch64` & `x86_64`) Support Verified**  
**Verified Platforms**:
- **macOS 15.3.1** (Apple M4, 10-core ARM64, 16 GB RAM) — native CLI, benchmarks, visual QA, live browser Web UI.
- **Linux Ubuntu 24.04.5 LTS** (`Linux 6.8.0`, 8 vCPUs, 6 GiB RAM) — native `aarch64` (glibc + static musl) & `x86_64` (static-pie musl via Rosetta `binfmt_misc`), 14/14 Cargo tests, 14/14 format/CLI checks on both archs, 100.000% bit-exact cross-arch real-RAW parity, live `luma serve` QA, `.deb` (`sudo dpkg -i`), portable tarballs, zero-sudo `install.sh`, and runnable `AppDir` bundles (`research/reports/linux-verification-report.md`).

## Verified Summary
- **Single Native Binary**:
  - macOS ARM64: `target/release/luma` (`10 MB`, SHA-256 `a7a95115c5c44d25ba3c37745dfb2f664ff787a1b20cfb0ea2815cb5a5c99f38`)
  - Linux packages in `dist/` (gitignored): static musl & glibc tarballs + `arm64`/`amd64` `.deb` packages + `AppDir` bundles (all `sha256sum -c` verified).
- **Workspace Tests**: `cargo test --workspace` — **14/14 PASS** on both macOS ARM64 and Linux `aarch64`, zero compiler warnings.
- **Performance (Apple M4, 12 MP Bayer -> sRGB JPEG Q95 4:4:4, 5-run median)**:
  - `Fast`: **`232.6 ms`** (target `≤ 250 ms`) — **PASS**
  - `Normal`: **`426.6 ms`** (target `≤ 1000 ms`) — **PASS**
  - `Max`: **`653.3 ms`** (target `≤ 10000 ms`) — **PASS**
  - Peak memory footprint on 12.4 MP Pixel 6 Pro DNG: **`638.1 MB`** (`608.5 MiB`)
  - Web UI cached `/api/preview` latency: **`33–67 ms` server (`46–81 ms` RTT)** (target `< 100 ms`)
- **Quality & Compatibility**:
  - Color accuracy (synthetic ColorChecker before creative rendering): **`D65 ΔE00 = 0.016`**, **`StdA ΔE00 = 0.015`** (vs LibRaw `2.625`).
  - Demosaicing: `RCD 20.01 dB`, `AMaZE 20.24 dB`, `LMMSE 20.01 dB` (`FC = 0.0273`), `Fast-HA` (`20 ms` on 12 MP).
  - Denoising: ISO 6400 `wavelet-nlm` `+6.40 dB` PSNR (`34.92 dB`), `98.1%` texture retention, `-0.00002` shadow bias.
  - Real CC0 RAW corpus: **22/22 genuine RAW files decoded across 13 camera brands & 9 formats** (`9/9 dev` clean, `7/7 val` clean, `6/6 held_out` decoded with `2/6` clean modern CR3/PEF, `2/6` partial Leica M8/M9 pink highlight ceiling, `2/6` vintage 2000–2003 Fuji SuperCCD/Olympus E-10 limitations documented honestly).
  - Output formats & CLI safety: **14/14 independent validator checks PASS** (`ExifTool`, `avifdec`, `Pillow`, `tifffile`).

## Next Priorities (v0.2 Backlog)
1. Empirical sub-`WhiteLevel` highlight saturation plateau detection (fixes Leica M8/M9 pink clipped highlights).
2. Legacy Fujifilm SuperCCD 45° deskew, X-Trans Markesteijn demosaicing, and vintage Olympus E-series CFA override.
3. Acquire a verified CC0 Samsung Galaxy S23 Expert RAW JXL DNG 1.7 sample for real-device verification.
4. Bare-metal Linux `x86_64` benchmark run (GitHub Actions CI workflow ready in `.github/workflows/ci.yml`) and optional Windows build verification.
