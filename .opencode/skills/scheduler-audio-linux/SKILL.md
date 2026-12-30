---
name: scheduler-audio-linux
description: Mesin bel di GNU/Linux — tick scheduler, anti dobel bunyi, timezone, thread audio rodio/PipeWire, dan autostart XDG .desktop (bukan systemd sistem). Use saat bel tidak berbunyi/terlambat/dobel, autostart tidak jalan, audio error, atau timezone salah. Triggers pada "bel tidak bunyi", "terlambat", "dobel", "autostart", "pipewire", "pulseaudio", "timezone", "session".
---

# Scheduler, Audio & Autostart — GNU/Linux

## Alur bel (urut)

```
tick 500ms (thread scheduler)
  → config.scheduler_running? tidak → skip (next_bell=None)
  → now = Local::now() di zona config.timezone (default Asia/Jakarta)
  → profil aktif + jadwalnya dari DB (tiap tick, tanpa cache)
  → ada jadwal is_due_on(hari ini, "HH:MM") & belum fired menit ini?
  → AppState::ring_schedule: resolve audio (file jadwal → default),
    audio.play (channel), catat riwayat SUCCESS/FAILED
  → next_bell_after() memperbarui Dashboard tiap tick
```

- Anti-dobel: kunci `"{schedule_id}:{tanggal}:{HH:MM}"` di `HashSet` thread
  (dibersihkan saat tanggal berganti). Tick 500 ms + dedup ini lebih tahan
  lonjakan jam daripada menunggu tepat `:00`.
- Keterlambatan normal ≤ 0,5 detik. **Misfire v2.0**: bel terlewat karena PC
  mati/sleep **tidak dikejar** (tidak ada model "bunyi susulan"). Mendiskusikan
  fitur catch-up = keputusan produk baru, bukan fix diam-diam.
- `next_bell_after` adalah fungsi murni di `scheduler.rs` — semua perubahan
  logika "kapan bel berikutnya" harus ditest di `tests/repo_smoke.rs`
  (`bel_berikutnya_dan_due`) dengan `DateTime<Tz>` eksplisit.

## Audio (rodio di thread khusus)

- Thread pemilik `OutputStream` (ALSA/PipeWire via cpal). GUI/web/scheduler
  hanya mengirim `AudioCommand` lewat channel — sink dibuat ulang tiap
  `Play` (sink lama di-`stop()`), `SetVolume` diterapkan ke sink aktif.
- Tidak ada perangkat output → thread log error lalu tetap mengonsumsi
  perintah (tidak panic, tidak hang). Riwayat tetap `FAILED` karena cek
  `audio_file_readable` terjadi sebelum kirim perintah di `state.rs`.
- Format: MP3/WAV/OGG (symphonia). File wajib terbaca sebelum dicatat SUCCESS.

## Autostart — keputusan arsitektur terpenting

Mekanisme: file `~/.config/autostart/school-bell.desktop` (standar XDG yang
dibaca GNOME/KDE/Xfce/Cinnamon/dll). Isi dirender `autostart::render_desktop_entry`:

```ini
[Desktop Entry]
Type=Application
Name=School Bell Automation
Exec="<path absolut binary saat ini>"
Icon=<ikon bila ditemukan>        # opsional
Terminal=false
X-GNOME-Autostart-enabled=true
```

- **Bukan systemd system service** (v1 punya): service sistem jalan sebelum
  login, sedangkan PipeWire/PulseAudio sesi user baru ada *setelah* login →
  bel tidak berbunyi. Template `packaging/school-bell.service` adalah
  `systemd --user` sebagai alternatif sadar, bukan default.
- Titik kontrol tunggal: checkbox Pengaturan (dan POST `/api/settings` web)
  → `config.autostart` → `autostart::sync_from_config(enabled, current_exe, icon)`.
  `main.rs` memanggil sync yang sama saat start agar `Exec=` tidak basi
  setelah binary dipindah (`install.sh`).
- Folder bisa dioverride `XDG_CONFIG_HOME`; test memakai folder tmp
  (`enable_in/is_enabled_in/disable_in`) — jangan test ke folder asli user.
- Debug guru: Pengaturan menampilkan status ADA/TIDAK ADA + path file.
  Bila file ada tapi aplikasi tidak muncul: cek `Exec=` menunjuk binary
  yang masih ada, dan DE memang membaca `~/.config/autostart`
  (di luar desktop environment standar, bidirectional tidak dijamin).

## Timezone

Bel mengikuti `config.timezone`, bukan semata jam sistem. Ubah dari
Pengaturan (divalidasi `chrono_tz`; contoh: `Asia/Jakarta`, `Asia/Makassar`,
`Asia/Jayapura`). Ingatkan guru: jam PC juga harus benar — aplikasi tidak
memperbaiki jam sistem (butuh privileged service, di luar scope).

## Checklist debug "bel tidak bunyi"

1. Dashboard: status `BEL AKTIF`? (scheduler_running)
2. Profil aktif benar & jadwal pada hari itu aktif (tab Jadwal)?
3. Riwayat: tercatat `FAILED`? → file audio tidak terbaca (path di catatan error).
4. Test Bel Manual di Dashboard bunyi? Tidak → masalah perangkat/session audio
   (PipeWire jalan? volume OS? user yang sama dengan sesi login?).
5. Autostart: file `~/.config/autostart/school-bell.desktop` ada & `Exec=` valid?
6. Jalankan dari terminal dengan `RUST_LOG=debug` dan lihat log scheduler/audio.
