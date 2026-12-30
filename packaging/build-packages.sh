#!/usr/bin/env bash
# Build paket .deb, .rpm, dan .tar.gz portable ke dist/.
# (Binary hasil build sengaja tidak masuk git — lihat .gitignore;
#  file di dist/ diunggah manual ke GitHub Releases.)
#
# Metadata paket ada di Cargo.toml ([package.metadata.deb] dan
# [package.metadata.rpm]); .tar.gz adalah salinan repo ramping
# yang bisa dipasang dengan ./install.sh --skip-build.
#
# Pakai:
#   ./packaging/build-packages.sh              build release bila perlu
#   ./packaging/build-packages.sh --skip-build pakai binary yang ada
set -euo pipefail

SKIP_BUILD=0
for arg in "$@"; do
    case "$arg" in
        --skip-build) SKIP_BUILD=1 ;;
        -h|--help)
            echo "Pakai: ./packaging/build-packages.sh [--skip-build]"
            echo "Hasil: dist/*.deb, dist/*.rpm, dist/*.tar.gz, dist/*.AppImage (terpisah)"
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
mkdir -p "$OUT_DIR"
export PATH="$HOME/.cargo/bin:$PATH"

pasang_tool() {
    if ! command -v "$1" >/dev/null 2>&1; then
        echo "Memasang $1 (sekali saja, dari crates.io) ..."
        cargo install "$1"
    fi
}

if [ ! -x "$BIN_SRC" ] && [ "$SKIP_BUILD" = 1 ]; then
    echo "Binary release tidak ada — jalankan tanpa --skip-build." >&2
    exit 1
fi
if [ ! -x "$BIN_SRC" ]; then
    echo "Build release ..."
    (cd "$ROOT" && cargo build --release)
fi

# --- .tar.gz portable (layout sama dengan repo: install.sh tinggal jalan)
echo "Membuat tarball portable ..."
STAGE_ROOT="$(mktemp -d)"
trap 'rm -rf "$STAGE_ROOT"' EXIT
STAGE="$STAGE_ROOT/school-bell-$VERSION"
mkdir -p "$STAGE/target/release" "$STAGE/packaging" "$STAGE/assets"
install -Dm755 "$BIN_SRC" "$STAGE/target/release/school-bell"
cp "$ROOT/install.sh" "$ROOT/uninstall.sh" "$STAGE/"
cp "$ROOT/packaging/school-bell.desktop" "$ROOT/packaging/school-bell.service" "$STAGE/packaging/"
cp -r "$ROOT/assets/audio" "$ROOT/assets/icons" "$STAGE/assets/"
cp "$ROOT/README.md" "$STAGE/"
tar -czf "$OUT_DIR/school-bell-$VERSION-linux-x86_64.tar.gz" -C "$STAGE_ROOT" "school-bell-$VERSION"
echo "  $OUT_DIR/school-bell-$VERSION-linux-x86_64.tar.gz"

# --- .deb (cargo-deb, writer murni Rust — tidak butuh dpkg)
pasang_tool cargo-deb
echo "Membuat .deb ..."
(cd "$ROOT" && cargo deb --no-build --output "$OUT_DIR")

# --- .rpm (cargo-generate-rpm, writer murni Rust — tidak butuh rpmbuild)
pasang_tool cargo-generate-rpm
echo "Membuat .rpm ..."
(cd "$ROOT" && cargo generate-rpm --output "$OUT_DIR")

echo
echo "Selesai. Artefak di $OUT_DIR:"
ls -lh "$OUT_DIR"
