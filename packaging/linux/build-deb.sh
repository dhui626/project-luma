#!/usr/bin/env bash
# Reproducible Debian/Ubuntu (.deb) package builder for Project Luma (amd64 & arm64).
# Usage:
#   ./packaging/linux/build-deb.sh [version] [binary-path] [deb-arch]
# Example:
#   ./packaging/linux/build-deb.sh 0.1.0 target/release/luma
#   ./packaging/linux/build-deb.sh 0.1.0 target/x86_64-unknown-linux-musl/release/luma amd64
set -euo pipefail

VERSION="${1:-0.1.0}"
BIN_PATH="${2:-target/release/luma}"
DEB_ARCH="${3:-}"

if [[ -z "${DEB_ARCH}" ]]; then
  case "$(uname -m)" in
    x86_64)  DEB_ARCH="amd64" ;;
    aarch64|arm64) DEB_ARCH="arm64" ;;
    *) echo "error: unsupported arch $(uname -m)" >&2; exit 1 ;;
  esac
fi

if [[ ! -x "${BIN_PATH}" ]]; then
  echo "error: binary not found at ${BIN_PATH}. Build it with cargo first." >&2
  exit 1
fi

OUT_DIR="dist"
PKG_ROOT="${OUT_DIR}/deb-stage-${DEB_ARCH}"
rm -rf "${PKG_ROOT}"

install -d \
  "${PKG_ROOT}/DEBIAN" \
  "${PKG_ROOT}/usr/bin" \
  "${PKG_ROOT}/usr/share/applications" \
  "${PKG_ROOT}/usr/share/icons/hicolor/scalable/apps" \
  "${PKG_ROOT}/usr/share/metainfo" \
  "${PKG_ROOT}/usr/share/bash-completion/completions" \
  "${PKG_ROOT}/usr/share/zsh/vendor-completions" \
  "${PKG_ROOT}/usr/share/fish/vendor_completions.d" \
  "${PKG_ROOT}/usr/share/doc/luma"

install -m 0755 "${BIN_PATH}" "${PKG_ROOT}/usr/bin/luma"
install -m 0644 packaging/linux/luma.desktop "${PKG_ROOT}/usr/share/applications/luma.desktop"
install -m 0644 packaging/linux/luma.svg "${PKG_ROOT}/usr/share/icons/hicolor/scalable/apps/luma.svg"
install -m 0644 packaging/linux/io.github.projectluma.luma.metainfo.xml "${PKG_ROOT}/usr/share/metainfo/io.github.projectluma.luma.metainfo.xml"
install -m 0644 LICENSE-MIT "${PKG_ROOT}/usr/share/doc/luma/LICENSE-MIT"
install -m 0644 LICENSE-APACHE "${PKG_ROOT}/usr/share/doc/luma/LICENSE-APACHE"
install -m 0644 THIRD_PARTY_LICENSES.md "${PKG_ROOT}/usr/share/doc/luma/copyright"

if "${BIN_PATH}" completions bash > "${PKG_ROOT}/usr/share/bash-completion/completions/luma" 2>/dev/null; then
  "${BIN_PATH}" completions zsh  > "${PKG_ROOT}/usr/share/zsh/vendor-completions/_luma"
  "${BIN_PATH}" completions fish > "${PKG_ROOT}/usr/share/fish/vendor_completions.d/luma.fish"
else
  rm -f "${PKG_ROOT}/usr/share/bash-completion/completions/luma"
fi

INSTALLED_KB="$(du -sk "${PKG_ROOT}" | awk '{print $1}')"

cat > "${PKG_ROOT}/DEBIAN/control" <<EOF
Package: luma
Version: ${VERSION}
Section: graphics
Priority: optional
Architecture: ${DEB_ARCH}
Installed-Size: ${INSTALLED_KB}
Maintainer: Project Luma Contributors <maintainers@project-luma.local>
Homepage: https://github.com/project-luma/luma
Description: Local-first computational RAW photography development engine
 Project Luma develops RAW and DNG photographs into full-resolution,
 color-managed JPEG, PNG, TIFF, AVIF, and WebP outputs completely offline,
 with an embedded dark-neutral local Web UI (luma serve).
EOF

DEB_FILE="${OUT_DIR}/luma_${VERSION}_${DEB_ARCH}.deb"
dpkg-deb --root-owner-group --build "${PKG_ROOT}" "${DEB_FILE}"
rm -rf "${PKG_ROOT}"

(cd "${OUT_DIR}" && sha256sum "$(basename "${DEB_FILE}")" > "$(basename "${DEB_FILE}").sha256")
echo "Created Debian package: ${DEB_FILE}"
cat "${DEB_FILE}.sha256"
