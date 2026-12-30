//! Sinkron kalender libur format `.ics` (Pengaturan → Data dan hari libur).
//!
//! Unduhan berjalan di thread GUI terpisah, hasilnya disimpan ke
//! tabel `holidays` untuk dilewati scheduler. Parsernya sengaja
//! ringan: cukup `VEVENT` + `DTSTART` (+ `RRULE FREQ=YEARLY`).

use chrono::{Datelike, NaiveDate};
use std::io::Read;

/// Contoh kalender libur Indonesia (kalender libur resmi Google untuk
/// Indonesia) — tombol "Isi Contoh" di Pengaturan memakai alamat ini,
/// juga dipakai test jaringan yang di-`ignore` (offline-safe).
pub const EXAMPLE_ICS_URL: &str = "https://calendar.google.com/calendar/ical/en.indonesian.official%23holiday%40group.v.calendar.google.com/public/basic.ics";

/// Satu tanggal libur dari kalender.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holiday {
    pub date: NaiveDate,
    pub name: String,
}

/// Unduh `url` lalu parse menjadi daftar libur (blocking — panggil dari
/// thread terpisah, bukan thread GUI). Batas unduh 8 MB, timeout 20 detik.
pub fn fetch(url: &str) -> Result<Vec<Holiday>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent(concat!("RavaaBell/", env!("CARGO_PKG_VERSION")))
        .build();
    let resp = agent
        .get(url)
        .call()
        .map_err(|e| format!("unduh gagal: {e}"))?;
    let mut reader = resp.into_reader().take(8 * 1024 * 1024);
    let mut text = String::new();
    reader
        .read_to_string(&mut text)
        .map_err(|e| format!("membaca respons gagal: {e}"))?;
    let rows = parse_ics(&text);
    if rows.is_empty() {
        return Err(
            "tidak ditemukan tanggal libur — pastikan alamatnya kalender .ics yang benar".into(),
        );
    }
    Ok(rows)
}

/// Parse isi berkas ICS menjadi daftar libur terurut + unik per tanggal.
pub fn parse_ics(text: &str) -> Vec<Holiday> {
    // 1. Unfold: baris lanjutan RFC 5545 diawali spasi/tab.
    let mut lines: Vec<String> = Vec::new();
    for raw in text.lines() {
        let cont = raw.strip_prefix(' ').or_else(|| raw.strip_prefix('\t'));
        match (cont, lines.last_mut()) {
            (Some(c), Some(last)) => last.push_str(c),
            (Some(_), None) => {}
            (None, _) => lines.push(raw.to_string()),
        }
    }

    // 2. Kumpulkan VEVENT: DTSTART wajib, SUMMARY opsional.
    let mut out: Vec<Holiday> = Vec::new();
    let mut in_event = false;
    let mut dtstart: Option<NaiveDate> = None;
    let mut summary = String::new();
    let mut yearly = false;
    for line in &lines {
        let upper = line.to_ascii_uppercase();
        if upper == "BEGIN:VEVENT" {
            in_event = true;
            dtstart = None;
            summary.clear();
            yearly = false;
            continue;
        }
        if upper == "END:VEVENT" {
            if in_event {
                if let Some(d) = dtstart {
                    if yearly {
                        // libur tahunan berulang (mis. Tahun Baru):
                        // bentangkan ke tahun berjalan & sekitarnya.
                        for y in expansion_years(d) {
                            if let Some(dd) = d.with_year(y) {
                                out.push(Holiday {
                                    date: dd,
                                    name: summary.clone(),
                                });
                            }
                        }
                    } else {
                        out.push(Holiday {
                            date: d,
                            name: summary.clone(),
                        });
                    }
                }
            }
            in_event = false;
            continue;
        }
        if !in_event {
            continue;
        }
        // Baris properti: NAMA;PARAM=…:nilai (nilai boleh mengandung ':').
        let Some((head, value)) = line.split_once(':') else {
            continue;
        };
        let prop = head.split(';').next().unwrap_or("").to_ascii_uppercase();
        match prop.as_str() {
            "DTSTART" => dtstart = parse_dtstart(value),
            "SUMMARY" => summary = unescape_ics(value),
            "RRULE" => yearly = value.to_ascii_uppercase().contains("FREQ=YEARLY"),
            _ => {}
        }
    }

    // 3. Urut per tanggal lalu buang duplikat (banyak kalender mencatat
    //    tanggal sama lebih dari sekali / lintas event).
    out.sort_by_key(|h| h.date);
    out.dedup_by(|a, b| a.date == b.date);
    out
}

/// Nilai `DTSTART` → tanggal: dukung `YYYYMMDD`, `YYYYMMDDTHHMMSS(Z)`,
/// dan cadangan non-standar `YYYY-MM-DD`.
fn parse_dtstart(value: &str) -> Option<NaiveDate> {
    let v = value.trim();
    let digits: String = v.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.len() >= 8 {
        if let Ok(d) = NaiveDate::parse_from_str(&digits[..8], "%Y%m%d") {
            return Some(d);
        }
    }
    NaiveDate::parse_from_str(v, "%Y-%m-%d").ok()
}

/// Unescape teks ICS: `\\n` → spasi, `\\,` `\\;` `\\\\` → literal.
fn unescape_ics(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') | Some('N') => out.push(' '),
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Tahun untuk ekspansi `RRULE:FREQ=YEARLY`: gabungan tahun kejadian
/// asal (±3) dengan tahun berjalan (±1), dibatasi 6 tahun agar RRULE
/// lama tidak membuat daftar meledak.
fn expansion_years(d: NaiveDate) -> Vec<i32> {
    let y0 = d.year();
    let cur = chrono::Local::now().date_naive().year();
    let start = y0.min(cur - 1);
    let end = (y0 + 3).max(cur + 1);
    let start = start.max(end - 5);
    (start..=end).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Local;

    #[test]
    fn parse_dasar_dua_event() {
        let ics = "BEGIN:VCALENDAR\r\n\
             BEGIN:VEVENT\r\n\
             SUMMARY:Tahun Baru Masehi\r\n\
             DTSTART;VALUE=DATE:20260101\r\n\
             END:VEVENT\r\n\
             BEGIN:VEVENT\r\n\
             SUMMARY:Hari Raya Nyepi\r\n\
             DTSTART:20260319T000000Z\r\n\
             END:VEVENT\r\n\
             END:VCALENDAR\r\n";
        let rows = parse_ics(ics);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].date, NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
        assert_eq!(rows[0].name, "Tahun Baru Masehi");
        assert_eq!(rows[1].date, NaiveDate::from_ymd_opt(2026, 3, 19).unwrap());
    }

    #[test]
    fn parse_baris_terlipat_dan_escape() {
        // Baris lanjutan RFC 5545 (baris berikut diawali spasi, spasi
        // fold-nya dilepas parser) + koma di-escape sebagai '\,'.
        // concat! dipakai agar spasi awal " bersama" tidak ikut hilang
        // oleh aturan backslash-akhir-baris string Rust.
        let ics = concat!(
            "BEGIN:VEVENT\n",
            "SUMMARY:Hari Libur Nasional\\, \n",
            " bersama\n",
            "DTSTART;VALUE=DATE:20260611\n",
            "END:VEVENT\n",
        );
        let rows = parse_ics(ics);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].name, "Hari Libur Nasional, bersama");
        assert_eq!(rows[0].date, NaiveDate::from_ymd_opt(2026, 6, 11).unwrap());
    }

    #[test]
    fn rrule_tahunan_dibentangkan_ke_tahun_berjalan() {
        let cur = Local::now().date_naive().year();
        let ics = format!(
            "BEGIN:VEVENT\nSUMMARY:Tahun Baru\nDTSTART;VALUE=DATE:{y}0101\nRRULE:FREQ=YEARLY;INTERVAL=1\nEND:VEVENT\n",
            y = cur - 2
        );
        let rows = parse_ics(&ics);
        let years: Vec<i32> = rows.iter().map(|h| h.date.year()).collect();
        assert!(years.contains(&cur), "tahun berjalan harus ikut: {years:?}");
        assert!(
            years.contains(&(cur + 1)),
            "tahun depan harus ikut: {years:?}"
        );
        assert!(rows.len() <= 6, "ekspansi dibatasi 6 tahun");
    }

    #[test]
    fn tanggal_kosong_dilewati() {
        let ics = "BEGIN:VEVENT\nSUMMARY:Tanpa tanggal\nEND:VEVENT\n";
        assert!(parse_ics(ics).is_empty());
    }

    /// Test jaringan — dijalankan manual bila online:
    /// `cargo test -- --ignored fetch_kalender`
    #[test]
    #[ignore = "butuh jaringan internet"]
    fn fetch_kalender_libur_indonesia() {
        let rows = fetch(EXAMPLE_ICS_URL).expect("unduh contoh libur Indonesia");
        assert!(
            !rows.is_empty(),
            "kalender contoh harus berisi tanggal libur"
        );
        assert!(rows.iter().any(|h| h.date.year() >= 2026));
    }
}
