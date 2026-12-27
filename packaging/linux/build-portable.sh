#!/usr/bin/env bash
# Reproducible portable Linux release build script for Project Luma (x86_64 & aarch64).
# Requires only a standard Rust toolchain (`cargo`, `rustc`) — zero macOS or system C-library dependencies.
set -euo pipefail

VERSION="${1:-0.1.0}"
ARCH="$(uname -m)"
OS="$(uname -s | tr '[:upper:]' '[:lower:]')"
OUT_DIR="dist"
STAGE="luma-${VERSION}-${OS}-${ARCH}"

echo "Building Project Luma v${VERSION} for ${OS}-${ARCH}..."
cargo build --release --locked --bin luma

mkdir -p "${OUT_DIR}/${STAGE}/completions"
cp target/release/luma "${OUT_DIR}/${STAGE}/luma"
cp README.md LICENSE-MIT LICENSE-APACHE THIRD_PARTY_LICENSES.md "${OUT_DIR}/${STAGE}/"

"${OUT_DIR}/${STAGE}/luma" completions bash > "${OUT_DIR}/${STAGE}/completions/luma.bash"
"${OUT_DIR}/${STAGE}/luma" completions zsh  > "${OUT_DIR}/${STAGE}/completions/_luma"
"${OUT_DIR}/${STAGE}/luma" completions fish > "${OUT_DIR}/${STAGE}/completions/luma.fish"

tar -C "${OUT_DIR}" -czf "${OUT_DIR}/${STAGE}.tar.gz" "${STAGE}"
if command -v sha256sum >/dev/null 2>&1; then
  (cd "${OUT_DIR}" && sha256sum "${STAGE}.tar.gz" > "${STAGE}.tar.gz.sha256")
else
  (cd "${OUT_DIR}" && shasum -a 256 "${STAGE}.tar.gz" > "${STAGE}.tar.gz.sha256")
fi

echo "Created portable release archive: ${OUT_DIR}/${STAGE}.tar.gz"
cat "${OUT_DIR}/${STAGE}.tar.gz.sha256"
