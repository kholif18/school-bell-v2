#!/usr/bin/env bash
# Pasang School Bell v2 untuk satu user, tanpa sudo.
#
# Aman dijalankan ulang (update): binary dan aset program ditimpa,
# data user (config, database, jadwal, riwayat) tidak disentuh.
# Autostart sengaja tidak dibuat di sini — aplikasi yang membuatnya
# dari config.autostart saat pertama kali dijalankan.
#
# Pakai:
#   ./install.sh               build bila perlu, lalu pasang
#   ./install.sh --skip-build  pakai binary di target/release/
set -euo pipefail

SKIP_BUILD=0
for arg in "$@"; do
    case "$arg" in
        --skip-build) SKIP_BUILD=1 ;;
        -h|--help)
            echo "Pakai: ./install.sh [--skip-build]"
            echo "  (tanpa argumen)  build release bila binary belum ada, lalu pasang"
            echo "  --skip-build     pakai target/release/school-bell yang sudah ada"
            exit 0 ;;
        *)
            echo "Opsi tidak dikenal: $arg (coba --help)" >&2
            exit 2 ;;
    esac
done

if [ -z "${HOME:-}" ]; then
    echo "HOME belum terdefinisi — jalankan dari sesi login user." >&2
    exit 1
fi

# Script ini tinggal di root repo, jadi root proyek = folder script.
ROOT="$(cd "$(dirname "$0")" && pwd)"
BIN_SRC="$ROOT/target/release/school-bell"
BIN_DST="$HOME/.local/bin/school-bell"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/school-bell"
APPS_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
TEMPLATE="$ROOT/packaging/school-bell.desktop"

echo "School Bell v2 — install per-user (tanpa sudo)"
echo "  Sumber : $ROOT"
echo "  Tujuan : $BIN_DST"

if [ ! -x "$BIN_SRC" ]; then
    if [ "$SKIP_BUILD" = 1 ]; then
        echo "Binary release tidak ada di target/release/school-bell." >&2
        echo "Jalankan tanpa --skip-build, atau build dulu: cargo build --release" >&2
        exit 1
    fi
    if ! command -v cargo >/dev/null 2>&1; then
        echo "cargo tidak ditemukan. Pasang Rust dulu (https://rustup.rs)," >&2
        echo "lalu jalankan ulang installer ini." >&2
        exit 1
    fi
    echo "Build release — butuh compiler C dan ALSA development:"
    echo "  Debian/Ubuntu : sudo apt install build-essential pkg-config libasound2-dev"
    echo "  Fedora        : sudo dnf install gcc pkgconf-pkg-config alsa-lib-devel"
    (cd "$ROOT" && cargo build --release)
fi

if [ ! -f "$TEMPLATE" ]; then
    echo "Template launcher tidak ditemukan: $TEMPLATE" >&2
    exit 1
fi

mkdir -p "$HOME/.local/bin" "$DATA_DIR/assets" "$APPS_DIR"
install -Dm755 "$BIN_SRC" "$BIN_DST"
echo "Binary terpasang di $BIN_DST"

# Aset program: bel bawaan + ikon. Font sudah tertanam di binary.
cp -r "$ROOT/assets/audio" "$DATA_DIR/assets/"
cp -r "$ROOT/assets/icons" "$DATA_DIR/assets/"

# Launcher menu dari template packaging/school-bell.desktop;
# Exec dan Icon diisi path absolut milik user ini.
sed -e "s|^Exec=.*|Exec=$BIN_DST|" \
    -e "s|^Icon=.*|Icon=$DATA_DIR/assets/icons/schoolbell.png|" \
    "$TEMPLATE" > "$APPS_DIR/school-bell.desktop"
chmod 644 "$APPS_DIR/school-bell.desktop"
command -v update-desktop-database >/dev/null 2>&1 \
    && update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true
echo "Launcher menu dibuat: $APPS_DIR/school-bell.desktop"

case ":$PATH:" in
    *":$HOME/.local/bin:"*) ;;
    *) echo "Catatan: ~/.local/bin belum ada di PATH sesi ini — perintah"
       echo "  school-bell mungkin tidak ketemu sampai PATH diperbarui, mis:"
       echo "  echo 'export PATH=\"\$HOME/.local/bin:\$PATH\"' >> ~/.bashrc" ;;
esac

cat <<EOF

Selesai. Langkah berikutnya:
  1) Jalankan sekali:  school-bell
     (default autostart aktif: aplikasi akan dibuatkan file autostart
      dan jalan otomatis tiap selesai login; matikan kapan saja dari
      Pengaturan aplikasi)
  2) Dari menu aplikasi juga bisa: cari "School Bell".
  3) Web dashboard:     http://localhost:5000 (atau IP LAN PC ini)
  4) Data tersimpan di: ~/.config/school-bell/ dan $DATA_DIR/
  5) Hapus program:     ./uninstall.sh (data user disimpan)
EOF
