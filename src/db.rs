//! Lapisan database SQLite (rusqlite, ter-bundle).
//!
//! Skema identik v1 Python (`schedule_profiles`, `bell_schedules`,
//! `bell_history`) + `scheduler_state` dari v1. Migrasi = `CREATE TABLE IF
//! NOT EXISTS` idempoten saat koneksi dibuka; tidak ada folder migrations
//! terpisah di v2.0 (lihat skill `database-sqlite`).

use crate::models::{AdzanDay, BellHistory, BellSchedule, Profile};
use anyhow::Context;
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::path::Path;
use std::sync::Mutex;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS schedule_profiles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name VARCHAR(100) NOT NULL,
    description VARCHAR(255),
    is_active BOOLEAN DEFAULT 0,
    color VARCHAR(20) DEFAULT '#4CAF50',
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE IF NOT EXISTS bell_schedules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    profile_id INTEGER NOT NULL REFERENCES schedule_profiles(id) ON DELETE CASCADE,
    name VARCHAR(100) NOT NULL,
    bell_time TIME NOT NULL,
    duration_minutes INTEGER NOT NULL DEFAULT 40,
    days_of_week VARCHAR(50) DEFAULT '0,1,2,3,4',
    audio_file VARCHAR(255),
    is_active BOOLEAN DEFAULT 1,
    adzan_tag TEXT,
    created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
);
CREATE TABLE IF NOT EXISTS bell_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    schedule_id INTEGER,
    profile_name VARCHAR(100),
    schedule_name VARCHAR(100),
    rang_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    audio_played VARCHAR(255),
    status VARCHAR(20),
    error_message VARCHAR(500)
);
CREATE TABLE IF NOT EXISTS scheduler_state (
    id INTEGER PRIMARY KEY DEFAULT 1,
    is_running BOOLEAN DEFAULT 0,
    active_jobs INTEGER DEFAULT 0,
    next_bell DATETIME,
    last_started DATETIME,
    last_stopped DATETIME,
    updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
);
INSERT OR IGNORE INTO scheduler_state (id, is_running, active_jobs) VALUES (1, 0, 0);
CREATE TABLE IF NOT EXISTS holidays (
    date TEXT PRIMARY KEY,
    name TEXT NOT NULL DEFAULT '',
    source TEXT NOT NULL DEFAULT '',
    synced_at TEXT NOT NULL DEFAULT ''
);
CREATE TABLE IF NOT EXISTS adzan_times (
    city TEXT NOT NULL,
    date TEXT NOT NULL,
    subuh TEXT NOT NULL,
    dzuhur TEXT NOT NULL,
    ashar TEXT NOT NULL,
    maghrib TEXT NOT NULL,
    isya TEXT NOT NULL,
    fetched_at TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (city, date)
);
"#;

/// Contoh jadwal awal untuk profil pertama — guru bisa mengubah/menghapus
/// dari tab Jadwal. Sengaja sedikit agar sekolah langsung bisa tes bel.
const SEED_SCHEDULES: [(&str, &str); 3] = [
    ("Pelajaran 1 dimulai", "07:00"),
    ("Istirahat", "09:30"),
    ("Pelajaran selesai / pulang", "12:00"),
];

/// Kolom `bell_schedules` yang dibaca untuk membentuk `BellSchedule`.
/// Urutannya harus sama dengan indeks `r.get(n)` di `jadwal_dari_baris`.
const KOLOM_JADWAL: &str = "id, profile_id, name, bell_time, days_of_week, \
     audio_file, is_active, duration_minutes";

pub struct Db {
    conn: Mutex<Connection>,
    file: std::path::PathBuf,
}

/// Satu baris hasil query `bell_schedules` → `BellSchedule`
/// (dipakai `list_schedules` dan `get_schedule`).
fn jadwal_dari_baris(r: &Row) -> rusqlite::Result<BellSchedule> {
    let raw_time: String = r.get(3)?;
    let (h, m) = BellSchedule::parse_time(&raw_time).unwrap_or((0, 0));
    Ok(BellSchedule {
        id: r.get(0)?,
        profile_id: r.get(1)?,
        name: r.get(2)?,
        time: BellSchedule::format_time(h, m),
        days: BellSchedule::days_from_string(&r.get::<_, String>(4)?),
        audio_file: r.get(5)?,
        is_active: r.get::<_, i64>(6)? != 0,
        duration_minutes: r.get(7).unwrap_or(40),
    })
}

impl Db {
    pub fn open(file: &Path) -> anyhow::Result<Self> {
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(file)
            .with_context(|| format!("membuka database {}", file.display()))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "busy_timeout", 5000)?;
        let db = Self {
            conn: Mutex::new(conn),
            file: file.to_path_buf(),
        };
        db.conn
            .lock()
            .expect("db lock beracun")
            .execute_batch(SCHEMA)?;
        // Migrasi DB lama (v1/tanpa kolom ini): tambah durasi default 40.
        {
            let conn = db.conn.lock().expect("db lock beracun");
            let mut stmt = conn.prepare("PRAGMA table_info(bell_schedules)")?;
            let cols: Vec<String> = stmt
                .query_map([], |r| r.get::<_, String>(1))?
                .collect::<Result<_, _>>()?;
            if !cols.iter().any(|c| c == "duration_minutes") {
                conn.execute(
                    "ALTER TABLE bell_schedules ADD COLUMN duration_minutes INTEGER NOT NULL DEFAULT 40",
                    [],
                )?;
            }
            // Migrasi DB lama: penanda baris qiroah/adzan otomatis.
            if !cols.iter().any(|c| c == "adzan_tag") {
                conn.execute("ALTER TABLE bell_schedules ADD COLUMN adzan_tag TEXT", [])?;
            }
        }
        db.seed_if_empty()?;
        Ok(db)
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    fn seed_if_empty(&self) -> anyhow::Result<()> {
        if self.count_profiles()? > 0 {
            return Ok(());
        }
        let pid = self.create_profile(
            "Reguler (Senin-Jumat)",
            Some("Profil bawaan v2 — sesuaikan jadwalnya"),
            "#4CAF50",
        )?;
        self.set_active_profile(pid)?;
        for (name, time) in SEED_SCHEDULES {
            self.create_schedule(&NewSchedule {
                profile_id: pid,
                name: name.to_string(),
                time: time.to_string(),
                duration_minutes: 40,
                days: vec![0, 1, 2, 3, 4],
                audio_file: None,
                is_active: true,
            })?;
        }
        tracing::info!(
            "database baru: profil bawaan + {n} jadwal contoh dibuat",
            n = SEED_SCHEDULES.len()
        );
        Ok(())
    }

    fn count_profiles(&self) -> anyhow::Result<i64> {
        let conn = self.conn.lock().expect("db lock beracun");
        Ok(conn.query_row("SELECT COUNT(*) FROM schedule_profiles", [], |r| r.get(0))?)
    }

    // ---- Profiles -------------------------------------------------------

    pub fn create_profile(
        &self,
        name: &str,
        description: Option<&str>,
        color: &str,
    ) -> anyhow::Result<i64> {
        let conn = self.conn.lock().expect("db lock beracun");
        conn.execute(
            "INSERT INTO schedule_profiles (name, description, color, is_active) VALUES (?1, ?2, ?3, 0)",
            params![name, description, color],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_profiles(&self) -> anyhow::Result<Vec<Profile>> {
        let conn = self.conn.lock().expect("db lock beracun");
        let mut stmt = conn.prepare(
            "SELECT id, name, description, is_active, color FROM schedule_profiles \
             ORDER BY is_active DESC, name ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Profile {
                id: r.get(0)?,
                name: r.get(1)?,
                description: r.get(2)?,
                is_active: r.get::<_, i64>(3)? != 0,
                color: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn active_profile(&self) -> anyhow::Result<Option<Profile>> {
        let conn = self.conn.lock().expect("db lock beracun");
        let row = conn
            .query_row(
                "SELECT id, name, description, is_active, color FROM schedule_profiles WHERE is_active != 0 LIMIT 1",
                [],
                |r| {
                    Ok(Profile {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        description: r.get(2)?,
                        is_active: r.get::<_, i64>(3)? != 0,
                        color: r.get(4)?,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    /// Tepat satu profil aktif (transaksi: matikan semua, nyalakan satu).
    pub fn set_active_profile(&self, id: i64) -> anyhow::Result<bool> {
        let mut conn = self.conn.lock().expect("db lock beracun");
        let exists = conn.query_row(
            "SELECT COUNT(*) FROM schedule_profiles WHERE id = ?1",
            params![id],
            |r| r.get::<_, i64>(0),
        )? > 0;
        if !exists {
            return Ok(false);
        }
        let tx = conn.transaction()?;
        tx.execute("UPDATE schedule_profiles SET is_active = 0", [])?;
        tx.execute(
            "UPDATE schedule_profiles SET is_active = 1 WHERE id = ?1",
            params![id],
        )?;
        tx.commit()?;
        Ok(true)
    }

    pub fn rename_profile(&self, id: i64, name: &str) -> anyhow::Result<bool> {
        let conn = self.conn.lock().expect("db lock beracun");
        Ok(conn.execute(
            "UPDATE schedule_profiles SET name = ?1 WHERE id = ?2",
            params![name, id],
        )? > 0)
    }

    /// Duplikat profil beserta semua jadwalnya (menu klik-kanan sidebar).
    /// Profil salinan tidak aktif, namanya "`<asli> (Salinan)`" — nama
    /// boleh sama dengan profil lain (ubah lewat Ubah Nama bila perlu).
    /// Mengembalikan `None` bila profil asal tidak ditemukan.
    pub fn duplicate_profile(&self, id: i64) -> anyhow::Result<Option<i64>> {
        let mut conn = self.conn.lock().expect("db lock beracun");
        let src = conn
            .query_row(
                "SELECT name, description, color FROM schedule_profiles WHERE id = ?1",
                params![id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                },
            )
            .optional()?;
        let Some((name, description, color)) = src else {
            return Ok(None);
        };
        // Kumpulkan jadwal asal dulu (pinjam conn tak berubah), baru transaksi.
        let schedules: Vec<(String, String, i32, String, Option<String>, bool)> = {
            let mut stmt = conn.prepare(
                "SELECT name, bell_time, duration_minutes, days_of_week, audio_file, is_active \
                 FROM bell_schedules WHERE profile_id = ?1 ORDER BY bell_time ASC, id ASC",
            )?;
            let rows = stmt.query_map(params![id], |r| {
                let raw_time: String = r.get(1)?;
                let (h, m) = BellSchedule::parse_time(&raw_time).unwrap_or((0, 0));
                Ok((
                    r.get::<_, String>(0)?,
                    BellSchedule::format_time(h, m),
                    r.get::<_, i64>(2).unwrap_or(40) as i32,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, i64>(5)? != 0,
                ))
            })?;
            rows.collect::<Result<_, _>>()?
        };
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO schedule_profiles (name, description, color, is_active) \
             VALUES (?1, ?2, ?3, 0)",
            params![format!("{name} (Salinan)"), description, color],
        )?;
        let new_id = tx.last_insert_rowid();
        for (sname, stime, dur, days, audio, active) in schedules {
            tx.execute(
                "INSERT INTO bell_schedules (profile_id, name, bell_time, duration_minutes, \
                 days_of_week, audio_file, is_active) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![new_id, sname, stime, dur, days, audio, active as i64],
            )?;
        }
        tx.commit()?;
        Ok(Some(new_id))
    }

    pub fn delete_profile(&self, id: i64) -> anyhow::Result<bool> {
        let mut conn = self.conn.lock().expect("db lock beracun");
        let was_active = conn
            .query_row(
                "SELECT is_active FROM schedule_profiles WHERE id = ?1",
                params![id],
                |r| r.get::<_, i64>(0),
            )
            .optional()?
            .unwrap_or(0)
            != 0;
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM bell_schedules WHERE profile_id = ?1",
            params![id],
        )?;
        let deleted = tx.execute("DELETE FROM schedule_profiles WHERE id = ?1", params![id])?;
        if was_active && deleted > 0 {
            // Aktifkan profil lain yang tersisa agar bel tidak berhenti total.
            tx.execute(
                "UPDATE schedule_profiles SET is_active = 1 WHERE id = \
                 (SELECT id FROM schedule_profiles ORDER BY id LIMIT 1)",
                [],
            )?;
        }
        tx.commit()?;
        Ok(deleted > 0)
    }

    // ---- Schedules ------------------------------------------------------

    pub fn create_schedule(&self, s: &NewSchedule) -> anyhow::Result<i64> {
        let (h, m) = BellSchedule::parse_time(&s.time)
            .with_context(|| format!("jam jadwal tidak valid: {}", s.time))?;
        let conn = self.conn.lock().expect("db lock beracun");
        conn.execute(
            "INSERT INTO bell_schedules (profile_id, name, bell_time, duration_minutes, days_of_week, audio_file, is_active) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![s.profile_id, s.name, BellSchedule::format_time(h, m), s.duration_minutes,
                    BellSchedule::days_to_string(&s.days), s.audio_file, s.is_active as i64],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn update_schedule(&self, s: &BellSchedule) -> anyhow::Result<bool> {
        let (h, m) = BellSchedule::parse_time(&s.time)
            .with_context(|| format!("jam jadwal tidak valid: {}", s.time))?;
        let conn = self.conn.lock().expect("db lock beracun");
        let n = conn.execute(
            "UPDATE bell_schedules SET name = ?1, bell_time = ?2, duration_minutes = ?3, days_of_week = ?4, \
             audio_file = ?5, is_active = ?6, updated_at = CURRENT_TIMESTAMP WHERE id = ?7",
            params![
                s.name,
                BellSchedule::format_time(h, m),
                s.duration_minutes,
                BellSchedule::days_to_string(&s.days),
                s.audio_file,
                s.is_active as i64,
                s.id
            ],
        )?;
        Ok(n > 0)
    }

    pub fn delete_schedule(&self, id: i64) -> anyhow::Result<bool> {
        let conn = self.conn.lock().expect("db lock beracun");
        Ok(conn.execute("DELETE FROM bell_schedules WHERE id = ?1", params![id])? > 0)
    }

    pub fn list_schedules(&self, profile_id: i64) -> anyhow::Result<Vec<BellSchedule>> {
        let conn = self.conn.lock().expect("db lock beracun");
        let mut stmt = conn.prepare(&format!(
            "SELECT {KOLOM_JADWAL} FROM bell_schedules \
             WHERE profile_id = ?1 ORDER BY bell_time ASC, id ASC"
        ))?;
        let rows = stmt.query_map(params![profile_id], jadwal_dari_baris)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn get_schedule(&self, id: i64) -> anyhow::Result<Option<BellSchedule>> {
        let conn = self.conn.lock().expect("db lock beracun");
        let mut stmt = conn.prepare(&format!(
            "SELECT {KOLOM_JADWAL} FROM bell_schedules WHERE id = ?1"
        ))?;
        let mut rows = stmt.query_map(params![id], jadwal_dari_baris)?;
        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }

    // ---- History --------------------------------------------------------

    pub fn log_history(&self, entry: &NewHistory) -> anyhow::Result<i64> {
        let conn = self.conn.lock().expect("db lock beracun");
        conn.execute(
            "INSERT INTO bell_history (schedule_id, profile_name, schedule_name, audio_played, status, error_message) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![entry.schedule_id, entry.profile_name, entry.schedule_name,
                    entry.audio_played, entry.status, entry.error_message],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_history(&self, limit: i64) -> anyhow::Result<Vec<BellHistory>> {
        let conn = self.conn.lock().expect("db lock beracun");
        let mut stmt = conn.prepare(
            "SELECT id, schedule_id, profile_name, schedule_name, rang_at, audio_played, status, error_message \
             FROM bell_history ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |r| {
            Ok(BellHistory {
                id: r.get(0)?,
                schedule_id: r.get(1)?,
                profile_name: r.get(2)?,
                schedule_name: r.get(3)?,
                rang_at: r.get(4)?,
                audio_played: r.get(5)?,
                status: r.get(6)?,
                error_message: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn clear_history(&self) -> anyhow::Result<()> {
        let conn = self.conn.lock().expect("db lock beracun");
        conn.execute("DELETE FROM bell_history", [])?;
        Ok(())
    }

    // ---- Scheduler state (warisan v1, informatif) -----------------------

    pub fn set_scheduler_state(&self, running: bool, next_bell: Option<String>) {
        let conn = self.conn.lock().expect("db lock beracun");
        let _ = conn.execute(
            "UPDATE scheduler_state SET is_running = ?1, next_bell = ?2, updated_at = CURRENT_TIMESTAMP WHERE id = 1",
            params![running as i64, next_bell],
        );
    }

    /// Salin file DB ke folder backup dengan cap waktu (untuk menu Pengaturan).
    pub fn backup_to(&self, backup_dir: &Path) -> anyhow::Result<std::path::PathBuf> {
        std::fs::create_dir_all(backup_dir)?;
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
        let dest = backup_dir.join(format!("school_bell-{stamp}.db"));
        {
            let conn = self.conn.lock().expect("db lock beracun");
            conn.execute("PRAGMA wal_checkpoint(FULL)", [])?;
        }
        std::fs::copy(&self.file, &dest)
            .with_context(|| format!("menyalin {} ke {}", self.file.display(), dest.display()))?;
        Ok(dest)
    }

    // ---- Hari libur (sinkron kalender .ics) -----------------------------

    /// Ganti seluruh libur bersumber `source` (mis. `"ics"`) dengan
    /// `rows` dalam satu transaksi — sinkron ulang tidak pernah
    /// menyisakan data setengah jadi.
    pub fn replace_source_holidays(
        &self,
        source: &str,
        rows: &[(chrono::NaiveDate, String)],
    ) -> anyhow::Result<usize> {
        let mut conn = self.conn.lock().expect("db lock beracun");
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM holidays WHERE source = ?1", params![source])?;
        let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        for (date, name) in rows {
            tx.execute(
                "INSERT OR REPLACE INTO holidays (date, name, source, synced_at) VALUES (?1, ?2, ?3, ?4)",
                params![date.format("%Y-%m-%d").to_string(), name, source, stamp],
            )?;
        }
        tx.commit()?;
        Ok(rows.len())
    }

    /// Libur antar dua tanggal (inklusif, format `YYYY-MM-DD`) — jendela
    /// 8 hari untuk NEXT BELL dan cek "hari ini libur?" tiap tick.
    pub fn holidays_between(
        &self,
        from: chrono::NaiveDate,
        until: chrono::NaiveDate,
    ) -> anyhow::Result<Vec<(chrono::NaiveDate, String)>> {
        let conn = self.conn.lock().expect("db lock beracun");
        let mut stmt = conn.prepare(
            "SELECT date, name FROM holidays WHERE date BETWEEN ?1 AND ?2 ORDER BY date",
        )?;
        let rows = stmt.query_map(
            params![
                from.format("%Y-%m-%d").to_string(),
                until.format("%Y-%m-%d").to_string()
            ],
            |r| {
                let s: String = r.get(0)?;
                let name: String = r.get(1)?;
                Ok((s, name))
            },
        )?;
        let mut out = Vec::new();
        for row in rows {
            let (s, name) = row?;
            // Baris korup (format tanggal aneh) dilewati, tidak
            // menjatuhkan seluruh query.
            if let Ok(d) = chrono::NaiveDate::parse_from_str(&s, "%Y-%m-%d") {
                out.push((d, name));
            }
        }
        Ok(out)
    }

    /// Ringkasan libur tersinkron (jumlah + tanggal paling awal/akhir)
    /// untuk label Pengaturan; `None` bila belum ada data.
    pub fn holiday_summary(
        &self,
    ) -> anyhow::Result<Option<(usize, chrono::NaiveDate, chrono::NaiveDate)>> {
        let conn = self.conn.lock().expect("db lock beracun");
        let (n, min_s, max_s): (i64, Option<String>, Option<String>) = conn.query_row(
            "SELECT COUNT(*), MIN(date), MAX(date) FROM holidays",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let parse = |s: &String| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok();
        match (
            n,
            min_s.as_ref().and_then(parse),
            max_s.as_ref().and_then(parse),
        ) {
            (0, _, _) | (_, None, _) | (_, _, None) => Ok(None),
            (n, Some(a), Some(b)) => Ok(Some((n as usize, a, b))),
        }
    }

    /// Hapus semua data libur (tombol Pengaturan, dua langkah).
    pub fn clear_holidays(&self) -> anyhow::Result<usize> {
        let conn = self.conn.lock().expect("db lock beracun");
        Ok(conn.execute("DELETE FROM holidays", [])?)
    }

    // ---- Adzan (jadwal sholat ter-sinkron) -----------------------------

    /// Ganti data satu kota untuk satu bulan (`year`/`month`) dalam satu
    /// transaksi — sinkron ulang tidak pernah meninggalkan data lama.
    pub fn replace_adzan_month(
        &self,
        city: &str,
        year: i32,
        month: u32,
        rows: &[(chrono::NaiveDate, AdzanDay)],
    ) -> anyhow::Result<usize> {
        let mut conn = self.conn.lock().expect("db lock beracun");
        let tx = conn.transaction()?;
        let prefix = format!("{year:04}-{month:02}");
        tx.execute(
            "DELETE FROM adzan_times WHERE city = ?1 AND date LIKE ?2",
            params![city, format!("{prefix}-%")],
        )?;
        let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        for (date, t) in rows {
            tx.execute(
                "INSERT OR REPLACE INTO adzan_times \
                 (city, date, subuh, dzuhur, ashar, maghrib, isya, fetched_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    city,
                    date.format("%Y-%m-%d").to_string(),
                    t.subuh,
                    t.dzuhur,
                    t.ashar,
                    t.maghrib,
                    t.isya,
                    stamp
                ],
            )?;
        }
        tx.commit()?;
        Ok(rows.len())
    }

    /// Waktu sholat satu tanggal satu kota; `None` bila belum tersinkron.
    pub fn adzan_day(
        &self,
        city: &str,
        date: chrono::NaiveDate,
    ) -> anyhow::Result<Option<AdzanDay>> {
        let conn = self.conn.lock().expect("db lock beracun");
        let row = conn
            .query_row(
                "SELECT subuh, dzuhur, ashar, maghrib, isya FROM adzan_times \
                 WHERE city = ?1 AND date = ?2",
                params![city, date.format("%Y-%m-%d").to_string()],
                |r| {
                    Ok(AdzanDay {
                        subuh: r.get(0)?,
                        dzuhur: r.get(1)?,
                        ashar: r.get(2)?,
                        maghrib: r.get(3)?,
                        isya: r.get(4)?,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    // ---- Baris jadwal qiroah/adzan otomatis ----------------------------

    /// `(id, adzan_tag)` semua baris adzan/qiroah di satu profil —
    /// dipakai scheduler untuk memperbarui jam harian.
    pub fn adzan_rows(&self, profile_id: i64) -> anyhow::Result<Vec<(i64, String)>> {
        let conn = self.conn.lock().expect("db lock beracun");
        let mut stmt = conn.prepare(
            "SELECT id, adzan_tag FROM bell_schedules \
             WHERE profile_id = ?1 AND adzan_tag IS NOT NULL ORDER BY adzan_tag ASC",
        )?;
        let rows = stmt.query_map(params![profile_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Buat baris qiroah + adzan (spec: tag, nama, jam, durasi) — hanya
    /// tag yang belum ada di profil (idempoten: dipakai tick saat salah
    /// satu jenis dinyalakan lagi). Semua hari (`0..=6`), aktif, tanpa
    /// audio (guru memilih di tabel). Mengembalikan jumlah baris baru.
    pub fn create_adzan_schedules(
        &self,
        profile_id: i64,
        rows: &[(String, String, String, i32)],
    ) -> anyhow::Result<usize> {
        let conn = self.conn.lock().expect("db lock beracun");
        let mut n = 0usize;
        for (tag, name, time, duration) in rows {
            let has: i64 = conn.query_row(
                "SELECT COUNT(*) FROM bell_schedules WHERE profile_id = ?1 AND adzan_tag = ?2",
                params![profile_id, tag],
                |r| r.get(0),
            )?;
            if has > 0 {
                continue;
            }
            let (h, m) = BellSchedule::parse_time(time).unwrap_or((0, 0));
            conn.execute(
                "INSERT INTO bell_schedules \
                 (profile_id, name, bell_time, duration_minutes, days_of_week, audio_file, is_active, adzan_tag) \
                 VALUES (?1, ?2, ?3, ?4, '0,1,2,3,4,5,6', NULL, 1, ?5)",
                params![
                    profile_id,
                    name,
                    BellSchedule::format_time(h, m),
                    duration,
                    tag
                ],
            )?;
            n += 1;
        }
        Ok(n)
    }

    /// Perbarui jam + durasi satu baris adzan; `false` bila tidak ada
    /// yang berubah (hemat UPDATE saat tick scheduler jalan tiap menit).
    pub fn update_adzan_schedule(
        &self,
        id: i64,
        time: &str,
        duration: i32,
    ) -> anyhow::Result<bool> {
        let (h, m) = BellSchedule::parse_time(time).unwrap_or((0, 0));
        let conn = self.conn.lock().expect("db lock beracun");
        let n = conn.execute(
            "UPDATE bell_schedules SET bell_time = ?1, duration_minutes = ?2, \
             updated_at = CURRENT_TIMESTAMP \
             WHERE id = ?3 AND (bell_time != ?1 OR duration_minutes != ?2)",
            params![BellSchedule::format_time(h, m), duration, id],
        )?;
        Ok(n > 0)
    }

    /// Hapus semua baris qiroah/adzan di semua profil (fitur dimatikan).
    pub fn delete_adzan_schedules(&self) -> anyhow::Result<usize> {
        let conn = self.conn.lock().expect("db lock beracun");
        Ok(conn.execute("DELETE FROM bell_schedules WHERE adzan_tag IS NOT NULL", [])?)
    }

    /// Hapus baris jadwal satu **jenis** saja (prefix tag `qiroah:` atau
    /// `adzan:`) di semua profil — dipakai saat salah satu centang di
    /// Pengaturan dimatikan. Mengembalikan jumlah baris terhapus.
    pub fn delete_adzan_schedules_kind(&self, prefix: &str) -> anyhow::Result<usize> {
        let conn = self.conn.lock().expect("db lock beracun");
        Ok(conn.execute(
            "DELETE FROM bell_schedules WHERE adzan_tag LIKE ?1",
            params![format!("{prefix}%")],
        )?)
    }
}

#[derive(Debug, Clone)]
pub struct NewSchedule {
    pub profile_id: i64,
    pub name: String,
    pub time: String,
    pub duration_minutes: i32,
    pub days: Vec<u8>,
    pub audio_file: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Clone)]
pub struct NewHistory {
    pub schedule_id: Option<i64>,
    pub profile_name: Option<String>,
    pub schedule_name: String,
    pub audio_played: Option<String>,
    pub status: String,
    pub error_message: Option<String>,
}
