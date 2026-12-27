#!/usr/bin/env bash
# Reproducible portable Linux release tarball builder (x86_64 & aarch64, glibc or static musl).
# Usage:
#   ./packaging/linux/build-portable.sh [version] [rust-target]
# Example:
#   ./packaging/linux/build-portable.sh 0.1.0
#   ./packaging/linux/build-portable.sh 0.1.0 x86_64-unknown-linux-musl
set -euo pipefail

VERSION="${1:-0.1.0}"
TARGET="${2:-}"
OUT_DIR="dist"
TARGET_DIR="${CARGO_TARGET_DIR:-target}"

if [[ -n "${TARGET}" ]]; then
  echo "Building Project Luma v${VERSION} for target ${TARGET}..."
  cargo build --release --locked --bin luma --target "${TARGET}"
  BIN_PATH="${TARGET_DIR}/${TARGET}/release/luma"
  LABEL="${TARGET}"
else
  ARCH="$(uname -m)"
  OS="$(uname -s | tr '[:upper:]' '[:lower:]')"
  echo "Building Project Luma v${VERSION} for host ${OS}-${ARCH}..."
  cargo build --release --locked --bin luma
  BIN_PATH="${TARGET_DIR}/release/luma"
  LABEL="${OS}-${ARCH}"
fi

STAGE="luma-${VERSION}-${LABEL}"
STAGE_DIR="${OUT_DIR}/${STAGE}"
rm -rf "${STAGE_DIR}"
mkdir -p "${STAGE_DIR}/completions" "${STAGE_DIR}/share"

cp "${BIN_PATH}" "${STAGE_DIR}/luma"
chmod 0755 "${STAGE_DIR}/luma"
cp README.md LICENSE-MIT LICENSE-APACHE THIRD_PARTY_LICENSES.md "${STAGE_DIR}/"
cp packaging/linux/install.sh "${STAGE_DIR}/install.sh"
chmod 0755 "${STAGE_DIR}/install.sh"
cp packaging/linux/luma.desktop packaging/linux/luma.svg packaging/linux/io.github.projectluma.luma.metainfo.xml "${STAGE_DIR}/share/"

# Generate completions when the built binary can execute on this host
if "${STAGE_DIR}/luma" completions bash > "${STAGE_DIR}/completions/luma.bash" 2>/dev/null; then
  "${STAGE_DIR}/luma" completions zsh  > "${STAGE_DIR}/completions/_luma"
  "${STAGE_DIR}/luma" completions fish > "${STAGE_DIR}/completions/luma.fish"
else
  rm -f "${STAGE_DIR}/completions/luma.bash"
fi

# Strip debug symbols if strip is available and binary matches host arch
if [[ -z "${TARGET}" ]] && command -v strip >/dev/null 2>&1; then
  strip "${STAGE_DIR}/luma" 2>/dev/null || true
fi

tar -C "${OUT_DIR}" -czf "${OUT_DIR}/${STAGE}.tar.gz" "${STAGE}"
if command -v sha256sum >/dev/null 2>&1; then
  (cd "${OUT_DIR}" && sha256sum "${STAGE}.tar.gz" > "${STAGE}.tar.gz.sha256")
else
  (cd "${OUT_DIR}" && shasum -a 256 "${STAGE}.tar.gz" > "${STAGE}.tar.gz.sha256")
fi

echo "Created portable release archive: ${OUT_DIR}/${STAGE}.tar.gz"
cat "${OUT_DIR}/${STAGE}.tar.gz.sha256"
