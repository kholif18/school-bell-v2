---
name: testing-quality
description: Quality gate dan testing School Bell v2 Rust — cargo fmt/clippy/test, pola smoke test (DB tmp, autostart tmp, web oneshot), larangan menyentuh data user asli, dan checklist verifikasi GUI manual. Use saat test merah, menambah test, atau sebelum bilang selesai. Triggers pada "test", "clippy", "fmt", "verifikasi", "smoke test", "checklist".
---

# Testing & Quality Gate

## Gate wajib (sebelum bilang selesai)

```bash
cargo fmt --check                                   # 0 diff (jalankan `cargo fmt` bila gagal)
cargo clippy --all-targets -- -D warnings          # exit 0, termasuk warnings test
cargo test                                          # 0 failed
cargo build --release                               # bila menyentuh packaging/main; opsional untuk logic murni
```

Jangan menonaktifkan warning per-baris tanpa alasan yang ditulis di komentar
satu baris (contoh sah saat ini: `#[allow(unused_assignments)]` volume audio).

## Suite yang ada

| Suite | Menguji | Butuh display/audio? |
|---|---|---|
| `tests/repo_smoke.rs` | seed DB, satu profil aktif, CRUD jadwal+riwayat, normalisasi jam, tolak jam invalid, `next_bell_after`, due, config default/roundtrip/file parsial v1, `Paths::for_test` | tidak |
| `tests/autostart_smoke.rs` | tulis/baca/hapus `.desktop` di folder tmp | tidak |
| `tests/web_smoke.rs` | `/api/status`, `/api/profiles`, halaman `/` via tower oneshot | tidak (`#![cfg(feature="web")]`) |

## Pola test baru

- **DB tmp unik per proses**: `temp_dir()/school-bell-test-{pid}-{tag}`,
  hapus di awal & akhir test. Salin pola `tmpdir()` di `repo_smoke.rs`.
- **Tidak menyentuh data asli**: jangan `Db::open` path XDG user, jangan
  panggil `autostart::sync_from_config` (pakai varian `*_in(dir, …)`),
  `AppConfig` diisi dari file tmp — bukan `Paths::resolve()` dari env developer.
- **Logika waktu selalu eksplisit**: bangun `DateTime<chrono_tz>` dari
  tanggal/jam literal (`with_ymd_and_hms`) — jangan `Local::now()` di assertion.
- **Web**: router di-`oneshot`, tidak bind port. Tambah endpoint → tambah
  kasus di `web_smoke.rs` (status code + envelope `{ok,data}`, bukan string HTML).
- **Audio**: test tidak memutar suara; cukup jalankan thread (tanpa perangkat
  pun aman) dan uji `audio_file_readable`/resolusi file.

## Verifikasi GUI/manual (tidak bisa oleh `cargo test`)

```bash
SCHOOL_BELL_HOME=/tmp/opencode/school-bell-demo \
XDG_CONFIG_HOME=/tmp/opencode/school-bell-demo/xdg-config cargo run
# → data demo terisolasi; XDG_CONFIG_HOME ikut dipasang agar autostart
#   (yang memakai $XDG_CONFIG_HOME/autostart) TIDAK menyentuh ~/.config asli.
```

Hook env pengujian (dibaca aplikasi, aman untuk demo):

- `SCHOOL_BELL_START_TAB=jadwal|riwayat|log|pengaturan|bantuan` —
  tab awal (default `jadwal`), supaya screenshot bisa langsung ke
  halaman tertentu tanpa klik mouse.
- `SCHOOL_BELL_QRIS` (nilai apa pun) — langsung membuka jendela donasi
  QRIS di tab Help, untuk screenshot tanpa klik tombol Traktir Kopi.
- `SCHOOL_BELL_HOME` + `XDG_CONFIG_HOME` seperti di atas wajib untuk
  setiap instance demo di PC yang punya data asli.

Screenshot jendela di Wayland (KWin) **tanpa merebut fokus** — memakai
`org.kde.KWin.ScreenShot2.CaptureWindow` (jendela boleh tertutup
window lain, tangkapannya dari buffer jendela):

1. KWin script (file baru tiap kali, `qdbus6 org.kde.KWin /Scripting
   loadScript <file>` lalu `.start()`): cari window caption
   `Ravaa Bell`, cetak `internalId` (bukan `windowId` — undefined di
   Wayland).
2. Panggil method lewat python `dbus`: pipe → thread pembaca (wajib —
   PNG > buffer pipe 64 KB deadlock bila dibaca setelah call) →
   `CaptureWindow(internalId, {"include-decoration": true}, UnixFd(w))`
   → hasil mentah RGBA dikonversi PIL → PNG.
3. Contoh skrip ada di `/tmp/antigravity/capture_window.py` (temp,
   tidak masuk repo).

Checklist manual minimum:

- [ ] Dashboard: jam bergerak, bel berikutnya benar, Mulai/Berhenti mengubah status top bar.
- [ ] Test Bel Manual berbunyi; Stop Bel menghentikan.
- [ ] Jadwal: tambah (valid & jam salah), edit baris + Simpan, chips hari, Test per baris, hapus (klik dua kali).
- [ ] Profil: tambah, aktifkan (bel berikutnya berubah), hapus profil aktif (profil lain jadi aktif).
- [ ] Pengaturan: volume slider, tema terang↔gelap, timezone valid/invalid, audio manual.
- [ ] Pengaturan → Suara: Nada Bel Pulang (Pilih…/Tes/Simpan); Schedules → tombol **Bel Pulang** memakai nada itu.
- [ ] Pengaturan → Data dan hari libur: Isi Contoh → Sinkron Sekarang → ringkasan jumlah tanggal muncul; Hapus Data Libur (dua klik) mengosongkan.
- [ ] **Autostart: toggle AKTIF → file ada di `~/.config/autostart/`; toggle NONAKTIF → file hilang.** (Syarat utama aplikasi.)
- [ ] Web: `http://localhost:5000` tampil, data sama dengan GUI, Start/Stop bekerja.
- [ ] Tutup aplikasi saat demo selesai; bersihkan `SCHOOL_BELL_HOME` demo.
