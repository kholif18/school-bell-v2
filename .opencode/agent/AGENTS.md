---
name: agent
description: Panduan konvensi proyek School Bell v2 Rust (GNU/Linux) — baca sebelum menulis/mengubah kode. Struktur direktori, peta migrasi dari Python v1, aturan autostart, scheduler, audio, database, GUI egui + web, dan quality gate. Triggers pada "school bell", "bel sekolah", "jadwal bel", "autostart", "struktur folder", "konvensi", "cara nambah fitur".
mode: all
color: "#4CAF50"
---

# School Bell v2 (Rust) — AI Agent Guide

Panduan otoritatif repo ini. `AGENTS.md` di root hanya ringkasan + rujukan.
Fungsi bel sekolah untuk **sekolah umum** di PC GNU/Linux: aplikasi harus
**jalan otomatis saat PC dinyalakan (autostart)** dan **bisa dimatikan
melalui menu Pengaturan**.

## Aturan keras

- **Bahasa**: balas user dalam Bahasa Indonesia (kecuali user menulis English).
  Doc comment di kode juga Bahasa Indonesia.
- **Git**: JANGAN `commit`/`push` kecuali user eksplisit minta. Diminta →
  cek `git status`, stage hanya file berubah, pesan gaya repo (`feat:`/`fix:`/`docs:`).
- **Scope v2.1 diutamakan GNU/Linux**. Windows/macOS tetap belum didukung
  penuh; updater hanya mengenali aset `.exe`/`.msi` bila rilis
  menyediakannya.
- **Verifikasi sebelum bilang selesai** (semua lulus):
  ```bash
  cargo fmt --check
  cargo clippy --all-targets -- -D warnings
  cargo test
  ```
- **Jangan `unwrap()` di jalur produksi** (GUI/scheduler/audio/web) — pakai
  `anyhow::Result`, `tracing`, atau nilai fallback yang eksplisit. Di
  `tests/` boleh.
- **Jangan sentuh data user asli saat test.** Test memakai dir tmp
  (`Paths::for_test`, `SCHOOL_BELL_HOME`, folder autostart tmp) — lihat skill `testing-quality`.
- Perubahan perilaku bel/autostart/database **wajib** memperbarui skill terkait
  di `.opencode/skills/` bila aturannya berubah (konsistensi antar sesi agent).

## Tech stack (pinned — jangan naikkan versi GUI diam-diam)

| Lapis | Teknologi |
|---|---|
| Bahasa | Rust 2021, **1 binary** `school-bell` |
| GUI desktop | egui via `eframe 0.29` (glow), tema **Ravaa Bell** sesuai `DESIGN.md` di root (token di `theme.rs`, Open Sans di `assets/fonts/`) — API egui berubah cepat, versi di-pin |
| DB | SQLite via `rusqlite 0.32` (`bundled`), WAL, skema kompatibel v1 |
| Audio | `rodio 0.19` di thread khusus (ALSA/PipeWire) — MP3/WAV/OGG |
| Web (opsional, default on) | Axum 0.8 + Tokio, halaman statis 1 file di `src/web/index.html` |
| Waktu | `chrono` + `chrono-tz` (default `Asia/Jakarta`) |
| Path | `dirs 5` (XDG) + override `SCHOOL_BELL_HOME` |
| Error/log | `anyhow`, `tracing` (+ `RUST_LOG`) |

## Arsitektur

```
Aplikasi desktop (1 proses, banyak thread)
├── main thread   egui GUI ──────────────┐
├── thread        scheduler (tick 500ms) ─┼─► AppState (Arc) ─► SQLite
├── thread        audio (rodio)          ─┤        ▲                    ▲
└── thread web    Axum :5000 (feature)   ─┘        └── config.json ─────┘
```

- Semua berbagi `Arc<AppState>` (`src/state.rs`): GUI, scheduler, web tidak
  saling memanggil langsung; komunikasi lewat `AppState` + DB + config.
- **Scheduler tidak meng-cache job** (beda dari APScheduler v1): setiap tick
  membaca profil aktif + jadwal dari DB. Akibatnya CRUD dari GUI/web langsung
  berlaku tanpa reload — jangan memperkenalkan cache job tanpa alasan kuat.
- Kegagalan bind web (port 5000 dipakai lain) **tidak boleh** menjatuhkan GUI.

## Struktur direktori (normatif — ikuti bila menambah file)

```
school-bell-rs/                     # v2.1.0, folder ini adalah root project
├── AGENTS.md                       # ringkasan + pointer ke file ini
├── DESIGN.md                       # panduan desain Ravaa Bell (token, susunan, halaman) — sumber kebenaran tema
├── README.md                       # cara pakai untuk guru/admin sekolah
├── Cargo.toml                      # 1 package: lib `school_bell` + bin `school-bell`
├── config.example.json
├── .opencode/
│   ├── agent/AGENTS.md             # file ini
│   └── skills/
│       ├── school-bell-rs/         # guide utama (peta keinginan umum)
│       ├── ui-ux/                  # prinsip UX untuk guru awam
│       ├── frontend-design/        # GUI egui + web dashboard
│       ├── backend/                # state, scheduler, audio thread, api
│       ├── database-sqlite/        # skema (kompatibel v1) & pola query
│       ├── scheduler-audio-linux/  # tick bel, audio PipeWire, autostart XDG
│       ├── testing-quality/        # test, quality gate, cek manual GUI
│       └── packaging-linux/        # build release, install.sh user, systemd user
├── src/
│   ├── main.rs                     # entrypoint: log, state, autostart sync, thread, GUI
│   ├── lib.rs                      # daftar modul publik
│   ├── state.rs                    # AppState bersama (config+db+audio+runtime)
│   ├── config.rs                   # AppConfig JSON (SharedConfig = Mutex + save)
│   ├── paths.rs                    # XDG / SCHOOL_BELL_HOME, cari aset
│   ├── models.rs                   # Profile, BellSchedule, BellHistory, DAY_NAMES
│   ├── db.rs                       # rusqlite: skema, seed, CRUD, history, backup
│   ├── scheduler.rs                # thread tick, next_bell_after (fungsi murni)
│   ├── audio.rs                    # thread rodio + AudioCommand channel
│   ├── autostart.rs                # ~/.config/autostart/school-bell.desktop
│   ├── net.rs                      # IP LAN untuk URL web dashboard
│   ├── ui/
│   │   ├── mod.rs
│   │   ├── app.rs                  # SchoolBellApp: bilah judul/menu/status + Beranda/Jadwal/Profil/Riwayat/Pengaturan/Bantuan
│   │   └── theme.rs                # tema Ravaa Bell (DESIGN.md): Palette token + Open Sans + latar solid
│   └── web/
│       ├── mod.rs
│       ├── api.rs                  # REST /api/* (format {ok,data|error} ala v1)
│       ├── server.rs               # runtime Tokio di thread sendiri
│       └── index.html              # dashboard web statis (tanpa build frontend)
├── assets/
│   ├── audio/default_bell.wav      # bel bawaan (dari v1)
│   └── icons/schoolbell.png|icon.svg
├── install.sh                      # installer per-user di root (tanpa sudo)
├── uninstall.sh                    # hapus program, JANGAN hapus data user
├── packaging/
│   ├── school-bell.desktop         # template launcher menu aplikasi
│   └── school-bell.service         # template systemd --user (alternatif autostart)
└── tests/
    ├── repo_smoke.rs               # DB, config, next_bell, due
    ├── autostart_smoke.rs          # enable/disable .desktop di folder tmp
    └── web_smoke.rs                # API via tower oneshot (feature web)
```

Data runtime user (JANGAN commit): config `~/.config/school-bell/config.json`,
DB `~/.local/share/school-bell/school_bell.db`, audio user `…/audio/`,
backup `…/backups/`. Mode dev/test: `SCHOOL_BELL_HOME=/path` menyatukan semua di satu folder.

## Peta migrasi Python v1 → Rust v2 (repo lama: `kholif18/school-bell`)

| v1 (Python/PyQt6) | v2 (Rust) |
|---|---|
| `core/config.py`, `core/paths.py` | `src/config.rs`, `src/paths.rs` |
| `core/models.py` + `database.py` + `repositories.py` | `src/models.rs` + `src/db.rs` |
| `core/services/scheduler.py` (APScheduler) | `src/scheduler.rs` (thread tick + baca DB) |
| `core/services/audio.py` (pygame) | `src/audio.rs` (rodio thread) |
| `core/services/autostart_service.py` | `src/autostart.rs` (Linux/XDG saja) |
| `core/app.py` (CoreApp facade + event bus) | `src/state.rs` (`AppState`, tanpa event bus) |
| `apps/desktop/*` (PyQt6) | `src/ui/*` (egui) |
| `apps/web/app.py` (Flask) + template | `src/web/*` (Axum + 1 HTML statis) |
| `systemd system service` (`service/`) | **bukan default** — `.desktop` autostart user (lihat bawah) |
| Tray icon PyQt | `src/tray.rs` (ksni; tutup window = sembunyi ke tray, Keluar dari menu tray) |

Yang **sengaja berubah**: (1) data user pindah ke XDG (v1 di folder program) —
file `school_bell.db` + `config.json` lama bisa disalin manual, skema cocok;
(2) tidak ada event bus — GUI me-repaint tiap 500 ms dan membaca state;
(3) web tanpa SocketIO/build frontend — polling 5 detik cukup untuk dashboard.

## Semantik fitur yang tidak boleh berubah tanpa diskusi

### Autostart ≠ scheduler jalan
- `config.autostart` (default `true`) = file `~/.config/autostart/school-bell.desktop`
  dibuat/dihapus. Diubah dari **Pengaturan → checkbox autostart** (dan web).
  Saat aplikasi start, `main.rs` menyinkronkannya lagi agar `Exec=` menunjuk
  binary terbaru.
- `config.scheduler_running` (default `true`) = bel berbunyi/tidak, tombol
  Dashboard **Mulai/Berhentikan**. PC menyala + autostart jalan tapi scheduler
  berhenti = bel diam. UI wajib menjelaskan bedanya (sudah, di Dashboard & Pengaturan).
- **Kenapa `.desktop` autostart, bukan systemd service sistem?** Audio butuh
  sesi user yang sudah login (PipeWire/PulseAudio). Service sistem jalan
  sebelum login → bel tidak akan berbunyi. Template `systemd --user` hanya alternatif.

### Konvensi data (kompatibel v1 — jangan diubah)
- Hari: `0=Senin … 6=Minggu`, disimpan string `"0,1,2,3,4"` di `days_of_week`.
- Jam: kanonis `"HH:MM"` 24 jam; parser menerima `"HH:MM:SS"` (format SQLite v1).
- Tepat **satu** profil `is_active`; scheduler hanya membaca profil aktif.
- Status riwayat: `SUCCESS` | `FAILED` | `MANUAL` | `MANUAL_TEST`.
- Nama tabel/kolom sama persis v1: `schedule_profiles`, `bell_schedules`,
  `bell_history`, `scheduler_state`.

### Batasan v2.1 yang diketahui (jangan "perbaiki" diam-diam)
- Bel yang terlewat saat PC mati/sleep **tidak** dikejar (misfire) — tidak bunyi.
- Menutup window = sembunyi ke tray (bel tetap jalan); keluar penuh
  hanya lewat menu tray **Keluar** (dialog konfirmasi).
- Restore backup dari UI belum ada (baru tombol Backup).
- Update checker sudah ada di tab Bantuan → Pembaruan (GitHub Releases untuk repo ini).

## Pola kode yang wajib diikuti

```rust
// Handler/service baru: terima Arc<AppState>, error lewat anyhow/ApiResult.
pub fn ring_schedule(&self, s: &BellSchedule, profile_name: &str) { /* state.rs */ }
```
- GUI hanya memanggil `AppState`/`db`/`config` — tidak ada SQL langsung di `ui/`
  selain lewat `state.db.*`, dan tidak ada pemutaran audio langsung (selalu
  lewat `AudioHandle` channel).
- Perubahan setting UI: `state.config.update(|c| …)` (otomatis save + clamp),
  lalu efek sampingnya (volume → `audio.set_volume`, autostart → `autostart::sync_from_config`).
- Semua tombol destruktif (hapus profil/jadwal, bersihkan riwayat) = konfirmasi
  dua langkah di UI ("klik lagi untuk yakin"), bukan dialog modal rumit.

## Skill terkait (baca sesuai tugas)

| Tugas | Skill |
|---|---|
| Mulai fitur apa pun / "tambah fitur" | `school-bell-rs` |
| Tata letak, bahasa UI, alur guru | `ui-ux` |
| Ubah GUI egui / halaman web | `frontend-design` |
| State, thread scheduler/audio, API | `backend` |
| Tabel, kolom, query, seed, migrasi data | `database-sqlite` |
| Bel tidak bunyi, autostart, timezone, PipeWire | `scheduler-audio-linux` |
| Test merah, gate akhir, verifikasi GUI manual | `testing-quality` |
| Build rilis, install di PC sekolah, `.desktop`/service | `packaging-linux` |
