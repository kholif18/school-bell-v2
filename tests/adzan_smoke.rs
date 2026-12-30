//! Smoke test fitur qiroah + bel adzan tanpa jaringan:
//! data sholat disuntik ke DB → `adzan::tick` membuat 10 baris jadwal
//! di profil aktif → data berubah → jam baris diperbarui.

use chrono::Datelike;
use school_bell::adzan::{self, Tick};
use school_bell::models::AdzanDay;
use school_bell::paths::Paths;
use school_bell::state::AppState;
use std::sync::atomic::Ordering;

/// Nama baris yang dibuat fitur adzan (ditandai `adzan_tag` di DB —
/// model publik sengaja tidak membawa kolom internal itu).
fn is_adzan_name(name: &str) -> bool {
    name.starts_with("Qiroah ") || name.starts_with("Adzan ")
}

fn tmp_state(tag: &str) -> (std::sync::Arc<AppState>, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("school-bell-adzan-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let audio = school_bell::audio::spawn_audio_thread();
    let state = AppState::new(Paths::for_test(dir.clone()), audio).unwrap();
    (state, dir)
}

fn day(subuh: &str, dzuhur: &str) -> AdzanDay {
    AdzanDay {
        subuh: subuh.into(),
        dzuhur: dzuhur.into(),
        ashar: "15:19".into(),
        maghrib: "18:07".into(),
        isya: "19:17".into(),
    }
}

#[test]
fn tick_membuat_dan_memperbarui_baris_adzan() {
    let (state, dir) = tmp_state("tick");
    let profile = state.db.active_profile().unwrap().expect("profil aktif");
    let today = chrono::Local::now().date_naive();

    // 1. Data hari ini ada → tick membuat 10 baris qiroah/adzan
    //    (kedua centang aktif).
    state
        .db
        .replace_adzan_month(
            "Jakarta",
            today.year(),
            today.month(),
            &[(today, day("04:14", "11:59"))],
        )
        .unwrap();
    state.config.update(|c| {
        c.adzan_enabled = true;
        c.adzan_qiroah_enabled = true;
    });
    let cfg = state.config.get();
    let mut tick = Tick::new();
    adzan::tick(&state, &cfg, profile.id, today, 0, &mut tick);

    let rows = state.db.adzan_rows(profile.id).unwrap();
    assert_eq!(
        rows.len(),
        10,
        "harus ada 10 baris (qiroah+adzan × 5 waktu)"
    );
    let sched = state.db.list_schedules(profile.id).unwrap();
    let subuh_q = sched.iter().find(|s| s.name == "Qiroah Subuh").unwrap();
    let subuh_a = sched.iter().find(|s| s.name == "Adzan Subuh").unwrap();
    assert_eq!(subuh_q.time, "04:04", "qiroah = adzan − 10 menit");
    assert_eq!(subuh_a.time, "04:14");
    assert_eq!(subuh_q.days.len(), 7, "berlaku semua hari");
    assert!(subuh_q.is_active);

    // 2. Tick ulang dengan kondisi sama → tidak ada perubahan/bug dobel.
    adzan::tick(&state, &cfg, profile.id, today, 0, &mut tick);
    assert_eq!(state.db.adzan_rows(profile.id).unwrap().len(), 10);

    // 3. Data sholat berubah (kota/refresh harian) → jam diperbarui,
    //    jumlah baris tetap 10 dan pilihan audio guru tidak hilang.
    state
        .db
        .update_schedule(&school_bell::models::BellSchedule {
            audio_file: Some("/tmp/nada.mp3".into()),
            ..subuh_q.clone()
        })
        .unwrap();
    state
        .db
        .replace_adzan_month(
            "Jakarta",
            today.year(),
            today.month(),
            &[(today, day("04:20", "12:05"))],
        )
        .unwrap();
    state.adzan_rev.fetch_add(1, Ordering::SeqCst);
    adzan::tick(&state, &cfg, profile.id, today, 1, &mut tick);

    let sched = state.db.list_schedules(profile.id).unwrap();
    assert_eq!(sched.len(), 13, "10 baris adzan + 3 jadwal biasa tetap ada");
    let subuh_q = sched.iter().find(|s| s.name == "Qiroah Subuh").unwrap();
    assert_eq!(subuh_q.time, "04:10", "jam mengikuti data terbaru");
    assert_eq!(
        subuh_q.audio_file.as_deref(),
        Some("/tmp/nada.mp3"),
        "pilihan audio guru tetap tersimpan"
    );
    assert_eq!(
        sched
            .iter()
            .find(|s| s.name == "Adzan Dzuhur")
            .unwrap()
            .time,
        "12:05"
    );

    // 4. Fitur dimatikan → semua baris adzan terhapus, jadwal biasa aman.
    let before_manual = state
        .db
        .list_schedules(profile.id)
        .unwrap()
        .iter()
        .filter(|s| !is_adzan_name(&s.name))
        .count();
    let removed = state.db.delete_adzan_schedules().unwrap();
    assert_eq!(removed, 10);
    let after = state.db.list_schedules(profile.id).unwrap();
    assert_eq!(after.len(), before_manual);
    assert!(after.iter().all(|s| !is_adzan_name(&s.name)));

    let _ = std::fs::remove_dir_all(&dir);
}

/// Centang qiroah dan adzan dipecah: tick harus membuat/menghapus baris
/// per jenis sesuai centang, bukan selalu keduanya.
#[test]
fn tick_pisah_centang_qiroah_dan_adzan() {
    let (state, dir) = tmp_state("split");
    let profile = state.db.active_profile().unwrap().expect("profil aktif");
    let today = chrono::Local::now().date_naive();
    state
        .db
        .replace_adzan_month(
            "Jakarta",
            today.year(),
            today.month(),
            &[(today, day("04:14", "11:59"))],
        )
        .unwrap();

    // 1. Hanya bel adzan aktif → 5 baris adzan saja.
    state.config.update(|c| {
        c.adzan_enabled = true;
        c.adzan_qiroah_enabled = false;
    });
    let mut tick = Tick::new();
    let cfg = state.config.get();
    adzan::tick(&state, &cfg, profile.id, today, 0, &mut tick);
    let rows = state.db.adzan_rows(profile.id).unwrap();
    assert_eq!(rows.len(), 5, "hanya 5 baris adzan");
    assert!(rows.iter().all(|(_, t)| t.starts_with("adzan:")));

    // 2. Qiroah dinyalakan juga → bertambah menjadi 10 baris.
    state.config.update(|c| c.adzan_qiroah_enabled = true);
    let cfg = state.config.get();
    adzan::tick(&state, &cfg, profile.id, today, 1, &mut tick);
    let rows = state.db.adzan_rows(profile.id).unwrap();
    assert_eq!(rows.len(), 10, "qiroah + adzan");
    assert_eq!(
        rows.iter()
            .filter(|(_, t)| t.starts_with("qiroah:"))
            .count(),
        5
    );

    // 3. Qiroah dimatikan → baris qiroah terhapus, adzan tetap utuh.
    state.config.update(|c| c.adzan_qiroah_enabled = false);
    let cfg = state.config.get();
    adzan::tick(&state, &cfg, profile.id, today, 2, &mut tick);
    let rows = state.db.adzan_rows(profile.id).unwrap();
    assert_eq!(rows.len(), 5, "baris qiroah harus terhapus");
    assert!(rows.iter().all(|(_, t)| t.starts_with("adzan:")));
    let sched = state.db.list_schedules(profile.id).unwrap();
    assert!(sched.iter().any(|s| s.name == "Adzan Subuh"));
    assert!(!sched.iter().any(|s| s.name.starts_with("Qiroah ")));

    // 4. Keduanya mati → semua baris fitur terhapus (jalur tombol UI).
    state.config.update(|c| c.adzan_enabled = false);
    let cfg = state.config.get();
    adzan::tick(&state, &cfg, profile.id, today, 3, &mut tick);
    assert!(state.db.adzan_rows(profile.id).unwrap().is_empty());
    let sched = state.db.list_schedules(profile.id).unwrap();
    assert_eq!(sched.len(), 3, "3 jadwal biasa tidak tersentuh");

    let _ = std::fs::remove_dir_all(&dir);
}
