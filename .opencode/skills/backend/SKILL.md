---
name: backend
description: Backend School Bell v2 Rust — AppState bersama, thread scheduler & audio, config JSON, dan REST API Axum. Use saat menambah service/thread/endpoint, mengubah alur bel, atau memperbaiki bug "bel tidak berbunyi / setting tidak tersimpan". Triggers pada "backend", "state", "thread", "API", "endpoint", "ring_manual", "config", "scheduler".
---

# Backend — State, Thread, API

## Peta file

| File | Isi |
|---|---|
| `src/state.rs` | `AppState` (`Arc`): `paths`, `config: SharedConfig`, `db: Arc<Db>`, `audio: AudioHandle`, `runtime: Mutex<RuntimeState>` (next_bell, last_rung, audio_error) |
| `src/config.rs` | `AppConfig` + `SharedConfig::{get,update}` (update = clamp + save otomatis) |
| `src/scheduler.rs` | thread tick 500 ms, `next_bell_after(schedules, now, holidays)` murni + `holiday_dates()` |
| `src/holiday.rs` | sinkron kalender libur `.ics`: `fetch()` (ureq blocking, dipanggil thread terpisah) + `parse_ics()` + `EXAMPLE_ICS_URL` |
| `src/audio.rs` | thread rodio pemilik `OutputStream`; channel `AudioCommand::{Play,Stop,SetVolume}` |
| `src/web/api.rs` | handler REST; `src/web/server.rs` spawn Tokio |
| `src/main.rs` | rakitan startup (urutan: log → paths → state → autostart sync → scheduler → web → GUI) |

## Aturan thread & state

1. **Hanya 3 thread latar tetap**: scheduler, audio, web (Tokio). GUI di main thread.
   Komunikasi: scheduler/web/GUI → audio lewat channel; semua → DB/config
   lewat `AppState`. Jangan membuat thread baru tanpa alasan terbukti —
   pengecualian: thread sinkron libur `.ics` (satu kali klik, unduh
   `ureq` selesai lalu mati; hasilnya lewat `mpsc` ke GUI).
2. **Scheduler membaca DB setiap tick** — jangan cache daftar jadwal.
   `scheduler_running=false` → tick hanya memperbarui status (next_bell=None).
   Tanggal di tabel `holidays` (sinkron kalender) dilewati: tidak ada
   bel terjadwal, `next_bell_after` melompat ke hari kerja berikutnya.
3. **Audio tidak pernah dipanggil sinkron dari GUI/web.** Selalu
   `audio.play/stop/set_volume` (non-blocking). File tidak terbaca →
   scheduler mencatat riwayat `FAILED` (cek `audio_file_readable` di `state.rs`).
4. `RuntimeState` hanya untuk *tampilan* (bel berikutnya, terakhir bunyi,
   error audio terakhir). Kebenaran permanen = DB + config.json. Jangan
   menjadikan runtime satu-satunya penyimpan setting.
5. Lock order: DB (`Mutex<Connection>`) dan config (`Mutex<AppConfig>`)
   terpisah; jangan tahan lock config saat query DB panjang.

## Menambah endpoint API (checklist)

1. Handler di `src/web/api.rs`: `State<Arc<AppState>>`, body `Json<T>` bila perlu,
   kembalikan `ok(json!(…))` atau `err(StatusCode, msg)` — format tetap
   `{ "ok": true, "data": … }` / `{ "ok": false, "error": "…" }` (warisan v1).
2. Daftarkan route di `router()` (`get/post/delete`), path `/api/…`.
3. Mutasi yang punya efek samping wajib lewat jalur yang sama dengan GUI:
   autostart → `autostart::sync_from_config`; volume → `audio.set_volume`;
   bel manual → `state.ring_manual`.
4. Tambah/ubah test oneshot di `tests/web_smoke.rs`.
5. Bila endpoint baru mengubah konsep yang tampil di GUI, perbarui
   `src/web/index.html` dan baca skill `frontend-design`.

## Menambah field config

`AppConfig` + `#[serde(default = …)]` pada field baru (file lama harus tetap
terbaca) → clamp di `clamped()` bila perlu → UI Pengaturan → efek samping
setelah `config.update(...)` → test roundtrip di `tests/repo_smoke.rs`
(`config_default_…`). Default `autostart=true`, `scheduler_running=true`,
`web_enabled=true`, `timezone="Asia/Jakarta"`, `volume=80`, `web_port=5000`
— mengubah default ini adalah keputusan produk, diskusikan dengan user.

## Error handling

- Fungsi yang bisa gagal: `anyhow::Result` + konteks Indonesia
  (`.with_context(|| format!("… {}", path.display()))`).
- Thread latar: log `tracing::error!` lalu lanjut hidup (scheduler/audio/web
  mati = bel mati total). Hanya startup fatal di `main.rs` yang `exit(1)`.
- Web: semua error handler jadi JSON error, jangan panic/`unwrap` di handler.
