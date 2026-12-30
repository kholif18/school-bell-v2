---
name: database-sqlite
description: Skema SQLite School Bell v2 yang kompatibel dengan Python v1 — nama tabel/kolom, konvensi hari & jam, seed, WAL, dan cara menambah tabel/kolom. Use saat mengubah skema, query, model, migrasi data v1, atau backup/restore. Triggers pada "database", "sqlite", "tabel", "kolom", "migrasi", "rusqlite", "backup", "seed".
---

# Database SQLite (kompatibel v1)

Sumber kebenaran skema: konstanta `SCHEMA` di `src/db.rs` (mirror
`core/models.py` v1). File DB v1 (`school_bell.db`) bisa disalin ke
`~/.local/share/school-bell/` dan langsung dipakai — **jangan mengganti
nama tabel/kolom** seenaknya.

## Skema saat ini

```sql
schedule_profiles(id, name, description, is_active, color, created_at)
bell_schedules(id, profile_id→profiles ON DELETE CASCADE, name,
               bell_time TIME, duration_minutes INTEGER DEFAULT 40,
               days_of_week, audio_file, is_active,
               created_at, updated_at)
bell_history(id, schedule_id, profile_name, schedule_name, rang_at,
             audio_played, status, error_message)
scheduler_state(id=1, is_running, active_jobs, next_bell, last_started, last_stopped, updated_at)
holidays(date PK "YYYY-MM-DD", name, source, synced_at)
```

Tabel `holidays` diisi sinkron kalender `.ics` (`replace_source_holidays`
mengganti seluruh baris per `source` dalam transaksi) dan dibaca
scheduler tiap tick (`holidays_between` jendela 8 hari) untuk
melewati tanggal libur.

## Konvensi yang tidak boleh berubah

- Hari `0=Senin … 6=Minggu` disimpan string `"0,1,2,3,4"` (`days_of_week`).
  Helper: `BellSchedule::days_from_string/to_string` di `models.rs`.
- Jam kanonis `"HH:MM"`; baca toleran `"HH:MM:SS"` (DB v1), tulis selalu
  `format_time(h,m)`. Validasi di `create/update_schedule` (tolak mis. `25:99`).
- Tepat satu profil `is_active=1`: `set_active_profile` memakai transaksi
  (matikan semua → nyalakan satu). Hapus profil aktif → profil lain
  otomatis diaktifkan (`delete_profile`).
- Boolean disimpan `0/1` (`is_active as i64`).
- Status riwayat: `SUCCESS` (jadwal), `FAILED` (file audio tak terbaca),
  `MANUAL` (tombol), `MANUAL_TEST` (warisan v1).

## Menambah tabel/kolom (checklist)

1. Tambah ke `SCHEMA` dengan `CREATE TABLE IF NOT EXISTS …` (idempoten).
   Untuk kolom baru pada tabel lama: v2.0 belum punya runner migrasi
   `ALTER TABLE` — bila menambah kolom pada tabel existing, tambahkan
   *check-and-add* di `Db::open` (cek `PRAGMA table_info`) dan test dengan
   DB "lama" yang dibuat dari skema sebelumnya.
2. Model di `src/models.rs` (serde field), mapping baris di `src/db.rs`.
3. Method CRUD di `Db` — semua query lewat `params![]`, koneksi dipegang
   `Mutex<Connection>`. Jangan expose `Connection` ke modul lain.
4. Seed hanya bila DB kosong (`seed_if_empty`): profil
   "Reguler (Senin-Jumat)" + 3 jadwal contoh (07:00/09:30/12:00).
   Seed **tidak** boleh berjalan pada DB v1 yang sudah ada isinya.
5. Test: tambah kasus di `tests/repo_smoke.rs` (DB tmp per test, unik per proses).

## Operasional

- Koneksi dibuka dengan WAL + `foreign_keys=ON` + `busy_timeout=5000`.
- Backup UI: `Db::backup_to(backup_dir)` — checkpoint WAL lalu salin file ke
  `~/.local/share/school-bell/backups/school_bell-<timestamp>.db`.
  Restore dari UI **belum ada** — restore manual = timpa file DB saat aplikasi tertutup.
- Pindah data dari v1: salin `school_bell.db` lama ke folder data XDG,
  bila perlu sesuaikan `config.json` (`timezone`, `volume`, `autostart`).
