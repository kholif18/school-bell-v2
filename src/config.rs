//! Konfigurasi JSON user (`~/.config/school-bell/config.json`).
//!
//! Satu-satunya sumber kebenaran untuk setting yang bisa diubah dari UI.
//! Field hilang di file lama diisi default (serde) — file v1 Python yang
//! disalin manual tetap bisa dibaca sebatas field yang dikenal.

use anyhow::Context;
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    /// Nama zona waktu IANA, default `Asia/Jakarta` (sama seperti v1).
    #[serde(default = "default_timezone")]
    pub timezone: String,
    /// Volume bel 0..=100.
    #[serde(default = "default_volume")]
    pub volume: u8,
    /// `"dark"` atau `"light"`.
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Skala tampilan GUI (1.0 = 100%). Bawaan 85% agar pas di monitor
    /// kecil 1366×768; diubah dari Pengaturan → Tampilan.
    #[serde(default = "default_ui_scale")]
    pub ui_scale: f32,
    /// Autostart saat PC/user login — diterapkan ke
    /// `~/.config/autostart/school-bell.desktop`. Default `true`:
    /// aplikasi harus langsung siap membunyikan bel setelah PC dinyalakan,
    /// dan guru bisa mematikannya dari menu Pengaturan.
    #[serde(default = "default_true")]
    pub autostart: bool,
    /// Scheduler bel menyala/tidak (tombol Mulai/Berhenti di Dashboard).
    /// Beda dengan `autostart`: ini hanya status jalan saat aplikasi terbuka.
    #[serde(default = "default_true")]
    pub scheduler_running: bool,
    /// Web dashboard (axum) mendengarkan di LAN.
    #[serde(default = "default_true")]
    pub web_enabled: bool,
    #[serde(default = "default_web_host")]
    pub web_host: String,
    #[serde(default = "default_web_port")]
    pub web_port: u16,
    /// File audio untuk tombol "Bel Manual" (kosong = pakai default bel).
    #[serde(default)]
    pub manual_bell_audio: String,
    /// File audio untuk tombol "Bel Pulang" manual di halaman Schedules
    /// (kosong = ikut `manual_bell_audio`, lalu bel default).
    #[serde(default)]
    pub pulang_audio: String,
    /// Bel adzan (bunyi tepat masuk waktu sholat): jadwal sholat
    /// disinkron via internet (API Aladhan, metode Kemenag) untuk
    /// `adzan_city`. Terpisah dari qiroah supaya bisa dinyalakan sendiri.
    #[serde(default)]
    pub adzan_enabled: bool,
    /// Bel qiroah (mengaji beberapa menit sebelum adzan) — centang
    /// terpisah dari bel adzan (Pengaturan → Waktu Adzan & Qiroah).
    #[serde(default)]
    pub adzan_qiroah_enabled: bool,
    /// Kota jadwal sholat — **nama untuk API Aladhan**: salah satu dari
    /// `adzan::CITIES` **atau kota bebas hasil ketikan pengguna**
    /// (mis. "Nganjuk", lihat form isian di Pengaturan → Waktu Adzan &
    /// Qiroah). Hanya nama pendek yang dikirim; alamat lengkap
    /// disimpan terpisah di `adzan_city_label`.
    #[serde(default = "default_adzan_city")]
    pub adzan_city: String,
    /// Nama kota untuk **ditampilkan** — alamat lengkap hasil pilihan
    /// Nominatim (mis. "Nganjuk, Jawa Timur, Indonesia"). Kosong =
    /// tampilkan `adzan_city` apa adanya.
    #[serde(default)]
    pub adzan_city_label: String,
    /// Jeda qiroah sebelum adzan, menit (dibatasi 1..=60).
    #[serde(default = "default_adzan_qiroah")]
    pub adzan_qiroah_minutes: u8,
    /// URL kalender libur format `.ics` — disinkron manual dari
    /// Pengaturan → Data dan hari libur; tanggal libur hasil sinkron
    /// dilewati scheduler (bel tidak berbunyi). Kosong = tanpa sinkron.
    #[serde(default)]
    pub holiday_ics_url: String,
    /// Rentang aktivasi profil bertanggal (halaman Profil): profil
    /// `profile_range_profile_id` dipakai dari `profile_range_from`
    /// sampai `profile_range_until` (inklusif, "YYYY-MM-DD"); setelah
    /// itu scheduler mengembalikan ke `profile_range_fallback_id`
    /// (profil aktif sebelum rentang) dan membersihkan rentang.
    /// Kosong/0 = tidak ada rentang berjalan.
    #[serde(default)]
    pub profile_range_from: String,
    #[serde(default)]
    pub profile_range_until: String,
    #[serde(default)]
    pub profile_range_profile_id: i64,
    #[serde(default)]
    pub profile_range_fallback_id: i64,
    /// Ukuran jendela terakhir (piksel logis OS, sebelum zoom `ui_scale`)
    /// dari resize user; 0 = belum pernah disimpan, pakai ukuran awal default.
    #[serde(default)]
    pub window_width: f32,
    #[serde(default)]
    pub window_height: f32,
    /// Aksi tombol tutup window (X): `"tanya"` (popup selalu),
    /// `"tray"` (sembunyi ke tray), atau `"keluar"` (dialog konfirmasi
    /// keluar). Diubah dari popup close (centang "Ingat pilihan ini")
    /// atau Pengaturan → Perilaku Window. Default `"tanya"` supaya
    /// guru awam tidak kehilangan aplikasi tanpa sengaja.
    #[serde(default = "default_perilaku_tutup")]
    pub perilaku_tutup: String,
}

fn default_timezone() -> String {
    "Asia/Jakarta".to_string()
}
fn default_volume() -> u8 {
    80
}
fn default_theme() -> String {
    "dark-v1".to_string()
}

fn default_ui_scale() -> f32 {
    0.85
}
fn default_true() -> bool {
    true
}
fn default_web_host() -> String {
    "0.0.0.0".to_string()
}
fn default_web_port() -> u16 {
    5000
}
fn default_adzan_city() -> String {
    "Jakarta".to_string()
}
fn default_adzan_qiroah() -> u8 {
    10
}
fn default_perilaku_tutup() -> String {
    "tanya".to_string()
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            timezone: default_timezone(),
            volume: default_volume(),
            theme: default_theme(),
            ui_scale: default_ui_scale(),
            autostart: true,
            scheduler_running: true,
            // Dashboard web nonaktif pada install baru (privasi + hemat
            // port); diaktifkan dari Pengaturan tanpa restart.
            web_enabled: false,
            web_host: default_web_host(),
            web_port: default_web_port(),
            manual_bell_audio: String::new(),
            pulang_audio: String::new(),
            adzan_enabled: false,
            adzan_qiroah_enabled: false,
            adzan_city: default_adzan_city(),
            adzan_city_label: String::new(),
            adzan_qiroah_minutes: default_adzan_qiroah(),
            holiday_ics_url: String::new(),
            profile_range_from: String::new(),
            profile_range_until: String::new(),
            profile_range_profile_id: 0,
            profile_range_fallback_id: 0,
            window_width: 0.0,
            window_height: 0.0,
            perilaku_tutup: default_perilaku_tutup(),
        }
    }
}

impl AppConfig {
    pub fn load(file: &Path) -> Self {
        if let Ok(text) = std::fs::read_to_string(file) {
            if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&text) {
                // Migrasi config lama: dulu ada satu centang gabungan
                // "qiroah & bel adzan" (`adzan_enabled`) yang kini dipecah
                // dua. Bila kunci barunya belum ada di file, qiroah ikut
                // menyala supaya pengguna lama tidak kehilangan bel qiroah.
                let raw: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
                if raw.get("adzan_qiroah_enabled").is_none()
                    && raw.get("adzan_enabled").and_then(|v| v.as_bool()) == Some(true)
                {
                    cfg.adzan_qiroah_enabled = true;
                }
                return cfg.clamped();
            }
            tracing::warn!(
                "config.json tidak valid, memakai default: {}",
                file.display()
            );
        }
        Self::default()
    }

    pub fn save(&self, file: &Path) -> anyhow::Result<()> {
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(&self.clone().clamped())
            .context("serialisasi config gagal")?;
        std::fs::write(file, text).with_context(|| format!("menulis {}", file.display()))?;
        Ok(())
    }

    /// Hapus rentang tanggal profil berjalan (dipakai scheduler saat
    /// rentang berakhir dan GUI saat pengguna mengganti profil manual).
    pub fn clear_profile_range(&mut self) {
        self.profile_range_from.clear();
        self.profile_range_until.clear();
        self.profile_range_profile_id = 0;
        self.profile_range_fallback_id = 0;
    }

    /// Rentang tanggal ter-parse (from, until); `None` bila tidak ada
    /// rentang atau formatnya tidak valid.
    pub fn profile_range_dates(&self) -> Option<(chrono::NaiveDate, chrono::NaiveDate)> {
        if self.profile_range_profile_id == 0 {
            return None;
        }
        let from = chrono::NaiveDate::parse_from_str(&self.profile_range_from, "%Y-%m-%d").ok()?;
        let until =
            chrono::NaiveDate::parse_from_str(&self.profile_range_until, "%Y-%m-%d").ok()?;
        (from <= until).then_some((from, until))
    }

    pub fn clamped(mut self) -> Self {
        self.volume = self.volume.min(100);
        self.ui_scale = self.ui_scale.clamp(0.70, 1.10);
        if self.profile_range_profile_id != 0 && self.profile_range_dates().is_none() {
            self.clear_profile_range();
        }
        if !(300.0..=4000.0).contains(&self.window_width)
            || !(200.0..=3000.0).contains(&self.window_height)
        {
            self.window_width = 0.0;
            self.window_height = 0.0;
        }
        if !matches!(self.theme.as_str(), "dark" | "dark-v1" | "light") {
            self.theme = "dark-v1".to_string();
        }
        if !matches!(self.perilaku_tutup.as_str(), "tanya" | "tray" | "keluar") {
            self.perilaku_tutup = default_perilaku_tutup();
        }
        self.adzan_qiroah_minutes = self.adzan_qiroah_minutes.clamp(1, 60);
        // Kota bebas diperbolehkan (form isian di Pengaturan → Waktu
        // Adzan & Qiroah), tapi tetap dibersihkan: hanya **nama kota**
        // yang dikirim ke Aladhan — alamat lengkap ber-koma tidak
        // dikenali geocoding API-nya (diuji: "Nganjuk, Jawa Timur,
        // Indonesia" → 503, "Nganjuk" → 200).
        self.adzan_city = self
            .adzan_city
            .trim()
            .split(',')
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        if self.adzan_city.is_empty() {
            self.adzan_city = default_adzan_city();
        }
        if self.adzan_city.chars().count() > 64 {
            self.adzan_city = self.adzan_city.chars().take(64).collect();
        }
        // Alamat lengkap hanya valid bila benar milik kota di atas —
        // selain itu ikut kota (mis. user memilih kota lain dari daftar).
        self.adzan_city_label = self.adzan_city_label.trim().to_string();
        if self.adzan_city_label.is_empty() || !self.adzan_city_label.starts_with(&self.adzan_city)
        {
            self.adzan_city_label = self.adzan_city.clone();
        }
        if self.tz().is_err() {
            self.timezone = default_timezone();
        }
        if self.web_port == 0 {
            self.web_port = default_web_port();
        }
        self
    }

    /// Zona waktu ter-parse. Bila string di config rusak -> UTC (tidak crash).
    pub fn tz(&self) -> Result<Tz, chrono_tz::ParseError> {
        self.timezone.parse::<Tz>()
    }

    pub fn tz_or_utc(&self) -> Tz {
        self.tz().unwrap_or(chrono_tz::UTC)
    }
}

/// Config terbungkus `Mutex` — dibaca/ditulis GUI, scheduler, dan web.
pub struct SharedConfig {
    inner: Mutex<AppConfig>,
    file: std::path::PathBuf,
}

impl SharedConfig {
    pub fn load(file: &Path) -> Self {
        Self {
            inner: Mutex::new(AppConfig::load(file)),
            file: file.to_path_buf(),
        }
    }

    pub fn get(&self) -> AppConfig {
        self.inner.lock().expect("config lock beracun").clone()
    }

    pub fn update(&self, mutate: impl FnOnce(&mut AppConfig)) -> AppConfig {
        let cfg = {
            let mut guard = self.inner.lock().expect("config lock beracun");
            mutate(&mut guard);
            *guard = guard.clone().clamped();
            guard.clone()
        };
        if let Err(e) = cfg.save(&self.file) {
            tracing::error!("gagal menyimpan config: {e:#}");
        }
        cfg
    }

    /// Muat ulang cache dari file. Dipakai proses induk tray untuk
    /// mengikuti perubahan config dari proses GUI anak (dan
    /// sebaliknya). Hanya mengganti cache bila file terbaca valid,
    /// supaya race dengan penulis lain tidak mereset ke default.
    pub fn reload_from_disk(&self) {
        if let Ok(text) = std::fs::read_to_string(&self.file) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&text) {
                let mut guard = self.inner.lock().expect("config lock beracun");
                *guard = cfg.clamped();
            }
        }
    }

    pub fn file(&self) -> &Path {
        &self.file
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rentang_valid_dipertahankan() {
        let c = AppConfig {
            profile_range_from: "2026-01-05".to_string(),
            profile_range_until: "2026-01-09".to_string(),
            profile_range_profile_id: 3,
            ..Default::default()
        }
        .clamped();
        assert_eq!(c.profile_range_profile_id, 3);
        assert!(c.profile_range_dates().is_some());
    }

    #[test]
    fn ukuran_window_invalid_dibersihkan() {
        let c = AppConfig {
            window_width: 50.0,
            window_height: 99999.0,
            ..Default::default()
        }
        .clamped();
        assert_eq!(c.window_width, 0.0);
        assert_eq!(c.window_height, 0.0);
        let c = AppConfig {
            window_width: 1280.0,
            window_height: 800.0,
            ..Default::default()
        }
        .clamped();
        assert_eq!(c.window_width, 1280.0);
        assert_eq!(c.window_height, 800.0);
    }

    #[test]
    fn perilaku_tutup_default_dan_invalid() {
        // File lama tanpa field ini terbaca sebagai "tanya".
        let c: AppConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(c.perilaku_tutup, "tanya");
        assert_eq!(AppConfig::default().perilaku_tutup, "tanya");
        for ok in ["tanya", "tray", "keluar"] {
            let c = AppConfig {
                perilaku_tutup: ok.to_string(),
                ..Default::default()
            }
            .clamped();
            assert_eq!(c.perilaku_tutup, ok);
        }
        let c = AppConfig {
            perilaku_tutup: "ngawur".to_string(),
            ..Default::default()
        }
        .clamped();
        assert_eq!(
            c.perilaku_tutup, "tanya",
            "nilai asing harus kembali ke tanya"
        );
    }

    #[test]
    fn rentang_invalid_dibersihkan() {
        let c = AppConfig {
            profile_range_from: "2026-13-40".to_string(),
            profile_range_until: "2026-01-09".to_string(),
            profile_range_profile_id: 3,
            ..Default::default()
        }
        .clamped();
        assert_eq!(c.profile_range_profile_id, 0);
        assert!(c.profile_range_from.is_empty());
        assert!(c.profile_range_dates().is_none());
    }
}
