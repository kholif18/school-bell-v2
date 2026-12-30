# 🔔 School Bell Automation v2 (Rust)

![Version](https://img.shields.io/badge/version-2.0.0-blue)
![Platform](https://img.shields.io/badge/platform-GNU%2FLinux-green)
![License](https://img.shields.io/badge/license-MIT-orange)

Aplikasi **bel sekolah otomatis** untuk sekolah umum di PC **GNU/Linux** —
ditulis ulang total dalam **Rust (1 binary)**, pengganti versi Python/PyQt6
([`kholif18/school-bell`](https://github.com/kholif18/school-bell)).

> **Syarat utama:** aplikasi **jalan otomatis saat PC dinyalakan** (setelah
> login) dan **bisa dimatikan dari menu Pengaturan → "Jalankan otomatis saat
> PC dinyalakan"**.

![Dashboard web School Bell](docs/dashboard-web.png)

Aplikasi desktop (GUI):

![Aplikasi desktop School Bell — tab Schedules](docs/gui-desktop.png)

## Fitur v2.0

- 🔔 Bel otomatis sesuai jadwal (dari DB, langsung berlaku tanpa reload)
- 📂 Banyak **profil jadwal** (mis. Reguler, Jumat pendek, Libur) — satu aktif
- 🖥️ GUI desktop native (egui): **menu utama Jadwal** — sub-tab Hari Ini (tabel bel hari ini + Bunyikan Sekarang) & Kelola Jadwal; baris berbunyi/berikutnya tersorot, Riwayat, Pengaturan
- 🌐 **Web dashboard** di port `:5000` (buka dari HP satu jaringan) — tanpa build frontend
- 🎵 Audio MP3/WAV/OGG (bawaan + file per jadwal / bel manual), volume 0–100%
- 🔊 Test bel manual + stop bel, riwayat lengkap (`SUCCESS`/`FAILED`/`MANUAL`)
- 🌗 Tema **Glass ala macOS** (permukaan kaca translusen seperti `.glass` di Ravaa-Drive; gelap & terang), zona waktu (default `Asia/Jakarta`)
- 🚀 **Autostart XDG** (`~/.config/autostart/`) — per-user, tanpa sudo/systemd sistem
- 💾 Backup database sekali klik; SQLite ter-bundle (tanpa Python/Node/sqlite3 sistem)

## Cara menjalankan (dev)

```bash
cargo run                    # GUI desktop
# web dashboard: http://localhost:5000
```

Data otomatis dibuat di `~/.config/school-bell/` (config) dan
`~/.local/share/school-bell/` (database). DB baru langsung berisi profil
*Reguler (Senin–Jumat)* + 3 jadwal contoh (07:00, 09:30, 12:00) — silakan
ubah/hapus dari tab **Jadwal**.

Mode terisolasi (test/demo tanpa menyentuh data asli):

```bash
SCHOOL_BELL_HOME=/tmp/school-bell-demo cargo run
```

## Download

Paket jadi tersedia di halaman **Releases** repo ini:

| File | Untuk pengguna |
|---|---|
| `SchoolBell-2.0.0-x86_64.AppImage` | semua distro — jalan langsung tanpa install |
| `school-bell_2.0.0-1_amd64.deb` | Debian/Ubuntu (`sudo apt install`) |
| `school-bell-2.0.0-1.x86_64.rpm` | Fedora/RHEL (`sudo dnf install`) |
| `school-bell-2.0.0-linux-x86_64.tar.gz` | extract, lalu `./install.sh --skip-build` |

Panduan lengkap tiap cara, update, uninstall, dan kendala umum:
**[INSTALL.md](INSTALL.md)**.

Audio bel lengkap 2026 (semua varian nada):
<https://drive.ravaa.my.id/s/6cf0e9eea733155b6b49688cfeba4ca5>

## Install di PC sekolah (per-user, tanpa sudo)

```bash
cargo build --release
./install.sh       # pasang ke ~/.local/bin + aset + launcher menu
school-bell                  # jalankan sekali → autostart langsung aktif
```

Setelah login berikutnya aplikasi muncul sendiri dan bel siap berbunyi.
Untuk mematikan: buka aplikasi → **Pengaturan** → hilangkan centang
**“Jalankan otomatis saat PC dinyalakan”**. (Ini berbeda dengan tombol
*Mulai/Berhentikan Sistem Bel* di Dashboard yang hanya menyalakan/mematikan
bunyi bel selama aplikasi terbuka.)

Hapus program: `./uninstall.sh` (data & jadwal Anda tidak ikut terhapus).

## Mengambil data dari versi Python (v1)

Skema database v2 **sama** dengan v1. Salin file lama, aplikasi tertutup:

```bash
cp /path/school-bell-v1/db/school_bell.db ~/.local/share/school-bell/school_bell.db
cp /path/school-bell-v1/config.json        ~/.config/school-bell/config.json  # opsional
```

## Teknologi

| | v2 (Rust) | v1 (Python, lama) |
|---|---|---|
| GUI | egui/eframe 0.29 | PyQt6 |
| DB | SQLite via rusqlite (bundled, WAL) | SQLite via SQLAlchemy |
| Audio | rodio (ALSA/PipeWire) | pygame |
| Jadwal | thread tick 500 ms baca DB | APScheduler |
| Web | Axum `:5000`, 1 file HTML statis | Flask + SocketIO |
| Autostart | `~/.config/autostart/*.desktop` | `.desktop` + systemd service |

## Struktur project

```
src/          state, config, db, scheduler, audio, autostart, ui/ (egui), web/ (Axum)
assets/       audio/default_bell.wav, ikon
install.sh    installer per-user (root proyek: clone -> ./install.sh)
uninstall.sh  hapus program, data user disimpan
packaging/    template .desktop + systemd --user, build-appimage.sh, build-packages.sh
INSTALL.md    panduan install untuk pengguna akhir
docs/         screenshot dashboard
tests/        smoke test DB, autostart, web (tanpa display)
.opencode/    agent/AGENTS.md + skills untuk AI coding agent
```

Panduan pengembangan (untuk manusia & AI agent): **[`.opencode/agent/AGENTS.md`](.opencode/agent/AGENTS.md)**
dan skill di `.opencode/skills/`.

## Batasan v2.0 yang disadari

- Layar kecil (monitor 14" 1366×768) didukung: navigasi otomatis pindah ke bawah bila lebar jendela <1150px.
- Bel yang terlewat saat PC mati/tidur tidak dikejar (tidak bunyi susulan).
- Menutup window = aplikasi sembunyi ke tray; keluar penuh lewat menu tray (ikon di bilah sistem).
- Restore backup & update checker belum ada (baru tombol Backup).
- Fokus GNU/Linux; Windows di luar scope v2.0.
- Web dashboard tanpa login — hanya untuk LAN terpercaya, jangan ekspos ke internet.

## Lisensi

MIT — lihat repo asal. Dikembangkan oleh Ravaa Creative.
