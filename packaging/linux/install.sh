#!/usr/bin/env bash
# Zero-sudo user-space Linux installer for Project Luma.
# Installs binary to ~/.local/bin/luma plus shell completions and XDG desktop entry.
set -euo pipefail

PREFIX="${LUMA_PREFIX:-${HOME}/.local}"
BIN_DIR="${PREFIX}/bin"
DATA_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [[ -x "${SCRIPT_DIR}/luma" ]]; then
  SRC_BIN="${SCRIPT_DIR}/luma"
  SHARE_DIR="${SCRIPT_DIR}/share"
  COMP_DIR="${SCRIPT_DIR}/completions"
elif [[ -x "${SCRIPT_DIR}/../../target/release/luma" ]]; then
  SRC_BIN="${SCRIPT_DIR}/../../target/release/luma"
  SHARE_DIR="${SCRIPT_DIR}"
  COMP_DIR=""
else
  echo "error: luma binary not found. Run 'cargo build --release --bin luma' first." >&2
  exit 1
fi

install -d "${BIN_DIR}" "${DATA_DIR}/applications" "${DATA_DIR}/icons/hicolor/scalable/apps" "${DATA_DIR}/metainfo"
install -m 0755 "${SRC_BIN}" "${BIN_DIR}/luma"

if [[ -f "${SHARE_DIR}/luma.desktop" ]]; then
  install -m 0644 "${SHARE_DIR}/luma.desktop" "${DATA_DIR}/applications/luma.desktop"
  install -m 0644 "${SHARE_DIR}/luma.svg" "${DATA_DIR}/icons/hicolor/scalable/apps/luma.svg"
  install -m 0644 "${SHARE_DIR}/io.github.projectluma.luma.metainfo.xml" "${DATA_DIR}/metainfo/io.github.projectluma.luma.metainfo.xml"
fi

# Shell completions
install -d "${DATA_DIR}/bash-completion/completions" "${DATA_DIR}/zsh/site-functions" "${DATA_DIR}/fish/vendor_completions.d"
if [[ -n "${COMP_DIR}" && -f "${COMP_DIR}/luma.bash" ]]; then
  install -m 0644 "${COMP_DIR}/luma.bash" "${DATA_DIR}/bash-completion/completions/luma"
  install -m 0644 "${COMP_DIR}/_luma" "${DATA_DIR}/zsh/site-functions/_luma"
  install -m 0644 "${COMP_DIR}/luma.fish" "${DATA_DIR}/fish/vendor_completions.d/luma.fish"
else
  "${BIN_DIR}/luma" completions bash > "${DATA_DIR}/bash-completion/completions/luma" || true
  "${BIN_DIR}/luma" completions zsh  > "${DATA_DIR}/zsh/site-functions/_luma" || true
  "${BIN_DIR}/luma" completions fish > "${DATA_DIR}/fish/vendor_completions.d/luma.fish" || true
fi

echo "Installed luma -> ${BIN_DIR}/luma"
if [[ ":${PATH}:" != *":${BIN_DIR}:"* ]]; then
  echo "Note: add ${BIN_DIR} to your PATH (e.g. export PATH=\"\${HOME}/.local/bin:\${PATH}\")"
fi
"${BIN_DIR}/luma" --version
