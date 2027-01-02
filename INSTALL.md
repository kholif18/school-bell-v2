# Instalasi School Bell v2.1

Ada lima cara memasang. Semuanya menghasilkan aplikasi yang sama;
data user (config, database, jadwal, riwayat) selalu tersimpan di
`~/.config/school-bell/` dan `~/.local/share/school-bell/`, terpisah
dari program — ganti cara pasang kapan pun tanpa kehilangan data.

## 1. AppImage (paling mudah, tanpa install)

```bash
chmod +x SchoolBell-2.1.0-x86_64.AppImage
./SchoolBell-2.1.0-x86_64.AppImage
```

Tidak perlu root dan tidak mengubah sistem. Catatan: autostart
saat login belum andal dari AppImage (path programnya mount
sementara) — bila butuh autostart, pakai cara 2–5.

## 2. Paket .deb (Debian/Ubuntu)

```bash
sudo apt install ./school-bell_2.1.0-1_amd64.deb
school-bell
```

Program terpasang di `/usr/bin`; data tetap per-user di home.

## 3. Paket .rpm (Fedora/RHEL)

```bash
sudo dnf install ./school-bell_2.1.0-1.x86_64.rpm
school-bell
```

## 4. Tarball portable (.tar.gz)

```bash
tar -xzf school-bell-2.1.0-linux-x86_64.tar.gz
cd school-bell-2.1.0
./install.sh --skip-build    # pasang per-user ke ~/.local, tanpa sudo
school-bell
```

## 5. Dari source (clone repo)

Butuh Rust, compiler C, dan ALSA development:

```bash
# Debian/Ubuntu: sudo apt install build-essential pkg-config libasound2-dev
# Fedora:        sudo dnf install gcc pkgconf-pkg-config alsa-lib-devel
cargo build --release
./install.sh
school-bell
```

## Setelah terpasang

- Jalankan sekali: `school-bell`. Autostart (jalan otomatis tiap
  selesai login) **aktif secara default** dan filenya dibuat aplikasi
  sendiri. Matikan dari Pengaturan aplikasi →
  "Jalankan otomatis saat PC dinyalakan".
- Menutup window = sembunyi ke tray (bel tetap jalan). Keluar penuh
  lewat menu tray → **Keluar**.
- Web dashboard: aktifkan dari Pengaturan bila perlu, lalu buka
  `http://localhost:5000` (atau IP LAN PC ini) dari browser/HP.
  Web **tanpa login** — hanya untuk jaringan terpercaya, jangan
  ekspos ke internet.

## Audio bel lengkap 2026

Paket di atas hanya membawa bel bawaan default. Koleksi lengkap
semua varian nada ada di:
<https://drive.ravaa.my.id/s/6cf0e9eea733155b6b49688cfeba4ca5>

## Update & uninstall

### Lewat aplikasi

Buka tab **Bantuan → Pembaruan**. Aplikasi memeriksa rilis stabil
terbaru di GitHub; bila versi baru tersedia, tombolnya berubah
menjadi **Pasang Pembaruan** dan statusnya tampil di samping
tombol. Bila sudah terbaru, statusnya tertulis di samping tombol
yang sama.

- Paket portable (`.tar.gz`/AppImage): unduhan diverifikasi dengan
  `SHA256SUMS`, lalu diekstrak/diganti dari dalam aplikasi.
  Mulai ulang aplikasi sesudahnya untuk memakai versi baru.
- Paket sistem (`.deb`/`.rpm`): aplikasi hanya mengunduh dan
  memverifikasi paketnya, lalu menampilkan perintah `apt`/`dnf`.
  Pemasangan sistem tetap dilakukan lewat terminal agar tidak
  meminta hak akses diam-diam dari GUI.

### Manual

- Per-user (`install.sh`/tarball): jalankan `./install.sh` lagi
  untuk update; hapus dengan `./uninstall.sh`.
- Paket sistem: `sudo apt upgrade school-bell` /
  `sudo dnf upgrade school-bell`; hapus dengan
  `sudo apt remove school-bell` / `sudo dnf remove school-bell`.
- Uninstall tidak menghapus data user di home. Bersihkan total
  bila diinginkan:
  `rm -rf ~/.config/school-bell ~/.local/share/school-bell`

## Kendala umum

- **AppImage tidak bisa jalan:** `chmod +x` dulu. Di sistem tanpa
  FUSE, jalankan dengan `--appimage-extract-and-run`.
- **Bel tidak berbunyi:** audio mengikuti sesi desktop yang login
  (PipeWire/PulseAudio). Jalankan aplikasi dari sesi GUI, bukan
  terminal SSH polos; cek volume di Pengaturan.
- **Port 5000 sudah dipakai:** web dashboard gagal bind dengan
  aman (aplikasi tetap jalan); ubah port di Pengaturan.
