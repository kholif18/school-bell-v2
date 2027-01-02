---
name: packaging-linux
description: Build rilis, instalasi user (tanpa sudo), file .desktop & systemd --user, uninstall, dan roadmap packaging School Bell v2 untuk PC sekolah GNU/Linux. Use saat menyiapkan rilis, install di PC baru, atau mengubah install.sh. Triggers pada "build release", "install", "uninstall", ".desktop", "systemd", "AppImage", "PC sekolah".
---

# Packaging — GNU/Linux (PC Sekolah)

Target: satu binary + folder aset, terpasang **per-user tanpa sudo**
(PC sekolah sering tanpa akses root untuk guru). Data & program terpisah:

| | Lokasi |
|---|---|
| Binary | `~/.local/bin/school-bell` |
| Aset program (audio bawaan, ikon) | datadir aplikasi `assets/` (lihat `install.sh`) |
| Launcher menu | `~/.local/share/applications/school-bell.desktop` |
| Autostart | `~/.config/autostart/school-bell.desktop` (dibuat aplikasi sendiri dari Pengaturan) |
| Data user | `~/.config/school-bell/` (config) + `~/.local/share/school-bell/` (DB, audio user, backups) |

## Build & install / uninstall

```bash
cargo build --release                       # butuh: cc (rusqlite bundled), pkg-config alsa
./install.sh                      # build bila binary belum ada, lalu pasang ke ~/.local
./install.sh --skip-build         # pakai binary release yang sudah ada
school-bell                                 # jalankan sekali: config default autostart=true → file autostart dibuat
./uninstall.sh                    # hapus program+launcher+autostart; DATA USER TIDAK dihapus
```

`install.sh` harus tetap idempoten (aman dijalankan ulang untuk update):
timpa binary/aset, perbarui launcher, **jangan** menyentuh config/DB user
dan jangan memaksa autostart — biarkan sinkronisasi di aplikasi
(`config.autostart` adalah sumber kebenaran).

## File packaging

- `packaging/school-bell.desktop` — template launcher (Exec generik; `install.sh`
  mengisinya dengan path absolut user). Ikon dari `assets/icons/schoolbell.png`.
- `packaging/school-bell.service` — template **`systemd --user`** (bukan sistem):
  `WantedBy=default.target`, `ExecStart=%h/.local/bin/school-bell`.
  Alternatif autostart untuk DE nonstandar; memperlakukannya default akan
  melanggar keputusan di skill `scheduler-audio-linux`.
- Dependensi runtime target sekolah: desktop environment yang membaca
  `~/.config/autostart`, PipeWire/PulseAudio sesi user, ALSA (`libasound`).
  Binary `bundled` SQLite — tidak butuh sqlite3 sistem / Python / Node sama sekali.

## Roadmap packaging (belum dikerjakan — jangan klaim sudah ada)

- AppImage: sudah ada — `./packaging/build-appimage.sh` menghasilkan
  `dist/SchoolBell-<versi>-x86_64.AppImage` (linuxdeploy + appimagetool
  diunduh otomatis ke cache bila belum ada; aset di
  `usr/share/school-bell/assets`). Paket `.deb`/`.rpm`/`.tar.gz` juga
  sudah ada (`packaging/build-packages.sh` → `dist/`, metadata di
  `Cargo.toml`). Arch-AUR: belum.
- Update checker sudah ada (tab Bantuan → Pembaruan, GitHub Releases).
- Windows: belum siap — tray `ksni`/autostart XDG masih Linux; lihat `packaging/build-windows.md`. Jangan klaim `.exe/.msi` sebelum terverifikasi di Windows.

## Checklist rilis ke PC sekolah

- [ ] `cargo test` hijau dari tree bersih (`git status` hanya file yang diminta).
- [ ] Binary release jalan dari terminal dengan `SCHOOL_BELL_HOME` tmp (tidak merusak data).
- [ ] `install.sh` di akun user bersih → `school-bell` muncul di menu, autostart aktif setelah run pertama.
- [ ] Test bel terjadwal dalam 2 menit (buat jadwal 1 menit dari sekarang) + riwayat tercatat.
- [ ] Toggle autostart NONAKTIF dari Pengaturan → reboot/login ulang → aplikasi tidak muncul.
