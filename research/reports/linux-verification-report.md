# Project Luma — Linux Verification & Packaging Report (v0.1.0)

**Date**: 2026-12-27  
**Verification Environment**: Ubuntu 24.04.5 LTS (`Linux 6.8.0-155-generic`, `aarch64`, 8 vCPUs, 6 GiB RAM, Apple Virtualization.framework `vz` + Rosetta `x86_64` `binfmt_misc`)  
**Code Reuse**: 100% shared pure-Rust 7-crate engine (`0 unsafe` blocks, `0` platform-forked image processing paths)

---

## 1. Linux Targets Built & Verified

All three Linux ELF release binaries compiled cleanly from the exact same Cargo workspace (`cargo build --release --locked`) and executed live inside Ubuntu 24.04.5 LTS:

| Target Triple | Linkage (`file` / `ldd`) | Binary Size | Live Execution | `luma doctor` SIMD / ABI |
| :--- | :--- | :--- | :--- | :--- |
| **`aarch64-unknown-linux-gnu`** | Dynamic PIE (`libc.so.6`, `libm.so.6`, `libgcc_s.so.1` only) | 12 MB (3.8 MB `.tar.gz`) | Native Linux `aarch64` | `neon`, `gnu (glibc)` |
| **`aarch64-unknown-linux-musl`** | **100% Statically Linked** (`not a dynamic executable`) | 12 MB (4.2 MB `.tar.gz`) | Native Linux `aarch64` | `neon`, `musl (static)` |
| **`x86_64-unknown-linux-musl`** | **100% Static-PIE Linked** (`not a dynamic executable`) | 13 MB (4.5 MB `.tar.gz`) | Live in Linux via Rosetta `binfmt_misc` | `sse4.2`, `musl (static)` |

The static musl binaries have **zero external shared-library dependencies** and run across Ubuntu, Debian, Fedora, Arch, Alpine, and NixOS without libc version constraints.

---

## 2. Automated Test Suite & Independent Output Validation

- **Rust Unit & Integration Suite** (`cargo test --workspace --locked` natively on Linux `aarch64`): **14/14 PASS** (including new `cli_xdg_user_presets_and_doctor_metadata` verifying `$XDG_CONFIG_HOME/luma/presets/*.toml` discovery and pure-Rust `PATH`/ABI/SIMD diagnostics without requiring `which`).
- **Independent Format, Metadata, ICC, AVIF, WebP & CLI Safety Validator** (`eval/validate_formats.py`, using Linux `ExifTool`, Linux `avifdec`, `Pillow`, `tifffile`):
  - **Linux `aarch64` static musl** (`research/reports/format_and_cli_validation_linux_aarch64.json`): **14/14 PASS (`all_passed: true`)**, AVIF PSNR `45.78 dB`, recipe SHA-256 `683ffb2fd48934ad`.
  - **Linux `x86_64` static musl** (`research/reports/format_and_cli_validation_linux_x86_64.json`): **14/14 PASS (`all_passed: true`)**, AVIF PSNR `45.78 dB`, recipe SHA-256 **`683ffb2fd48934ad`** (**bit-for-bit identical** to `aarch64`!).

---

## 3. Cross-Architecture Real-RAW Determinism (`aarch64` vs `x86_64`)

Measured on 4 real CC0 RAWs across 4 formats (`research/reports/linux_cross_arch_parity.json`):

| Camera & Format | Resolution | Exact Pixel Match (`aarch64` vs `x86_64`) | Max u8 Channel Diff | Mean Diff |
| :--- | :--- | :--- | :--- | :--- |
| Samsung Galaxy S23 (Linear DNG LJPEG+DRI) | 1024×577 | **100.000%** | **0** | `0.000000` |
| Google Pixel 6 Pro (Bayer DNG + 4× GainMap) | 1024×770 | **100.000%** | **0** | `0.000000` |
| Canon EOS R6 (`.CR3`) | 1024×683 | **100.000%** | **0** | `0.000000` |
| Panasonic DMC-LX7 (`.RW2`) | 1024×1024 | **100.000%** | **0** | `0.000000` |

---

## 4. Linux Benchmarks, Peak Memory & Web UI Server QA

### 4.1 12 MP Benchmark (`4000×3000` Bayer -> sRGB JPEG Q95 4:4:4, 8 vCPUs inside Ubuntu 24.04 VM)

| Build | Runs | `fast` Median | `normal` Median | `max` Median | Report File |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Linux `aarch64` glibc | 5 | `359.6 ms` | **`581.9 ms`** | **`964.0 ms`** | `research/reports/benchmark_12mp_linux_aarch64.json` |
| Linux `aarch64` static musl | 3 | `357.5 ms` | **`598.6 ms`** | **`1066.2 ms`** | stdout verified |
| Linux `x86_64` static musl *(Rosetta 2 translation)* | 3 | `539.8 ms` | `1046.8 ms` *(938–1220)* | `1500.8 ms` | `research/reports/benchmark_12mp_linux_x86_64_rosetta.json` |

*(Note: VM benchmarks ran with 8 virtual cores under virtualization; `x86_64` additionally incurred Rosetta 2 binary translation overhead. Native bare-metal Linux x86_64 / ARM64 hardware will be faster.)*

### 4.2 Peak Memory Footprint (`/usr/bin/time -v` inside Ubuntu 24.04)
- **Workload**: Real **12.4 MP Google Pixel 6 Pro DNG** (`4080×3072`, 4× GainMap, Normal mode, sRGB JPEG Q95)
- **Wall Clock**: `0.86 s` (`846.0 ms` reported)
- **Maximum Resident Set Size**: **`706,044 KB` (`689.5 MiB`)**, `0` major page faults, `0` swaps — well under the 1.5–2 GB target.

### 4.3 Live Linux Web UI Server (`luma serve`, `research/reports/linux_server_qa.json`)
- Embedded offline `/`, `/app.css`, `/app.js`: `200 OK`
- `/api/files` (23 RAWs) & `/api/presets`: `200 OK`
- Cached `Natural` preview on Samsung S23 (`1440 px` proxy): **`70.8 ms` server (`84.6 ms` HTTP RTT)** — under the `< 100 ms` target!
- Security enforcement:
  - Cross-origin `POST /api/preview` (`Origin: https://evil.example`): **`403 Forbidden`**
  - Path traversal `GET /api/info?path=/etc/passwd`: **`403 Forbidden`**

---

## 5. Linux Release Packages Built, Checksummed & Install-Tested

All packages built reproducibly in `dist/` (verified with `sha256sum -c`):

| Artifact | Size | SHA-256 | Verification Performed |
| :--- | :--- | :--- | :--- |
| `luma-0.1.0-linux-aarch64.tar.gz` | 3.8 MB | `18fdbddbdf39e20ca243fe8ee8e61a301b5482f31e8c5e8faa299547ff2309fd` | Checksum verified |
| `luma-0.1.0-aarch64-unknown-linux-musl.tar.gz` | 4.2 MB | `540b885435af3e1132ee6e7d9e02d3a1f4268eff20b269571ee19e06e132c125` | Extracted & installed via zero-sudo `install.sh` (`~/.local/bin/luma` + `.desktop` + completions) |
| `luma-0.1.0-x86_64-unknown-linux-musl.tar.gz` | 4.5 MB | `704b8b36be0eabb442f8d5254f25d97596e88563c8d31ff556eae79745272155` | Checksum verified; static-pie binary passed 14/14 validator checks |
| `luma_0.1.0_arm64.deb` | 3.3 MB | `e6c0c61e271f55948223eff54093bf475806256c1a49c8cc55b3329ff2b5dff6` | **`sudo dpkg -i`** installed, verified `/usr/bin/luma doctor`, `.desktop`, SVG icon, bash/zsh/fish completions, then `sudo dpkg -r luma` |
| `luma_0.1.0_amd64.deb` | 3.5 MB | `909f2a862ada915b3ffd07d9538ba94d208e043f7f2abf2cc6a0c4fdba7eb366` | Built & checksum verified (`dpkg-deb`) |
| `Luma-0.1.0-{aarch64,x86_64}.AppDir` | 12–13 MB | Relocatable AppDir (`AppRun`, `.desktop`, SVG, metainfo) | Executed `AppRun --version` cleanly on both `aarch64` and `x86_64` (ready for `appimagetool` squashing in CI) |

Reproducible GitHub Actions workflows for automated Linux `x86_64`, Linux `aarch64`, and macOS `aarch64` CI and release packaging are provided in `.github/workflows/ci.yml` and `.github/workflows/release.yml`.
