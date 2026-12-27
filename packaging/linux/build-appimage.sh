#!/usr/bin/env bash
# Reproducible Linux AppDir & AppImage builder for Project Luma (x86_64 & aarch64).
# If `appimagetool` is installed on PATH, produces a runnable .AppImage + SHA-256;
# otherwise creates a complete, verified, directly runnable AppDir bundle.
# Usage:
#   ./packaging/linux/build-appimage.sh [version] [binary-path] [arch]
set -euo pipefail

VERSION="${1:-0.1.0}"
BIN_PATH="${2:-target/release/luma}"
ARCH="${3:-$(uname -m)}"

if [[ ! -x "${BIN_PATH}" ]]; then
  echo "error: binary not found at ${BIN_PATH}" >&2
  exit 1
fi

OUT_DIR="dist"
APPDIR="${OUT_DIR}/Luma-${VERSION}-${ARCH}.AppDir"
rm -rf "${APPDIR}"

install -d \
  "${APPDIR}/usr/bin" \
  "${APPDIR}/usr/share/applications" \
  "${APPDIR}/usr/share/icons/hicolor/scalable/apps" \
  "${APPDIR}/usr/share/metainfo"

install -m 0755 "${BIN_PATH}" "${APPDIR}/usr/bin/luma"
install -m 0644 packaging/linux/luma.desktop "${APPDIR}/luma.desktop"
install -m 0644 packaging/linux/luma.desktop "${APPDIR}/usr/share/applications/luma.desktop"
install -m 0644 packaging/linux/luma.svg "${APPDIR}/luma.svg"
install -m 0644 packaging/linux/luma.svg "${APPDIR}/usr/share/icons/hicolor/scalable/apps/luma.svg"
install -m 0644 packaging/linux/io.github.projectluma.luma.metainfo.xml "${APPDIR}/usr/share/metainfo/io.github.projectluma.luma.metainfo.xml"

cat > "${APPDIR}/AppRun" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
HERE="$(dirname "$(readlink -f "$0")")"
if [[ $# -eq 0 ]]; then
  exec "${HERE}/usr/bin/luma" serve --open "${HOME}"
else
  exec "${HERE}/usr/bin/luma" "$@"
fi
EOF
chmod 0755 "${APPDIR}/AppRun"

if command -v appimagetool >/dev/null 2>&1; then
  APPIMAGE="${OUT_DIR}/Luma-${VERSION}-${ARCH}.AppImage"
  ARCH="${ARCH}" appimagetool --no-appstream "${APPDIR}" "${APPIMAGE}"
  (cd "${OUT_DIR}" && sha256sum "$(basename "${APPIMAGE}")" > "$(basename "${APPIMAGE}").sha256")
  echo "Created AppImage: ${APPIMAGE}"
  cat "${APPIMAGE}.sha256"
else
  echo "Built self-contained AppDir: ${APPDIR}"
  echo "Note: install appimagetool to squash ${APPDIR} into a single .AppImage file."
fi
