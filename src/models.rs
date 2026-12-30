//! Model data — nama tabel & kolom sama dengan v1 Python (SQLAlchemy),
//! supaya file `school_bell.db` lama bisa langsung dipakai v2.
//! Lihat `.opencode/skills/database-sqlite/SKILL.md`.

use serde::{Deserialize, Serialize};

/// Konvensi hari v1: `0=Senin … 6=Minggu` (string `"0,1,2,3,4"` di DB).
pub const DAY_NAMES: [&str; 7] = ["Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"];
pub const DAY_NAMES_LONG: [&str; 7] = [
    "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub is_active: bool,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BellSchedule {
    pub id: i64,
    pub profile_id: i64,
    pub name: String,
    /// Format kanonis `"HH:MM"` (24 jam).
    pub time: String,
    /// Durasi bel dalam menit (kolom Menit tabel/form); Selesai = mulai + ini.
    pub duration_minutes: i32,
    /// `0=Senin … 6=Minggu`.
    pub days: Vec<u8>,
    /// Path file audio; `None`/kosong = bel default.
    pub audio_file: Option<String>,
    pub is_active: bool,
}

impl BellSchedule {
    /// Parse `"07:00"` maupun `"07:00:00"` (format SQLite dari Python v1).
    pub fn parse_time(raw: &str) -> Option<(u32, u32)> {
        let mut parts = raw.trim().split(':');
        let h: u32 = parts.next()?.parse().ok()?;
        let m: u32 = parts.next()?.parse().ok()?;
        if h > 23 || m > 59 {
            return None;
        }
        Some((h, m))
    }

    pub fn format_time(h: u32, m: u32) -> String {
        format!("{h:02}:{m:02}")
    }

    pub fn days_to_string(days: &[u8]) -> String {
        days.iter()
            .map(|d| d.to_string())
            .collect::<Vec<_>>()
            .join(",")
    }

    pub fn days_from_string(raw: &str) -> Vec<u8> {
        raw.split(',')
            .filter_map(|s| s.trim().parse::<u8>().ok())
            .filter(|d| *d <= 6)
            .collect()
    }

    pub fn is_due_on(&self, weekday_mon0: u8, hhmm: &str) -> bool {
        self.is_active && self.time == hhmm && self.days.contains(&weekday_mon0)
    }
}

/// Waktu sholat satu hari (hasil sinkron kalender sholat, selalu
/// kanonis `"HH:MM"`). Lima waktu yang dipakai fitur qiroah + adzan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdzanDay {
    pub subuh: String,
    pub dzuhur: String,
    pub ashar: String,
    pub maghrib: String,
    pub isya: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BellHistory {
    pub id: i64,
    pub schedule_id: Option<i64>,
    pub profile_name: Option<String>,
    pub schedule_name: Option<String>,
    pub rang_at: String,
    pub audio_played: Option<String>,
    /// `SUCCESS` | `FAILED` | `MANUAL_TEST` | `MANUAL`
    pub status: String,
    pub error_message: Option<String>,
}

/// `rang_at` dari DB adalah UTC (`CURRENT_TIMESTAMP` SQLite), sedangkan
/// jadwal memakai zona waktu di Pengaturan — tampilkan riwayat dalam
/// zona itu supaya jamnya sejalan dengan jam jadwal. String yang
/// tidak ter-parse dikembalikan apa adanya.
pub fn rang_at_ke_tz(rang_at: &str, tz: chrono_tz::Tz) -> String {
    for fmt in ["%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M:%S%.f"] {
        if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(rang_at, fmt) {
            let utc = chrono::DateTime::<chrono::Utc>::from_naive_utc_and_offset(dt, chrono::Utc);
            return utc
                .with_timezone(&tz)
                .format("%Y-%m-%d %H:%M:%S")
                .to_string();
        }
    }
    rang_at.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tz(nama: &str) -> chrono_tz::Tz {
        nama.parse().unwrap()
    }

    #[test]
    fn rang_at_utc_ke_wib_dan_wita() {
        assert_eq!(
            rang_at_ke_tz("2026-12-30 00:49:15", tz("Asia/Jakarta")),
            "2026-12-30 07:49:15"
        );
        assert_eq!(
            rang_at_ke_tz("2026-12-30 00:49:15", tz("Asia/Makassar")),
            "2026-12-30 08:49:15"
        );
        // Dekat tengah malam harinya ikut pindah.
        assert_eq!(
            rang_at_ke_tz("2026-12-30 17:30:00", tz("Asia/Jakarta")),
            "2026-12-31 00:30:00"
        );
    }

    #[test]
    fn rang_at_rusak_dibiarkan() {
        assert_eq!(
            rang_at_ke_tz("bukan-tanggal", tz("Asia/Jakarta")),
            "bukan-tanggal"
        );
    }
}
