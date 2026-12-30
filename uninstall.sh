#!/usr/bin/env bash
# Hapus program School Bell v2 dari akun user ini.
#
# Data user SENGAJA tidak dihapus (config, database, jadwal,
# riwayat, audio user, backup) supaya bisa dipasang lagi tanpa
# kehilangan jadwal. Bersihkan total bila memang diinginkan:
#   rm -rf ~/.config/school-bell ~/.local/share/school-bell
set -euo pipefail

DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
CONFIG_HOME="${XDG_CONFIG_HOME:-$HOME/.config}"

rm -f "$HOME/.local/bin/school-bell"
rm -f "$DATA_HOME/applications/school-bell.desktop"
rm -f "$CONFIG_HOME/autostart/school-bell.desktop"

# Unit systemd --user hanya bila pernah dipasang manual.
UNIT="$CONFIG_HOME/systemd/user/school-bell.service"
if [ -f "$UNIT" ]; then
    rm -f "$UNIT"
    systemctl --user daemon-reload >/dev/null 2>&1 || true
fi

# Aset program di bawah data dir (bukan data user):
rm -rf "$DATA_HOME/school-bell/assets"

echo "Program dihapus. Data user tetap di:"
echo "  $CONFIG_HOME/school-bell/  dan  $DATA_HOME/school-bell/"
echo "Hapus manual kedua folder itu bila ingin bersih total."
