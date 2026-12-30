//! Smoke test DB + konfigurasi + logika jadwal (tanpa GUI/audio/display).

use chrono::Datelike;
use school_bell::config::AppConfig;
use school_bell::db::{Db, NewHistory, NewSchedule};
use school_bell::models::BellSchedule;
use school_bell::paths::Paths;
use school_bell::scheduler::next_bell_after;
use std::path::PathBuf;

fn tmpdir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("school-bell-test-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn seed_profile_dan_jadwal_aktif() {
    let dir = tmpdir("seed");
    let db = Db::open(&dir.join("school_bell.db")).unwrap();
    let profiles = db.list_profiles().unwrap();
    assert_eq!(profiles.len(), 1);
    assert!(profiles[0].is_active);
    let schedules = db.list_schedules(profiles[0].id).unwrap();
    assert_eq!(schedules.len(), 3);
    assert_eq!(schedules[0].time, "07:00");
    assert_eq!(schedules[0].days, vec![0, 1, 2, 3, 4]); // Senin-Jumat
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hanya_satu_profil_aktif() {
    let dir = tmpdir("active");
    let db = Db::open(&dir.join("school_bell.db")).unwrap();
    let p2 = db.create_profile("Libur", None, "#2196F3").unwrap();
    assert!(db.set_active_profile(p2).unwrap());
    let actives: Vec<_> = db
        .list_profiles()
        .unwrap()
        .into_iter()
        .filter(|p| p.is_active)
        .collect();
    assert_eq!(actives.len(), 1);
    assert_eq!(actives[0].id, p2);
    // DB dibuka ulang: seed tidak membuat profil kedua.
    drop(db);
    let db = Db::open(&dir.join("school_bell.db")).unwrap();
    assert_eq!(db.list_profiles().unwrap().len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn crud_jadwal_dan_riwayat() {
    let dir = tmpdir("crud");
    let db = Db::open(&dir.join("school_bell.db")).unwrap();
    let pid = db.list_profiles().unwrap()[0].id;
    let id = db
        .create_schedule(&NewSchedule {
            profile_id: pid,
            name: "Masuk kelas".into(),
            time: "07:00:00".into(),
            duration_minutes: 40,
            days: vec![0, 1],
            audio_file: None,
            is_active: true,
        })
        .unwrap();
    let list = db.list_schedules(pid).unwrap();
    let found = list.iter().find(|s| s.id == id).expect("jadwal baru ada");
    assert_eq!(found.time, "07:00"); // "07:00:00" dinormalisasi
    assert_eq!(found.days, vec![0, 1]);

    let mut edited = found.clone();
    edited.name = "Diedit".into();
    edited.time = "08:15".into();
    assert!(db.update_schedule(&edited).unwrap());
    let after = db.list_schedules(pid).unwrap();
    assert_eq!(after.iter().find(|s| s.id == id).unwrap().name, "Diedit");

    db.log_history(&NewHistory {
        schedule_id: Some(id),
        profile_name: Some("Reguler".into()),
        schedule_name: "Masuk kelas".into(),
        audio_played: Some("x.wav".into()),
        status: "SUCCESS".into(),
        error_message: None,
    })
    .unwrap();
    assert_eq!(db.list_history(10).unwrap().len(), 1);

    assert!(db.delete_schedule(id).unwrap());
    assert!(db.list_schedules(pid).unwrap().iter().all(|s| s.id != id));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn jam_tidak_valid_ditolak() {
    let dir = tmpdir("badtime");
    let db = Db::open(&dir.join("school_bell.db")).unwrap();
    let pid = db.list_profiles().unwrap()[0].id;
    let res = db.create_schedule(&NewSchedule {
        profile_id: pid,
        name: "X".into(),
        time: "25:99".into(),
        duration_minutes: 40,
        days: vec![0],
        audio_file: None,
        is_active: true,
    });
    assert!(res.is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bel_berikutnya_dan_due() {
    use chrono::TimeZone;
    let tz = chrono_tz::Asia::Jakarta;
    // Senin 06:30 -> berikutnya 07:00 hari yang sama.
    let monday_0630 = tz.with_ymd_and_hms(2026, 12, 21, 6, 30, 0).unwrap();
    assert_eq!(monday_0630.weekday(), chrono::Weekday::Mon);
    let schedules = vec![
        BellSchedule {
            id: 1,
            profile_id: 1,
            name: "Pelajaran 1".into(),
            time: "07:00".into(),
            duration_minutes: 40,
            days: vec![0, 1, 2, 3, 4],
            audio_file: None,
            is_active: true,
        },
        BellSchedule {
            id: 2,
            profile_id: 1,
            name: "Minggu".into(),
            time: "06:00".into(),
            duration_minutes: 40,
            days: vec![6],
            audio_file: None,
            is_active: false,
        },
    ];
    let holidays = std::collections::HashSet::new();
    let next = next_bell_after(&schedules, monday_0630, &holidays).unwrap();
    assert_eq!(next.name, "Pelajaran 1");
    assert_eq!(next.at.format("%H:%M").to_string(), "07:00");

    // Jumat 13:00 (setelah semua jadwal Jumat lewat) -> Senin 07:00.
    let friday_1300 = tz.with_ymd_and_hms(2026, 12, 25, 13, 0, 0).unwrap();
    assert_eq!(friday_1300.weekday(), chrono::Weekday::Fri);
    let next = next_bell_after(&schedules, friday_1300, &holidays).unwrap();
    assert_eq!(next.at.weekday(), chrono::Weekday::Mon);

    // Senin 2026-12-21 = libur -> lompat ke Selasa 07:00.
    let mut libur = std::collections::HashSet::new();
    libur.insert(chrono::NaiveDate::from_ymd_opt(2026, 12, 21).unwrap());
    let next = next_bell_after(&schedules, monday_0630, &libur).unwrap();
    assert_eq!(next.at.weekday(), chrono::Weekday::Tue);
    assert_eq!(next.at.format("%H:%M").to_string(), "07:00");

    assert!(schedules[0].is_due_on(0, "07:00"));
    assert!(!schedules[0].is_due_on(5, "07:00"));
    assert!(!schedules[1].is_due_on(6, "06:00")); // nonaktif
}

#[test]
fn config_default_autostart_aktif_dan_roundtrip() {
    let dir = tmpdir("config");
    let file = dir.join("config.json");
    let cfg = AppConfig::load(&file); // belum ada file -> default
    assert!(
        cfg.autostart,
        "default autostart harus true (syarat aplikasi)"
    );
    assert_eq!(cfg.timezone, "Asia/Jakarta");
    cfg.save(&file).unwrap();
    let loaded = AppConfig::load(&file);
    assert_eq!(loaded.volume, 80);
    assert!(loaded.autostart);
    // File v1 parsial (hanya field lama) tetap terbaca.
    std::fs::write(
        &file,
        r#"{"timezone":"Asia/Makassar","volume":55,"autostart":false}"#,
    )
    .unwrap();
    let loaded = AppConfig::load(&file);
    assert_eq!(loaded.timezone, "Asia/Makassar");
    assert_eq!(loaded.volume, 55);
    assert!(!loaded.autostart);
    assert_eq!(loaded.web_port, 5000);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn config_migrasi_centang_adzan_terpisah() {
    let dir = tmpdir("config-adzan");
    let file = dir.join("config.json");
    // Config lama: satu centang gabungan aktif → qiroah ikut menyala
    // supaya pengguna lama tidak kehilangan bel qiroah.
    std::fs::write(&file, r#"{"adzan_enabled":true}"#).unwrap();
    let cfg = AppConfig::load(&file);
    assert!(cfg.adzan_enabled);
    assert!(cfg.adzan_qiroah_enabled, "config lama harus ikut qiroah");
    // Config baru sudah punya kunci sendiri → nilai file dihormati.
    std::fs::write(
        &file,
        r#"{"adzan_enabled":true,"adzan_qiroah_enabled":false}"#,
    )
    .unwrap();
    let cfg = AppConfig::load(&file);
    assert!(cfg.adzan_enabled);
    assert!(!cfg.adzan_qiroah_enabled);
    // Install baru / fitur dimatikan → keduanya false.
    let cfg = AppConfig::load(&dir.join("tidak-ada.json"));
    assert!(!cfg.adzan_enabled && !cfg.adzan_qiroah_enabled);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn config_kota_bebas_dipertahankan_dan_label_ikut() {
    let dir = tmpdir("config-kota");
    let file = dir.join("config.json");
    // Kota di luar daftar `adzan::CITIES` tidak boleh dikembalikan ke
    // default — itu inti fitur form isian kota bebas.
    std::fs::write(&file, r#"{"adzan_city":"Nganjuk"}"#).unwrap();
    let cfg = AppConfig::load(&file);
    assert_eq!(cfg.adzan_city, "Nganjuk");
    assert_eq!(
        cfg.adzan_city_label, "Nganjuk",
        "label kosong ikut nama kota"
    );
    // Alamat lengkap dipisah: nama pendek untuk API, alamat untuk tampilan.
    std::fs::write(
        &file,
        r#"{"adzan_city":"Nganjuk","adzan_city_label":"Nganjuk, Jawa Timur, Indonesia"}"#,
    )
    .unwrap();
    let cfg = AppConfig::load(&file);
    assert_eq!(cfg.adzan_city, "Nganjuk");
    assert_eq!(cfg.adzan_city_label, "Nganjuk, Jawa Timur, Indonesia");
    // Label lama milik kota lain dibuang saat kota berganti.
    std::fs::write(
        &file,
        r#"{"adzan_city":"Surabaya","adzan_city_label":"Nganjuk, Jawa Timur, Indonesia"}"#,
    )
    .unwrap();
    let cfg = AppConfig::load(&file);
    assert_eq!(cfg.adzan_city_label, "Surabaya");
    // Teks alamat yang ditempel utuh ke config dibersihkan jadi nama
    // kota (Aladhan menolak alamat ber-koma).
    std::fs::write(
        &file,
        r#"{"adzan_city":" Nganjuk, Jawa Timur, Indonesia "}"#,
    )
    .unwrap();
    let cfg = AppConfig::load(&file);
    assert_eq!(cfg.adzan_city, "Nganjuk");
    // Config tanpa kota → default aplikasi.
    let cfg = AppConfig::load(&dir.join("tidak-ada.json"));
    assert_eq!(cfg.adzan_city, "Jakarta");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn paths_test_tidak_menyentuh_home() {
    let dir = tmpdir("paths");
    let paths = Paths::for_test(dir.clone());
    assert_eq!(paths.db_file(), dir.join("school_bell.db"));
    assert!(paths.portable);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn duplikat_profil_menyalin_jadwal_dan_nonaktif() {
    let dir = tmpdir("dup");
    let db = Db::open(&dir.join("school_bell.db")).unwrap();
    let orig = db.active_profile().unwrap().unwrap();
    let orig_scheds = db.list_schedules(orig.id).unwrap();
    assert!(!orig_scheds.is_empty());

    let copy_id = db.duplicate_profile(orig.id).unwrap().unwrap();
    assert_ne!(copy_id, orig.id);
    let profiles = db.list_profiles().unwrap();
    let copy = profiles.iter().find(|p| p.id == copy_id).unwrap();
    assert_eq!(copy.name, format!("{} (Salinan)", orig.name));
    assert!(!copy.is_active);
    assert_eq!(db.active_profile().unwrap().unwrap().id, orig.id);

    let copy_scheds = db.list_schedules(copy_id).unwrap();
    assert_eq!(copy_scheds.len(), orig_scheds.len());
    assert_eq!(copy_scheds[0].name, orig_scheds[0].name);
    assert_eq!(copy_scheds[0].time, orig_scheds[0].time);

    assert!(db.duplicate_profile(999_999).unwrap().is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn libur_ics_roundtrip_dan_ringkasan() {
    let dir = tmpdir("libur");
    let db = Db::open(&dir.join("school_bell.db")).unwrap();

    // Belum ada data -> ringkasan kosong.
    assert!(db.holiday_summary().unwrap().is_none());

    let rows = vec![
        (
            chrono::NaiveDate::from_ymd_opt(2026, 1, 1).unwrap(),
            "Tahun Baru".to_string(),
        ),
        (
            chrono::NaiveDate::from_ymd_opt(2026, 12, 25).unwrap(),
            "Natal".to_string(),
        ),
    ];
    assert_eq!(db.replace_source_holidays("ics", &rows).unwrap(), 2);

    // Rentang: jendela 8 hari hanya memuat tanggal di dalamnya.
    let win = db
        .holidays_between(
            chrono::NaiveDate::from_ymd_opt(2026, 12, 20).unwrap(),
            chrono::NaiveDate::from_ymd_opt(2026, 12, 27).unwrap(),
        )
        .unwrap();
    assert_eq!(win.len(), 1);
    assert_eq!(win[0].1, "Natal");

    let (n, from, until) = db.holiday_summary().unwrap().unwrap();
    assert_eq!(n, 2);
    assert_eq!(from.to_string(), "2026-01-01");
    assert_eq!(until.to_string(), "2026-12-25");

    // Sinkron ulang dengan sumber sama mengganti penuh (tidak menumpuk).
    let rows2 = vec![(
        chrono::NaiveDate::from_ymd_opt(2027, 1, 1).unwrap(),
        "Tahun Baru 2027".to_string(),
    )];
    db.replace_source_holidays("ics", &rows2).unwrap();
    assert_eq!(db.holiday_summary().unwrap().unwrap().0, 1);

    assert_eq!(db.clear_holidays().unwrap(), 1);
    assert!(db.holiday_summary().unwrap().is_none());
    let _ = std::fs::remove_dir_all(&dir);
}
