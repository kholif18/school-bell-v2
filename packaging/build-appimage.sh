#!/usr/bin/env bash
# Build AppImage School Bell (x86_64) ke dist/SchoolBell-<versi>-x86_64.AppImage.
#
# Script menyiapkan AppDir (binary + library dari linuxdeploy +
# desktop/ikon + aset di usr/share/school-bell/assets), lalu
# membungkusnya dengan appimagetool. Kedua tool diambil dari PATH
# bila ada; bila tidak, diunduh sekali ke cache
# (~/.cache/school-bell-appimage-tools) dan dipakai ulang.
#
# Pakai:
#   ./packaging/build-appimage.sh              build release bila perlu
#   ./packaging/build-appimage.sh --skip-build pakai binary yang ada
set -euo pipefail

SKIP_BUILD=0
for arg in "$@"; do
    case "$arg" in
        --skip-build) SKIP_BUILD=1 ;;
        -h|--help)
            echo "Pakai: ./packaging/build-appimage.sh [--skip-build]"
            exit 0 ;;
        *)
            echo "Opsi tidak dikenal: $arg (coba --help)" >&2
            exit 2 ;;
    esac
done

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN_SRC="$ROOT/target/release/school-bell"
VERSION="$(sed -n 's/^version = "\([^"]*\)".*/\1/p' "$ROOT/Cargo.toml" | head -1)"
OUT_DIR="$ROOT/dist"
OUT="$OUT_DIR/SchoolBell-${VERSION:-2.1.0}-x86_64.AppImage"
TOOLS_DIR="${SCHOOL_BELL_APPIMAGE_TOOLS:-${XDG_CACHE_HOME:-$HOME/.cache}/school-bell-appimage-tools}"

# AppImage unduhan tidak butuh FUSE: selalu lewat --appimage-extract-and-run.
run_tool() {
    local path="$1"; shift
    case "$path" in
        *.AppImage) "$path" --appimage-extract-and-run "$@" ;;
        *) "$path" "$@" ;;
    esac
}

# Cetak path tool: dari PATH bila ada, selain itu unduh ke cache.
# Urutan argv penting di sini: $1=nama tool perintah, $2=nama file
# cache, $3=URL. Pesan kemajuan harus ke stderr agar tidak tertukar
# dengan path yang ditangkap pemanggil lewat $(tool_path ...).
tool_path() {
    local cmd="$1" file="$2" url="$3"
    if command -v "$cmd" >/dev/null 2>&1; then
        command -v "$cmd"
        return
    fi
    mkdir -p "$TOOLS_DIR"
    if [ ! -x "$TOOLS_DIR/$file" ]; then
        echo "Mengunduh $cmd ke $TOOLS_DIR/$file ..." >&2
        curl --fail -L -o "$TOOLS_DIR/$file.tmp" "$url"
        mv "$TOOLS_DIR/$file.tmp" "$TOOLS_DIR/$file"
        chmod +x "$TOOLS_DIR/$file"
    fi
    echo "$TOOLS_DIR/$file"
}

if [ ! -x "$BIN_SRC" ] && [ "$SKIP_BUILD" = 1 ]; then
    echo "Binary release tidak ada — jalankan tanpa --skip-build." >&2
    exit 1
fi
if [ ! -x "$BIN_SRC" ]; then
    echo "Build release ..."
    (cd "$ROOT" && cargo build --release)
fi

APPTMP="$(mktemp -d)"
trap 'rm -rf "$APPTMP"' EXIT
APPDIR="$APPTMP/AppDir"
mkdir -p "$APPDIR/usr/bin" \
         "$APPDIR/usr/share/applications" \
         "$APPDIR/usr/share/icons/hicolor/512x512/apps" \
         "$APPDIR/usr/share/school-bell/assets"

echo "Menyiapkan AppDir ..."
install -Dm755 "$BIN_SRC" "$APPDIR/usr/bin/school-bell"
cp "$ROOT/packaging/school-bell.desktop" "$APPDIR/school-bell.desktop"
cp "$ROOT/packaging/school-bell.desktop" "$APPDIR/usr/share/applications/school-bell.desktop"
cp "$ROOT/assets/icons/schoolbell.png" "$APPDIR/usr/share/icons/hicolor/512x512/apps/schoolbell.png"
cp "$ROOT/assets/icons/schoolbell.png" "$APPDIR/schoolbell.png"
cp "$ROOT/assets/icons/schoolbell.png" "$APPDIR/.DirIcon.png"
cp -r "$ROOT/assets/audio" "$APPDIR/usr/share/school-bell/assets/"
cp -r "$ROOT/assets/icons" "$APPDIR/usr/share/school-bell/assets/"

LINUXDEPLOY="$(tool_path linuxdeploy linuxdeploy-x86_64.AppImage \
    https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage)"
echo "Mengumpulkan library dengan linuxdeploy ..."
if ! run_tool "$LINUXDEPLOY" \
        --appdir "$APPDIR" \
        --executable "$APPDIR/usr/bin/school-bell" \
        --desktop-file "$APPDIR/school-bell.desktop"; then
    echo "PERINGATAN: linuxdeploy gagal — AppImage dibuat tanpa bundel library" >&2
    echo "(akan butuh library sistem yang sama dengan mesin build)." >&2
fi

# linuxdeploy membuat AppRun sendiri; bila gagal, buat AppRun manual.
if [ ! -x "$APPDIR/AppRun" ]; then
    cat > "$APPDIR/AppRun" <<'EOF'
#!/bin/sh
exec "${APPDIR}/usr/bin/school-bell" "$@"
EOF
    chmod +x "$APPDIR/AppRun"
fi

APPIMAGETOOL="$(tool_path appimagetool appimagetool-x86_64.AppImage \
    https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage)"
mkdir -p "$OUT_DIR"
export ARCH=x86_64
echo "Membungkus AppImage -> $OUT"
run_tool "$APPIMAGETOOL" "$APPDIR" "$OUT"
chmod +x "$OUT"

echo
echo "Selesai: $OUT ($(du -h "$OUT" | cut -f1))"
echo "Jalankan dengan: $OUT"
echo "(data tetap di ~/.config/school-bell dan ~/.local/share/school-bell,"
echo " sama seperti install.sh — AppImage hanya wadah programnya.)"
