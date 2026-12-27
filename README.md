# Project Luma

**Local-first, CLI-first computational RAW photography development engine with an embedded offline Web UI.**

```bash
luma photo.dng
```

One command develops a RAW or DNG photograph into a full-resolution, color-managed sRGB JPEG with zero manual tuning — completely offline, with zero neural networks, zero telemetry, and zero modification of your original RAW files.

---

## Highlights (Verified v0.1.0)

- **Zero-Friction CLI + Local Studio Web UI**: Single `10 MB` native binary (`luma`) embeds the complete dark-neutral Web UI (`luma serve ./photos`) with **33–67 ms** cached slider previews.
- **Physically Grounded Color Science**: Scene-referred `f32` **Linear Rec.2020 (D65)** working space, Adobe DNG dual-illuminant `ColorMatrix`/`ForwardMatrix` calibration (**`ΔE00 = 0.015`** on StdA Tungsten vs LibRaw `2.625`), perceptual **OKLab/OKLCH** rendering & gamut compression, and built-in ICC v2.4 profiles for **sRGB**, **Display P3**, **Adobe RGB**, **Rec.2020**, **Linear Rec.2020**, and **Linear sRGB**.
- **Two Distinctive Photographic Looks**:
  - **`natural`** *(default)*: Truthful, atmospheric, low-artifact rendering preserving natural skin tones, deep shadow poise, and lighting mood.
  - **`vivid`**: Sculpted tonal density and curated hue-dependent palette with skin-tone protection and non-neon greens, continuously adjustable via `--strength 0..100`.
- **Fast Portable Pure-Rust CPU Engine** *(Apple M4 10-core, 12 MP Bayer -> sRGB JPEG Q95 4:4:4, 5-run median)*:
  - **`--quality-mode fast`**: **`232.6 ms`** (target ≤ 250 ms)
  - **`--quality-mode normal`** *(default)*: **`426.6 ms`** (target ≤ 1000 ms)
  - **`--quality-mode max`**: **`653.3 ms`** (target ≤ 10000 ms)
  - Peak memory footprint on 12.4 MP DNG: **`638 MB`**
- **Broad RAW & Output Support**: Native pure-Rust DNG decoder (Bayer, Linear DNG, Float 16/32-bit, ITU-T T.81 LJPEG `SOF3` + `DRI`, Deflate, `GainMap` / `OpcodeList`, `NoiseProfile`, exact embedded previews) + `rawler` (`ARW`, `CR2`, `CR3`, `NEF`, `RW2`, `RAF`, `ORF`, `PEF`); outputs **JPEG**, **PNG (8/16-bit)**, **TIFF (8/16/32f)**, **AVIF**, and **WebP**.

---

## Quick Start

### Install on Linux (x86_64 & ARM64)
- **Debian / Ubuntu (`.deb`)**:
  ```bash
  ./packaging/linux/build-deb.sh 0.1.0 target/release/luma
  sudo dpkg -i dist/luma_0.1.0_*.deb
  ```
- **Portable Static Tarball & Zero-Sudo User Installer** (works on Ubuntu, Debian, Fedora, Arch, Alpine, NixOS — zero runtime dependencies):
  ```bash
  ./packaging/linux/build-portable.sh 0.1.0 x86_64-unknown-linux-musl   # or aarch64-unknown-linux-musl
  ./packaging/linux/install.sh                                          # installs ~/.local/bin/luma + .desktop + completions
  ```
- **AppDir / AppImage**:
  ```bash
  ./packaging/linux/build-appimage.sh 0.1.0 target/release/luma
  ```
- **User Presets (XDG Base Directory)**: Drop custom `.toml` presets in `~/.config/luma/presets/` (or `$XDG_CONFIG_HOME/luma/presets/`) and invoke with `luma photo.dng --preset <name>`.

### Build from Source (Linux & macOS)
Requires Rust 1.80+ (`cargo`, `rustc`) — zero external system libraries required:
```bash
cargo build --release --bin luma
./target/release/luma doctor
```

### Common CLI Workflows
```bash
# 1. Default zero-config development (full-res sRGB JPEG alongside input, never overwrites RAW)
luma photo.dng

# 2. Vivid look at 75% strength, Display P3, with detailed analysis report
luma photo.dng --mode vivid --strength 75 --colorspace display-p3 --explain -o photo_vivid.jpg

# 3. High-ISO Max quality (LMMSE + Guided-Laplacian + Wavelet-NLM + Richardson-Lucy)
luma night.arw --quality-mode max --exposure +0.3 -o night.jpg

# 4. Save and reproducibly replay a versioned TOML recipe (bit-identical output)
luma photo.dng --mode vivid --contrast +12 --save-recipe look.toml -o first.png
luma photo.dng --recipe look.toml -o replay.png

# 5. Parallel recursive batch processing with safe collision handling & privacy stripping
luma ./DCIM -r -o ./developed --jobs 4 --skip-existing --strip-location --template "{stem}_{mode}.{ext}"

# 6. Compare looks or sweep exposure into a labeled contact sheet
luma photo.dng --compare embedded,natural,vivid -o compare.jpg
luma photo.dng --sweep exposure=-1:1:0.5 -o sweep.jpg

# 7. Launch the offline local studio Web UI (add --open to auto-launch browser via xdg-open / open)
luma serve ./photos --port 7860 --open
```

---

## Documentation & Engineering Reports

- [Final Engineering Report (v0.1.0)](research/reports/final-engineering-report.md) — Complete benchmark tables, visual evaluation findings, compatibility matrix, and v0.2 roadmap
- [Linux Verification & Packaging Report](research/reports/linux-verification-report.md) — Ubuntu 24.04 `aarch64`/`x86_64` tests, 100% cross-arch parity, `.deb`/musl/AppDir verification
- [Architecture](docs/architecture.md) & [ADR-0001](research/decisions/0001-architecture-and-tech-stack.md)
- [Color Science](docs/color-science.md) & [Processing Pipeline](docs/pipeline.md)
- [CLI & Recipe Reference](docs/cli.md)
- [Performance & Memory Benchmarks](docs/performance.md)
- [Camera & Format Compatibility Matrix](docs/compatibility.md)
- [Scientific Research Ledger (`EXP-001`–`EXP-006`)](docs/research.md)
- [Packaging](packaging/) (`packaging/homebrew/luma.rb`, `packaging/linux/build-portable.sh`)

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE). See [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) for dependency notices.
