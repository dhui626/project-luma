# Changelog

All notable engineering milestones of Project Luma are documented here.

## [0.1.0] — 2026-12-27

### Added — Full Linux Support & Packaging
- **Linux XDG & CLI Ergonomics**:
  - XDG Base Directory user preset discovery (`$XDG_CONFIG_HOME/luma/presets`, `~/.config/luma/presets`, `/usr/share/luma/presets`) across CLI (`luma presets`, `--preset`) and Web UI (`/api/presets`).
  - Pure-Rust `PATH` lookup in `luma doctor` (zero `which` dependency for minimal Linux distros/containers) plus OS/ABI (`gnu (glibc)` / `musl (static)`), SIMD (`neon`/`sse4.2`/`avx2`/`fma`), `darktable-cli` detection, and user preset directory reporting.
  - Added `--open` flag to `luma serve` using `xdg-open` on Linux and `open` on macOS.
  - Guarded macOS `CIRAWFilter` baseline in `eval/baselines.py` with `sys.platform == "darwin"` and added `darktable-cli` Linux baseline support.
- **Linux Desktop Integration & Packaging (`packaging/linux/`)**:
  - `luma.desktop` (with RAW MIME types), scalable `luma.svg` icon, and FreeDesktop AppStream `io.github.projectluma.luma.metainfo.xml`.
  - `build-portable.sh` (supports glibc and 100% static `musl` targets for `aarch64` & `x86_64`), `build-deb.sh` (`arm64` & `amd64` Debian packages), `build-appimage.sh` (relocatable `AppDir` + `appimagetool`), and zero-sudo `install.sh`.
  - Reproducible GitHub Actions CI & release workflows (`.github/workflows/ci.yml`, `.github/workflows/release.yml`).
- **Real Linux Runtime Verification (`research/reports/linux-verification-report.md`)**:
  - Built and executed `aarch64-unknown-linux-gnu`, static `aarch64-unknown-linux-musl`, and static-pie `x86_64-unknown-linux-musl` inside Ubuntu 24.04.5 LTS (`Linux 6.8.0` + Rosetta `binfmt_misc`).
  - Verified 14/14 Cargo tests, 14/14 independent format/CLI checks on both `aarch64` & `x86_64`, **100.000% bit-exact pixel parity** between `aarch64` and `x86_64` on 4 real RAWs, Linux 12 MP benchmarks (`357.5 / 581.9 / 964.0 ms`), `689.5 MiB` Peak RSS on 12.4 MP Pixel 6 Pro, live `luma serve` (`70.8 ms` cached preview + 403 CSRF/path-traversal blocks), and real `sudo dpkg -i`, `install.sh`, and `AppDir` execution.

### Added — Core Engine, CLI & Web UI
- **7-Crate Pure-Rust RAW Development Engine** (`luma-core`, `luma-decode`, `luma-color`, `luma-pipeline`, `luma-io`, `luma-server`, `luma-cli`) with zero `unsafe` code, zero neural network dependencies, and 100% offline execution.
- **Native DNG/TIFF-EP + ITU-T T.81 Lossless JPEG (`SOF3` + `DRI`/`RST0..7`) Decoder** supporting Bayer CFA, Linear DNG (automatic demosaic bypass), Float 16/32-bit DNG, Deflate + Predictors 2 & 3, Lossy JPEG tiles, `OpcodeList` (`GainMap`, `FixVignetteRadial`, `FixBadPixelsList`), `NoiseProfile`, dual-illuminant calibration matrices, and bit-exact embedded preview extraction; paired with `rawler` for `ARW`, `CR2`, `CR3`, `NEF`, `RW2`, `RAF`, `ORF`, and `PEF`.
- **Scene-Referred Linear Rec.2020 + OKLab/OKLCH Pipeline**:
  - Demosaicing: `bilinear`, `vng`, `fast-ha`, Nyquist-proof `rcd` (`20.01 dB`), `amaze` (`20.24 dB`), `lmmse` (`20.01 dB`), generic non-Bayer CFA, and lateral CA suppression.
  - Highlight recovery: `off`, `clip`, `ratio`, `inpaint-opposed`, `guided-laplacian`.
  - Denoising: Poisson-Gaussian Generalized Anscombe VST (exact algebraic inverse), Cauchy² edge-guided multiscale à trous chroma wavelet, Non-Negative Garrote luma wavelet, and Buades patch NLM (`+6.40 dB` at ISO 6400 with `98.1%` texture retention).
  - Automatic development engine with scene classifier, highlight-headroom protection, smooth C¹ cubic Hermite shadow toe, reduced-resolution proxy candidate optimization, and Guided Filter local tone adaptation (`--global-only` toggle).
  - Tone mappers (`agx`, `sigmoid`, `filmic`, `reinhard`, `linear`) and distinctive `natural` & Leica-inspired `vivid` OKLab/OKLCH rendering with `--strength 0..100` and skin-tone protection.
  - Capture Richardson-Lucy deconvolution (`max`), Guided Filter clarity, noise-gated texture, and halo-suppressed USM.
- **Standards-Compliant Output Codecs & CLI**: JPEG (4:4:4/4:2:0, ICC + EXIF + `--strip-metadata`/`--strip-location`/`--no-icc`), PNG 8/16 (`iCCP`), TIFF 8/16/32f (ICC tag `34675`), AVIF (`ravif`), WebP, atomic writes, collision safety, parallel batch `-r --jobs`, versioned TOML recipes & 7 presets, `--explain`, `--compare`, `--sweep`, `info`, `preview`, `algorithms`, `presets`, `doctor`, `benchmark`, `serve`, and shell completions.
- **Offline Embedded Local Web UI (`luma serve`)**: Localhost-only Axum server with canonicalized root confinement, 6-image proxy cache (`33–67 ms` server preview latency), dark-neutral studio layout, live RGB histogram, Develop/Split/Before/Embedded compare, 100%/Fit zoom, clipping overlays, collapsible Advanced Algorithms, Undo/Redo, Copy CLI, and Export modal.
- **Scientific Evaluation Suite (`eval/`) & 6 Logged Experiments (`EXP-001`–`EXP-006`)**: 14 synthetic analytical fixtures + 22 real CC0 RAWs across 13 camera brands with quantitative + visual audits vs LibRaw `dcraw_emu` and Apple `CIRAWFilter`.
- **Packaging & Licensing**: Dual `MIT` / `Apache-2.0`, `THIRD_PARTY_LICENSES.md`, macOS Homebrew formula (`packaging/homebrew/luma.rb`), and portable Linux release build script (`packaging/linux/build-portable.sh`).

### Fixed During Validation & Research Loops
- Fixed Samsung Galaxy S23 12-bit Linear DNG `DRI=64000` restart-interval decoding via native `ljpeg.rs`.
- Fixed dual-illuminant chromatic adaptation error (`StdA ΔE00: 1.92 -> 0.015`, 170× better than LibRaw `2.625`).
- Fixed inverse-GAT shadow bias (`-0.0064 -> -0.00002`), wavelet border frames, chroma edge halos, and ISO 6400 NLM ordering.
- Fixed Nyquist blindness in `RCD` demosaicing (`18.27 -> 20.01 dB`).
- Replaced hard black-point subtraction with C¹ cubic Hermite shadow toe (Sony A7S shadow clip `15-20% -> 0.86%`) and tightened bright-sky highlight headroom (Pixel 6 Pro cloud clip `0.000%`).
- Fixed `rawler` white-level false-rescaling bug caught on Panasonic DMC-LX7 `.RW2` during `val` split.
- Fixed Web UI `#empty-state` `[hidden]` CSS override and medium-width topbar overflow caught during live browser QA.
- Optimized 12 MP Apple M4 performance from `895 / 1223 / 1923 ms` down to **`232.6 / 426.6 / 653.3 ms`** (`Fast` / `Normal` / `Max`).
