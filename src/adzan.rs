//! Waktu sholat untuk qiroah + bel adzan (Pengaturan → Waktu Adzan & Qiroah).
//!
//! Diambil dari API Aladhan (metode Kemenag) saat sinkron, lalu
//! disimpan di `adzan_times`; scheduler membacanya tanpa jaringan
//! dan menyinkron ulang bila data hari ini kosong. Saat fitur
//! aktif, 10 baris Qiroah/Adzan dibuat otomatis di Schedules
//! (`adzan_tag`) — audionya bebas dipilih seperti jadwal biasa.

use crate::config::AppConfig;
use crate::models::{AdzanDay, BellSchedule};
use crate::state::AppState;
use chrono::{Datelike, NaiveDate};
use std::io::Read;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Kota Indonesia yang tersedia — nama sesuai permintaan API
/// (`country=Indonesia`). Sudah divalidasi satu per satu (Semua 200 OK).
pub const CITIES: &[&str] = &[
    "Ambon",
    "Banda Aceh",
    "Bandar Lampung",
    "Bandung",
    "Batam",
    "Bengkulu",
    "Cirebon",
    "Denpasar",
    "Jayapura",
    "Jambi",
    "Kendari",
    "Kupang",
    "Makassar",
    "Malang",
    "Manado",
    "Mataram",
    "Medan",
    "Padang",
    "Palembang",
    "Palu",
    "Pekanbaru",
    "Pontianak",
    "Samarinda",
    "Semarang",
    "Serang",
    "Surabaya",
    "Ternate",
    "Yogyakarta",
    "Balikpapan",
    "Banjarmasin",
];

/// Metode perhitungan Kemenag RI (id resmi API Aladhan).
const METHOD_KEMENAG: u32 = 20;
const BASE_URL: &str = "https://api.aladhan.com/v1";

/// Ambil jadwal satu bulan untuk `city` (blocking — jalankan di thread
/// terpisah, bukan thread GUI/scheduler).
pub fn fetch_month(
    city: &str,
    year: i32,
    month: u32,
) -> Result<Vec<(NaiveDate, AdzanDay)>, String> {
    let url = format!(
        "{BASE_URL}/calendarByCity/{year}/{month}?city={}&country=Indonesia&method={METHOD_KEMENAG}",
        urlencode(city)
    );
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(20))
        .user_agent(concat!("RavaaBell/", env!("CARGO_PKG_VERSION")))
        .build();
    let resp = agent
        .get(&url)
        .call()
        .map_err(|e| format!("unduh jadwal sholat gagal: {e}"))?;
    let mut reader = resp.into_reader().take(8 * 1024 * 1024);
    let mut text = String::new();
    reader
        .read_to_string(&mut text)
        .map_err(|e| format!("membaca respons gagal: {e}"))?;
    parse_month(&text)
}

/// Parse respons JSON `calendarByCity` (murni — dipakai test tanpa
/// jaringan). Bentuk: `{code, status, data:[{timings:{Fajr..}, date:
/// {gregorian:{date:"DD-MM-YYYY"}}}]}`.
pub fn parse_month(text: &str) -> Result<Vec<(NaiveDate, AdzanDay)>, String> {
    let v: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("respons bukan JSON: {e}"))?;
    match v.get("code").and_then(|c| c.as_i64()) {
        Some(200) => {}
        other => {
            let status = v
                .get("status")
                .and_then(|s| s.as_str())
                .unwrap_or("tidak diketahui");
            return Err(format!("API menolak (code={other:?}): {status}"));
        }
    }
    let data = v
        .get("data")
        .and_then(|d| d.as_array())
        .ok_or("respons API tanpa daftar tanggal")?;
    let mut out = Vec::with_capacity(data.len());
    for item in data {
        let raw_date = item
            .pointer("/date/gregorian/date")
            .and_then(|d| d.as_str())
            .ok_or("tanggal tidak ditemukan di respons")?;
        let date = NaiveDate::parse_from_str(raw_date, "%d-%m-%Y")
            .map_err(|e| format!("tanggal '{raw_date}' tidak valid: {e}"))?;
        let timings = item.get("timings").ok_or("daftar waktu sholat tidak ada")?;
        out.push((
            date,
            AdzanDay {
                subuh: pick_time(timings, "Fajr")?,
                dzuhur: pick_time(timings, "Dhuhr")?,
                ashar: pick_time(timings, "Asr")?,
                maghrib: pick_time(timings, "Maghrib")?,
                isya: pick_time(timings, "Isha")?,
            },
        ));
    }
    if out.is_empty() {
        return Err("tidak ada tanggal dalam respons".into());
    }
    out.sort_by_key(|(d, _)| *d);
    out.dedup_by(|a, b| a.0 == b.0);
    Ok(out)
}

/// Nilai timing `"04:04 (WIB)"` → kanonis `"04:04"`.
fn pick_time(timings: &serde_json::Value, key: &str) -> Result<String, String> {
    let s = timings
        .get(key)
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("waktu {key} tidak ada di respons"))?;
    let hhmm = s.split_whitespace().next().unwrap_or("");
    BellSchedule::parse_time(hhmm)
        .map(|(h, m)| BellSchedule::format_time(h, m))
        .ok_or_else(|| format!("waktu {key} tidak valid: {s}"))
}

/// Escape kota untuk query string (kota ASCII + spasi → `%20`).
fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push_str("%20"),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

/// Satu saran kota dari Nominatim (OpenStreetMap) untuk **form isian
/// kota bebas** di Pengaturan → Waktu Adzan & Qiroah.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitySuggest {
    /// Nama pendek kota — inilah yang dikirim ke API Aladhan dan
    /// disimpan di `AppConfig::adzan_city` (mis. `"Nganjuk"`).
    pub name: String,
    /// Alamat lengkap untuk ditampilkan pengguna
    /// (mis. `"Nganjuk, Jawa Timur, Indonesia"`).
    pub display: String,
}

/// Cari kota bebas lewat Nominatim (blocking — jalankan di thread
/// terpisah, bukan thread GUI). Dibatasi `countrycodes=id` karena
/// jadwal sholat memakai `country=Indonesia`.
///
/// Catatan kebijakan Nominatim: maks. 1 permintaan/detik dan User-Agent
/// yang jelas — pemanggil wajib memberi jeda antar pencarian (debounce
/// di GUI, lihat `ui/app.rs`).
pub fn search_city(q: &str) -> Result<Vec<CitySuggest>, String> {
    let q = q.trim();
    if q.chars().count() < 3 {
        return Ok(Vec::new());
    }
    let url = format!(
        "https://nominatim.openstreetmap.org/search?format=jsonv2&limit=5\
         &accept-language=id&countrycodes=id&q={}",
        urlencode(q)
    );
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .user_agent(concat!("RavaaBell/", env!("CARGO_PKG_VERSION")))
        .build();
    let resp = agent
        .get(&url)
        .call()
        .map_err(|e| format!("pencarian kota gagal: {e}"))?;
    let mut reader = resp.into_reader().take(1024 * 1024);
    let mut text = String::new();
    reader
        .read_to_string(&mut text)
        .map_err(|e| format!("membaca hasil pencarian gagal: {e}"))?;
    parse_search(&text)
}

/// Parse hasil pencarian Nominatim (murni — dipakai test tanpa
/// jaringan). Bentuk: array objek `{name, display_name, …}`; entri
/// tanpa nama/alamat dilewati, duplikat dibuang.
pub fn parse_search(text: &str) -> Result<Vec<CitySuggest>, String> {
    let v: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("hasil pencarian bukan JSON: {e}"))?;
    let arr = v.as_array().ok_or("bentuk hasil pencarian tidak dikenal")?;
    let mut out: Vec<CitySuggest> = Vec::new();
    for item in arr {
        let display = item
            .get("display_name")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if display.is_empty() {
            continue;
        }
        // Sebagian entri Nominatim tidak punya `name` → pakai segmen
        // pertama alamat (nama tempatnya).
        let name = item
            .get("name")
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| display.split(',').next().unwrap_or("").trim().to_string());
        if name.is_empty() {
            continue;
        }
        let s = CitySuggest { name, display };
        if !out.contains(&s) {
            out.push(s);
        }
    }
    Ok(out)
}

/// Waktu qiroah = adzan − `minutes`, dibatasi `00:00` — tidak pernah
/// pindah ke hari sebelumnya sehingga baris tetap di hari yang sama.
pub fn qiroah_time(adzan: &str, minutes: u8) -> String {
    let Some((h, m)) = BellSchedule::parse_time(adzan) else {
        return "00:00".to_string();
    };
    let total = (i32::from(h as u16) * 60 + i32::from(m as u16) - i32::from(minutes)).max(0);
    BellSchedule::format_time((total / 60) as u32, (total % 60) as u32)
}

/// Spesifikasi 10 baris jadwal `(tag, nama, jam, durasi)` untuk satu
/// hari: **Qiroah** (durasi = jeda, berakhir tepat saat adzan) lalu
/// **Adzan** (durasi 10 menit) untuk kelima waktu sholat. Belum
/// difilter — pemanggil menyaring dengan `kind_aktif` sesuai centang.
pub fn rows_for_day(day: &AdzanDay, qiroah_minutes: u8) -> Vec<(String, String, String, i32)> {
    let prayers: [(&str, &str, &str); 5] = [
        ("subuh", "Subuh", day.subuh.as_str()),
        ("dzuhur", "Dzuhur", day.dzuhur.as_str()),
        ("ashar", "Ashar", day.ashar.as_str()),
        ("maghrib", "Maghrib", day.maghrib.as_str()),
        ("isya", "Isya", day.isya.as_str()),
    ];
    let mut out = Vec::with_capacity(10);
    for (key, label, adzan) in prayers {
        out.push((
            format!("qiroah:{key}"),
            format!("Qiroah {label}"),
            qiroah_time(adzan, qiroah_minutes),
            i32::from(qiroah_minutes),
        ));
        out.push((
            format!("adzan:{key}"),
            format!("Adzan {label}"),
            adzan.to_string(),
            10,
        ));
    }
    out
}

/// Apakah jenis baris (`qiroah:…` / `adzan:…`) sedang dinyalakan lewat
/// centang terpisah di Pengaturan → Waktu Adzan & Qiroah.
pub fn kind_aktif(tag: &str, qiroah_enabled: bool, adzan_enabled: bool) -> bool {
    if tag.starts_with("qiroah:") {
        qiroah_enabled
    } else {
        adzan_enabled
    }
}

/// Unduh jadwal bulan ini (dan bulan depan bila sudah dekat akhir
/// bulan) di thread terpisah; hasil ditulis ke `adzan_times`. Aman
/// dipanggil berulang — bila sinkron masih jalan, diabaikan.
pub fn spawn_sync(state: Arc<AppState>, city: String) {
    if state
        .adzan_sync_running
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return; // masih ada sinkron berjalan
    }
    std::thread::Builder::new()
        .name("school-bell-adzan".to_string())
        .spawn(move || {
            let result = sync_blocking(&state, &city);
            if let Err(e) = &result {
                tracing::warn!("adzan: sinkron gagal: {e}");
            }
            state.set_adzan_error(result.err());
            state.adzan_rev.fetch_add(1, Ordering::SeqCst);
            state.adzan_sync_running.store(false, Ordering::SeqCst);
        })
        .expect("gagal membuat thread sinkron adzan");
}

fn sync_blocking(state: &AppState, city: &str) -> Result<(), String> {
    let cfg = state.config();
    let today = chrono::Local::now()
        .with_timezone(&cfg.tz_or_utc())
        .date_naive();
    let (y, m) = (today.year(), today.month());
    let rows = fetch_month(city, y, m)?;
    state
        .db
        .replace_adzan_month(city, y, m, &rows)
        .map_err(|e| format!("menyimpan jadwal sholat gagal: {e:#}"))?;
    // Sediakan bulan depan bila hari ini sudah ≤5 hari sebelum akhir
    // bulan, agar pergantian bulan tidak menunggu sinkron baru.
    let probe = today + chrono::Duration::days(5);
    if probe.month() != m || probe.year() != y {
        let (ny, nm) = (probe.year(), probe.month());
        if let Ok(rows2) = fetch_month(city, ny, nm) {
            let _ = state.db.replace_adzan_month(city, ny, nm, &rows2);
        }
    }
    tracing::info!(
        "adzan: {n} hari tersinkron untuk {city} (bulan {y}-{m:02})",
        n = rows.len()
    );
    Ok(())
}

/// Status pemeriksaan adzan di thread scheduler — disimpan lokal oleh
/// `scheduler_loop`, tidak dibagikan antar thread.
#[derive(Default)]
pub struct Tick {
    /// Kunci pemeriksaan terakhir (profil|kota|jeda|hari|menit|revisi).
    key: String,
    /// Waktu sinkron terakhir (cooldown retry saat offline).
    last_fetch: Option<Instant>,
}

impl Tick {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Dipanggil tiap tick scheduler bila **salah satu** jenis aktif
/// (`adzan_enabled` / `adzan_qiroah_enabled`): pastikan baris jadwal
/// jenis yang aktif ada di profil aktif, hapus baris jenis yang
/// dimatikan, jamnya mengikuti data hari ini, dan bila data hari ini
/// belum ada, minta sinkron (maks 1x/30 menit).
///
/// Pemeriksaan ringan: hanya bila ada yang berubah (menit berganti,
/// data tersinkron, kota/jeda/profil/centang berubah) — bukan tiap 500 ms.
pub fn tick(
    state: &Arc<AppState>,
    cfg: &AppConfig,
    profile_id: i64,
    today: NaiveDate,
    minute: u8,
    st: &mut Tick,
) {
    let city = cfg.adzan_city.clone();
    let qiroah = cfg.adzan_qiroah_minutes;
    let want_qiroah = cfg.adzan_qiroah_enabled;
    let want_adzan = cfg.adzan_enabled;
    let rev = state.adzan_rev.load(Ordering::SeqCst);
    let key =
        format!("{profile_id}|{city}|{qiroah}|{today}|{minute}|{rev}|{want_adzan}{want_qiroah}");
    if st.key == key {
        return;
    }
    st.key = key;

    match state.db.adzan_day(&city, today) {
        Ok(Some(day)) => {
            // Spesifikasi hanya untuk jenis yang aktif — jenis yang
            // dimatikan tidak dibuat dan baris lamanya dihapus.
            let spec = rows_for_day(&day, qiroah)
                .into_iter()
                .filter(|(tag, ..)| kind_aktif(tag, want_qiroah, want_adzan))
                .collect::<Vec<_>>();
            let existing = match state.db.adzan_rows(profile_id) {
                Ok(rows) => rows,
                Err(e) => {
                    tracing::warn!("adzan: gagal membaca baris jadwal: {e:#}");
                    return;
                }
            };
            let mut berubah = false;

            // 1. Baris jenis yang centangnya dimatikan dihapus (lintas
            //    profil, sama seperti mematikan seluruh fitur).
            for (prefix, aktif) in [("qiroah:", want_qiroah), ("adzan:", want_adzan)] {
                if aktif || !existing.iter().any(|(_, t)| t.starts_with(prefix)) {
                    continue;
                }
                match state.db.delete_adzan_schedules_kind(prefix) {
                    Ok(n) if n > 0 => {
                        tracing::info!("adzan: {n} baris {prefix} dihapus (centang dimatikan)");
                        berubah = true;
                    }
                    Ok(_) => {}
                    Err(e) => tracing::warn!("adzan: gagal menghapus baris {prefix}: {e:#}"),
                }
            }

            // 2. Baris jenis aktif yang belum ada dibuat (mis. qiroah
            //    baru dinyalakan / profil berganti) — idempoten.
            let kurang = spec
                .iter()
                .any(|(tag, ..)| !existing.iter().any(|(_, t)| t == tag));
            if kurang {
                match state.db.create_adzan_schedules(profile_id, &spec) {
                    Ok(n) if n > 0 => {
                        tracing::info!("adzan: {n} baris qiroah/adzan dibuat di profil aktif");
                        berubah = true;
                    }
                    Ok(_) => {}
                    Err(e) => tracing::warn!("adzan: gagal membuat baris jadwal: {e:#}"),
                }
            }

            // 3. Jam baris yang aktif mengikuti data hari ini (baris
            //    jenis mati tidak ada di `spec` → otomatis dilewati).
            let mut diperbarui = 0usize;
            for (id, tag) in &existing {
                if let Some((_, _, time, dur)) = spec.iter().find(|(t, ..)| *t == *tag) {
                    match state.db.update_adzan_schedule(*id, time, *dur) {
                        Ok(true) => diperbarui += 1,
                        Ok(false) => {}
                        Err(e) => tracing::warn!("adzan: gagal memperbarui jam: {e:#}"),
                    }
                }
            }
            if diperbarui > 0 {
                tracing::info!("adzan: {diperbarui} jam diperbarui untuk {today}");
                berubah = true;
            }
            if berubah {
                state.schedules_rev.fetch_add(1, Ordering::SeqCst);
            }
        }
        Ok(None) => {
            // Data hari ini belum ada → sinkron; cooldown agar offline
            // tidak memicu unduhan berulang tiap menit.
            let due = st
                .last_fetch
                .map(|t| t.elapsed() >= Duration::from_secs(30 * 60))
                .unwrap_or(true);
            if due {
                st.last_fetch = Some(Instant::now());
                spawn_sync(state.clone(), city);
            }
        }
        Err(e) => tracing::warn!("adzan: gagal membaca jadwal sholat: {e:#}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day() -> AdzanDay {
        AdzanDay {
            subuh: "04:31".into(),
            dzuhur: "11:54".into(),
            ashar: "15:12".into(),
            maghrib: "17:48".into(),
            isya: "19:02".into(),
        }
    }

    #[test]
    fn qiroah_dikurangi_jeda_dan_dibatasi_nol() {
        assert_eq!(qiroah_time("04:31", 10), "04:21");
        assert_eq!(qiroah_time("00:05", 10), "00:00"); // tidak pindah hari
        assert_eq!(qiroah_time("00:00", 60), "00:00");
        assert_eq!(qiroah_time("bukan-jam", 10), "00:00");
        assert_eq!(qiroah_time("11:54", 30), "11:24");
    }

    #[test]
    fn rows_for_day_menghasilkan_sepuluh_baris() {
        let rows = rows_for_day(&day(), 10);
        assert_eq!(rows.len(), 10);
        assert_eq!(
            rows[0],
            (
                "qiroah:subuh".into(),
                "Qiroah Subuh".into(),
                "04:21".into(),
                10
            )
        );
        assert_eq!(
            rows[1],
            (
                "adzan:subuh".into(),
                "Adzan Subuh".into(),
                "04:31".into(),
                10
            )
        );
        // Qiroah Dzuhur berakhir tepat saat adzan Dzuhur (durasi = jeda).
        assert_eq!(
            rows[2],
            (
                "qiroah:dzuhur".into(),
                "Qiroah Dzuhur".into(),
                "11:44".into(),
                10
            )
        );
        assert_eq!(rows[3].2, "11:54");
        assert_eq!(rows[8].0, "qiroah:isya");
        assert_eq!(rows[9].0, "adzan:isya");
        assert_eq!(rows[9].2, "19:02");
    }

    #[test]
    fn parse_month_dari_respons_contoh() {
        let json = r#"{
            "code": 200,
            "status": "OK",
            "data": [
                {"timings": {"Fajr": "04:14 (WIB)", "Dhuhr": "11:59 (WIB)", "Asr": "15:19 (WIB)",
                 "Maghrib": "18:07 (WIB)", "Isha": "19:17 (WIB)"},
                 "date": {"gregorian": {"date": "27-12-2026"}}},
                {"timings": {"Fajr": "04:15 (WIB)", "Dhuhr": "11:59 (WIB)", "Asr": "15:20 (WIB)",
                 "Maghrib": "18:08 (WIB)", "Isha": "19:18 (WIB)"},
                 "date": {"gregorian": {"date": "28-12-2026"}}}
            ]
        }"#;
        let rows = parse_month(json).unwrap();
        assert_eq!(rows.len(), 2);
        let (d0, t0) = &rows[0];
        assert_eq!(d0.to_string(), "2026-12-27");
        assert_eq!(t0.subuh, "04:14");
        assert_eq!(t0.dzuhur, "11:59");
        assert_eq!(t0.isya, "19:17");
        assert_eq!(rows[1].0.to_string(), "2026-12-28");
    }

    #[test]
    fn parse_month_tolak_respons_gagal() {
        assert!(parse_month("bukan json").is_err());
        assert!(parse_month(r#"{"code":400,"status":"Bad Request"}"#).is_err());
        assert!(parse_month(r#"{"code":200,"data":[]}"#).is_err());
    }

    #[test]
    fn parse_search_mengambil_nama_dan_alamat() {
        let json = r#"[
            {"osm_type":"relation","type":"administrative","addresstype":"county",
             "name":"Nganjuk","display_name":"Nganjuk, Jawa Timur, Indonesia"},
            {"osm_type":"node","type":"city","addresstype":"city",
             "name":"Nganjuk","display_name":"Nganjuk, Jawa Timur, 64414, Indonesia"}
        ]"#;
        let s = parse_search(json).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].name, "Nganjuk");
        assert_eq!(s[0].display, "Nganjuk, Jawa Timur, Indonesia");
        assert_eq!(s[1].display, "Nganjuk, Jawa Timur, 64414, Indonesia");
    }

    #[test]
    fn parse_search_isi_alamat_bila_nama_kosong() {
        // Sebagian entri Nominatim tidak punya `name` → ambil segmen
        // pertama `display_name`.
        let json = r#"[{"display_name":"Kabupaten Nganjuk, Jawa Timur, Indonesia"}]"#;
        let s = parse_search(json).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].name, "Kabupaten Nganjuk");
    }

    #[test]
    fn parse_search_kosong_dan_rusak() {
        assert!(parse_search("[]").unwrap().is_empty());
        assert!(parse_search("bukan json").is_err());
        assert!(parse_search(r#"{"error":"not found"}"#).is_err());
        // Entri tanpa alamat dilewati, bukan error.
        assert!(parse_search(r#"[{"name":"X"}]"#).unwrap().is_empty());
    }

    /// Test jaringan — jalankan manual saat online:
    /// `cargo test -- --ignored adzan_search`
    #[test]
    #[ignore = "butuh jaringan internet"]
    fn adzan_search_kota_bebas() {
        let s = search_city("Nganjuk").expect("pencarian kota Nganjuk");
        assert!(!s.is_empty(), "minimal satu saran untuk Nganjuk");
        assert!(
            s.iter().any(|x| x.name.eq_ignore_ascii_case("Nganjuk")),
            "harus ada saran bernama Nganjuk: {s:?}"
        );
        assert!(
            search_city("ab").unwrap().is_empty(),
            "query <3 huruf dikosongkan"
        );
    }

    /// Test jaringan — jalankan manual saat online:
    /// `cargo test -- --ignored adzan_fetch`
    #[test]
    #[ignore = "butuh jaringan internet"]
    fn adzan_fetch_bulan_berjalan() {
        let now = chrono::Local::now();
        let rows = fetch_month("Jakarta", now.year(), now.month()).expect("unduh jadwal Jakarta");
        assert!(rows.len() >= 28, "bulan penuh: {}", rows.len());
        let today = now.date_naive();
        let hit = rows.iter().find(|(d, _)| *d == today);
        assert!(hit.is_some(), "hari ini harus ada datanya");
        let (_, t) = hit.unwrap();
        assert!(BellSchedule::parse_time(&t.subuh).is_some());
    }
}
