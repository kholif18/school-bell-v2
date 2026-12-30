//! Mesin jadwal bel — thread yang memeriksa DB profil aktif setiap 500 ms.
//!
//! Penyederhanaan dari APScheduler v1: tidak ada daftar job yang di-cache;
//! setiap tick membaca jadwal aktif terbaru, jadi CRUD dari GUI/web langsung
//! berlaku tanpa reload. Anti dobel-bunyi: satu jadwal hanya berbunyi sekali
//! per menit (`schedule_id + tanggal + HH:MM`).

use crate::models::{BellSchedule, DAY_NAMES_LONG};
use crate::state::AppState;
use chrono::{Datelike, Local, TimeZone, Timelike};
use std::collections::HashSet;

/// Hari dari `chrono::Weekday` (Mon=0) ke konvensi DB v1 (Senin=0 … Minggu=6).
pub fn weekday_mon0(now_weekday: chrono::Weekday) -> u8 {
    now_weekday.num_days_from_monday() as u8
}

/// Tanggal libur dari DB pada jendela `days` hari ke depan — bahan
/// `next_bell_after`; gagal baca DB dianggap tanpa libur (fail-open,
/// bel tetap berbunyi daripada berhenti total karena error baca).
pub fn holiday_dates(
    db: &crate::db::Db,
    from: chrono::NaiveDate,
    days: i64,
) -> HashSet<chrono::NaiveDate> {
    db.holidays_between(from, from + chrono::Duration::days(days))
        .unwrap_or_default()
        .into_iter()
        .map(|(d, _)| d)
        .collect()
}

/// Jadwal berikutnya setelah `now` (hari ini bila masih akan datang, else
/// hari-hari berikutnya dalam 7 hari). Tanggal dalam `holidays` dilewati
/// (libur/merah: bel tidak berbunyi, NEXT BELL lompat ke hari kerja
/// berikutnya). Murni & bisa ditest tanpa thread.
pub fn next_bell_after(
    schedules: &[BellSchedule],
    now: chrono::DateTime<chrono_tz::Tz>,
    holidays: &HashSet<chrono::NaiveDate>,
) -> Option<NextBell> {
    let today_dow = weekday_mon0(now.weekday());
    let mut best: Option<NextBell> = None;
    for offset in 0..8i64 {
        let date = now.date_naive() + chrono::Duration::days(offset);
        if holidays.contains(&date) {
            // Libur: jangan kandidatkan tanggal ini, lanjut hari berikutnya
            // (break di bawah juga sengaja dilewati agar pencarian lanjut).
            continue;
        }
        let dow = ((today_dow as i64 + offset) % 7) as u8;
        for s in schedules
            .iter()
            .filter(|s| s.is_active && s.days.contains(&dow))
        {
            let Some((h, m)) = BellSchedule::parse_time(&s.time) else {
                continue;
            };
            let Some(dt) = now
                .timezone()
                .from_local_datetime(&date.and_hms_opt(h, m, 0)?)
                .single()
            else {
                continue;
            };
            if dt <= now {
                continue;
            }
            let cand = NextBell {
                schedule_id: s.id,
                name: s.name.clone(),
                at: dt,
            };
            if best.as_ref().is_none_or(|b| cand.at < b.at) {
                best = Some(cand);
            }
        }
        if best.is_some() && offset >= 1 {
            break; // semua kandidat hari ini & besok sudah dibandingkan
        }
        if best.is_some() {
            break;
        }
    }
    best
}

#[derive(Debug, Clone)]
pub struct NextBell {
    pub schedule_id: i64,
    pub name: String,
    pub at: chrono::DateTime<chrono_tz::Tz>,
}

impl NextBell {
    pub fn label(&self) -> String {
        let day = DAY_NAMES_LONG[weekday_mon0(self.at.weekday()) as usize];
        format!(
            "{} {} pukul {}",
            day,
            self.at.date_naive(),
            self.at.format("%H:%M")
        )
    }
}

pub fn spawn_scheduler(state: std::sync::Arc<AppState>) -> std::thread::JoinHandle<()> {
    std::thread::Builder::new()
        .name("school-bell-scheduler".to_string())
        .spawn(move || scheduler_loop(state))
        .expect("gagal membuat thread scheduler")
}

/// Terapkan rentang tanggal profil (halaman Profil): selama rentang
/// profil rentang yang aktif; setelah berakhir kembali otomatis ke
/// profil fallback (profil aktif sebelum rentang) dan rentang dibersihkan.
fn apply_profile_range(state: &AppState, cfg: &crate::config::AppConfig, today: chrono::NaiveDate) {
    let Some((from, until)) = cfg.profile_range_dates() else {
        return;
    };
    let target_id = cfg.profile_range_profile_id;
    let profiles = state.db.list_profiles().unwrap_or_default();
    if profiles.is_empty() {
        return;
    }
    let exists = |id: i64| profiles.iter().any(|pr| pr.id == id);
    let active_id = profiles.iter().find(|pr| pr.is_active).map(|pr| pr.id);
    if today >= from && today <= until {
        if !exists(target_id) {
            state.config.update(|c| c.clear_profile_range());
            return;
        }
        if active_id != Some(target_id) && state.db.set_active_profile(target_id).is_ok() {
            tracing::info!("rentang tanggal: profil {target_id} diaktifkan ({from} s.d. {until})");
            if let Some(prev) = active_id {
                if prev != target_id
                    && (cfg.profile_range_fallback_id == 0
                        || cfg.profile_range_fallback_id == target_id)
                {
                    state.config.update(|c| c.profile_range_fallback_id = prev);
                }
            }
        }
    } else if today > until {
        let target = if cfg.profile_range_fallback_id != 0
            && cfg.profile_range_fallback_id != target_id
            && exists(cfg.profile_range_fallback_id)
        {
            cfg.profile_range_fallback_id
        } else {
            profiles.first().map(|pr| pr.id).unwrap_or(0)
        };
        if target != 0 && active_id != Some(target) && state.db.set_active_profile(target).is_ok() {
            tracing::info!("rentang tanggal berakhir: kembali ke profil {target}");
        }
        state.config.update(|c| c.clear_profile_range());
    }
}

/// Kunci anti-dobel bunyi: `tanggal + id + jam`. **Tanggal wajib di
/// depan** — pembersihan harian memakai `fired.retain(|k|
/// k.starts_with(&today))`, dan bila urutannya id-dulu (format lama
/// `id:tanggal:jam`) penanda selalu terhapus tiap tick sehingga bel
/// berbunyi terus 2x/detik selama satu menit penuh.
fn fired_key(schedule_id: i64, today: &str, hhmm: &str) -> String {
    format!("{today}:{schedule_id}:{hhmm}")
}

fn scheduler_loop(state: std::sync::Arc<AppState>) {
    use std::collections::HashSet;
    let mut fired: HashSet<String> = HashSet::new();
    // Pemeriksaan fitur qiroah/adzan (lihat `adzan::tick`).
    let mut adzan_tick = crate::adzan::Tick::new();
    // Tanggal libur terakhir yang sudah dilog — satu log per hari, bukan
    // tiap tick (loop jalan 2×/detik).
    let mut holiday_logged: Option<chrono::NaiveDate> = None;
    loop {
        std::thread::sleep(std::time::Duration::from_millis(500));
        let cfg = state.config.get();
        let tz = cfg.tz_or_utc();
        let now = Local::now().with_timezone(&tz);
        let today_nd = now.date_naive();
        apply_profile_range(&state, &cfg, today_nd);
        if !cfg.scheduler_running {
            state.set_next_bell(None);
            state.db.set_scheduler_state(false, None);
            continue;
        }
        let dow = weekday_mon0(now.weekday());
        let hhmm = format!("{:02}:{:02}", now.hour(), now.minute());
        let today = today_nd.to_string();

        // Bersihkan penanda hari kemarin agar set tidak membesar terus.
        fired.retain(|k| k.starts_with(&today));

        let Ok(Some(profile)) = state.db.active_profile() else {
            state.set_next_bell(None);
            continue;
        };
        let schedules = state.db.list_schedules(profile.id).unwrap_or_default();

        // Qiroah & adzan: buat/perbarui baris jadwal otomatis dan
        // pastikan data sholat hari ini tersedia (sinkron bila kosong).
        // Jalan bila salah satu centang aktif; sebelum cek libur supaya
        // jam tetap diperbarui walau libur.
        if cfg.adzan_enabled || cfg.adzan_qiroah_enabled {
            crate::adzan::tick(
                &state,
                &cfg,
                profile.id,
                today_nd,
                now.minute() as u8,
                &mut adzan_tick,
            );
        }

        // Libur (sinkron kalender .ics): jendela 8 hari dipakai untuk
        // NEXT BELL dan cek hari ini.
        let holiday_rows = state
            .db
            .holidays_between(today_nd, today_nd + chrono::Duration::days(7))
            .unwrap_or_default();
        let holiday_today = holiday_rows
            .iter()
            .find(|(d, _)| *d == today_nd)
            .map(|(_, n)| n.clone());
        let holiday_set: HashSet<chrono::NaiveDate> =
            holiday_rows.into_iter().map(|(d, _)| d).collect();

        // Update bel berikutnya untuk Dashboard UI.
        let next = next_bell_after(&schedules, now, &holiday_set);
        state.set_next_bell(next.clone());
        state
            .db
            .set_scheduler_state(true, next.as_ref().map(|n| n.at.to_rfc3339()));

        if let Some(name) = holiday_today {
            if holiday_logged != Some(today_nd) {
                tracing::info!("hari libur {today_nd} ({name}): bel jadwal dilewati hari ini");
                holiday_logged = Some(today_nd);
            }
            continue; // tanggal merah: tidak ada bel terjadwal hari ini
        }
        for s in schedules.iter().filter(|s| s.is_due_on(dow, &hhmm)) {
            let key = fired_key(s.id, &today, &hhmm);
            if !fired.insert(key) {
                continue;
            }
            state.ring_schedule(s, &profile.name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Simulasi loop scheduler:60 detik × 2 tick/detik pada menit yang
    /// sama harus menghasilkan **tepat satu** bunyi; menit berganti
    /// boleh bunyi lagi; tanggal berganti penanda lama ikut terhapus.
    #[test]
    fn anti_dobel_bel_bunyi_sekali_per_menit() {
        let today = "2026-12-29";
        let mut fired: HashSet<String> = HashSet::new();
        let mut bunyi = 0;

        for _ in 0..120 {
            fired.retain(|k| k.starts_with(today));
            if fired.insert(fired_key(3, today, "12:00")) {
                bunyi += 1;
            }
        }
        assert_eq!(bunyi, 1, "bel harus berbunyi sekali, bukan tiap tick");

        // Menit berikutnya: kunci berbeda → berbunyi sekali lagi.
        if fired.insert(fired_key(3, today, "12:01")) {
            bunyi += 1;
        }
        assert_eq!(bunyi, 2);

        // Ganti tanggal: penanda kemarin dibersihkan, siap untuk besok.
        fired.retain(|k| k.starts_with("2026-12-30"));
        assert!(fired.is_empty());

        // Kunci benar-benar diawali tanggal (invariant pembersihan).
        assert!(fired_key(3, today, "12:00").starts_with(today));
    }
}
