---
name: school-bell-rs
description: Guide utama mengembangkan School Bell v2 Rust (egui + SQLite + rodio + Axum, GNU/Linux). Use saat menulis/mengubah kode apa pun, menambah fitur, atau bingung file harus di mana. Triggers pada "school bell", "bel sekolah", "tambah fitur", "jadwal", "profil", "tambah halaman", "tambah endpoint".
---

# School Bell Rust — Development Guide

## Sebelum mulai

1. Baca `.opencode/agent/AGENTS.md` — panduan otoritatif.
2. Skill terkait sesuai tugas: `ui-ux` (alur), `frontend-design` (tampilan),
   `backend` (state/thread/API), `database-sqlite` (data),
   `scheduler-audio-linux` (bel/autostart), `testing-quality`, `packaging-linux`.
3. Akhiri tiap perubahan dengan `cargo fmt --check` + clippy `-D warnings` + `cargo test`.

## Peta cepat keinginan umum

| Ingin… | Ke mana |
|---|---|
| Field config baru | `AppConfig` di `src/config.rs` (`#[serde(default)]`!) → UI di Pengaturan → test roundtrip di `tests/repo_smoke.rs` |
| Tabel/kolom/query baru | `SCHEMA` + method di `src/db.rs`, model di `src/models.rs` (skill `database-sqlite`) |
| Jadwal/profil baru berlaku | tidak perlu reload — scheduler membaca DB tiap tick (`src/scheduler.rs`) |
| Bunyikan bel dari kode | `AppState::ring_schedule` (jadwal) / `ring_manual` (tombol) di `src/state.rs`; audio selalu via channel `AudioHandle` |
| Hitung bel berikutnya | fungsi murni `scheduler::next_bell_after(schedules, now)` — test di `repo_smoke` |
| Endpoint web baru | handler di `src/web/api.rs` + route di `router()` (skill `backend`) → test oneshot di `web_smoke.rs` |
| Tab/halaman GUI baru | `Tab` di `src/ui/app.rs` + fungsi `ui_*` + tombol di top bar |
| Toggle autostart | `autostart::sync_from_config(enabled, exec, icon)` — dipanggil dari Pengaturan **dan** `main.rs` saat start. Jangan buat jalur lain |
| Path/debug data user | Pengaturan → Data & Backup menampilkan path DB/config; `SCHOOL_BELL_HOME` untuk dev |

## Pola standar

```rust
// Setting baru dari UI (otomatis clamp + save + tidak panic):
state.config.update(|c| c.volume = v.min(100));
state.audio.set_volume(v); // efek samping setelah update bila perlu

// Catat riwayat bel (JANGAN insert langsung dari ui/web):
state.db.log_history(&NewHistory { schedule_id: Some(s.id), /* … */ status: "SUCCESS".into(), .. })?;
```

## Keputusan yang sudah final (jangan dilanggar diam-diam)

- 1 binary, GNU/Linux dulu. GUI egui (bukan Tauri/framework web desktop).
- Autostart = XDG `.desktop` user (bukan systemd system service).
- Web = 1 HTML statis tanpa build step (bukan React/Vite) — PC sekolah lemah.
- Scheduler baca-DB-tiap-tick (bukan job cache ala APScheduler).
- DB SQLite ter-bundle, skema kompatibel v1.
