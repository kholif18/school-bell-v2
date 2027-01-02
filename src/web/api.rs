//! Handler REST API. Response selalu `{ "ok": bool, "data": … }` atau
//! `{ "ok": false, "error": "…" }` (format Flask v1 dipertahankan).

use crate::db::NewSchedule;
use crate::models::{BellSchedule, Profile};
use crate::state::AppState;
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Json},
    routing::{get, post},
    Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

type ApiResult = Result<Json<Value>, (StatusCode, Json<Value>)>;

fn ok(data: Value) -> ApiResult {
    Ok(Json(json!({ "ok": true, "data": data })))
}

fn err(status: StatusCode, msg: impl std::fmt::Display) -> ApiResult {
    Err((
        status,
        Json(json!({ "ok": false, "error": msg.to_string() })),
    ))
}

pub fn router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/favicon.ico", get(favicon))
        .route("/api/status", get(status))
        .route("/api/start", post(start))
        .route("/api/stop", post(stop))
        .route("/api/test-bell", post(test_bell))
        .route("/api/stop-bell", post(stop_bell))
        .route("/api/profiles", get(list_profiles).post(create_profile))
        .route("/api/profiles/{id}/activate", post(activate_profile))
        .route(
            "/api/profiles/{id}",
            axum::routing::delete(delete_profile).put(rename_profile),
        )
        .route("/api/schedules", get(list_schedules).post(create_schedule))
        .route(
            "/api/schedules/{id}",
            axum::routing::delete(delete_schedule).put(update_schedule),
        )
        .route("/api/history", get(history))
        .route("/api/settings", get(get_settings).post(update_settings))
        .with_state(state)
}

async fn index() -> impl IntoResponse {
    axum::response::Html(include_str!("index.html"))
}

/// Favicon dashboard: ikon aplikasi yang sama dengan launcher/tray.
async fn favicon() -> impl IntoResponse {
    (
        [("content-type", "image/png")],
        include_bytes!("../../assets/icons/schoolbell.png").as_slice(),
    )
}

async fn status(State(state): State<Arc<AppState>>) -> ApiResult {
    let cfg = state.config();
    let next = state.next_bell();
    ok(json!({
        "running": cfg.scheduler_running,
        "timezone": cfg.timezone,
        "active_profile": state.active_profile_name(),
        "next_bell": next.as_ref().map(|n| json!({
            "id": n.schedule_id, "name": n.name, "at": n.at.to_rfc3339(), "label": n.label(),
        })),
        "last_rung": state.last_rung().map(|(name, at)| json!({ "name": name, "at": at })),
        "volume": cfg.volume,
        "autostart": cfg.autostart,
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

async fn start(State(state): State<Arc<AppState>>) -> ApiResult {
    state.config.update(|c| c.scheduler_running = true);
    ok(json!({ "state": "started" }))
}

async fn stop(State(state): State<Arc<AppState>>) -> ApiResult {
    state.config.update(|c| c.scheduler_running = false);
    ok(json!({ "state": "stopped" }))
}

#[derive(Deserialize, Default)]
struct TestBellBody {
    audio_file: Option<String>,
}

async fn test_bell(
    State(state): State<Arc<AppState>>,
    body: Option<Json<TestBellBody>>,
) -> ApiResult {
    let audio = body.and_then(|Json(b)| b.audio_file);
    state.ring_manual("Bel Manual (Web)", audio.as_deref());
    ok(json!({ "message": "test bell triggered" }))
}

async fn stop_bell(State(state): State<Arc<AppState>>) -> ApiResult {
    state.audio.stop();
    ok(json!({ "message": "Bell stopped" }))
}

async fn list_profiles(State(state): State<Arc<AppState>>) -> ApiResult {
    match state.db.list_profiles() {
        Ok(list) => ok(json!(list.iter().map(profile_json).collect::<Vec<_>>())),
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

fn profile_json(p: &Profile) -> Value {
    json!({ "id": p.id, "name": p.name, "description": p.description,
            "color": p.color, "is_active": p.is_active })
}

#[derive(Deserialize)]
struct CreateProfileBody {
    name: String,
    description: Option<String>,
    color: Option<String>,
}

async fn create_profile(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CreateProfileBody>,
) -> ApiResult {
    if body.name.trim().is_empty() {
        return err(StatusCode::BAD_REQUEST, "nama profil wajib diisi");
    }
    match state.db.create_profile(
        body.name.trim(),
        body.description.as_deref(),
        body.color.as_deref().unwrap_or("#4CAF50"),
    ) {
        Ok(id) => ok(json!({ "id": id })),
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

async fn activate_profile(State(state): State<Arc<AppState>>, Path(id): Path<i64>) -> ApiResult {
    match state.db.set_active_profile(id) {
        Ok(true) => ok(json!({ "id": id, "is_active": true })),
        Ok(false) => err(StatusCode::NOT_FOUND, "profil tidak ditemukan"),
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

async fn delete_profile(State(state): State<Arc<AppState>>, Path(id): Path<i64>) -> ApiResult {
    match state.db.delete_profile(id) {
        Ok(true) => ok(json!({ "deleted": id })),
        Ok(false) => err(StatusCode::NOT_FOUND, "profil tidak ditemukan"),
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

fn schedule_json(s: &BellSchedule) -> Value {
    json!({ "id": s.id, "profile_id": s.profile_id, "name": s.name, "time": s.time,
            "duration_minutes": s.duration_minutes,
            "days": s.days, "audio_file": s.audio_file, "is_active": s.is_active })
}

async fn list_schedules(
    State(state): State<Arc<AppState>>,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult {
    let profile_id = match q.get("profile_id").and_then(|v| v.parse::<i64>().ok()) {
        Some(id) => id,
        None => match state.db.active_profile() {
            Ok(Some(p)) => p.id,
            _ => return ok(json!([])),
        },
    };
    match state.db.list_schedules(profile_id) {
        Ok(list) => ok(json!(list.iter().map(schedule_json).collect::<Vec<_>>())),
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
struct CreateScheduleBody {
    profile_id: i64,
    name: String,
    time: String,
    #[serde(default = "default_duration")]
    duration_minutes: i32,
    #[serde(default = "default_days")]
    days: Vec<u8>,
    audio_file: Option<String>,
    #[serde(default = "default_true")]
    is_active: bool,
}

fn default_duration() -> i32 {
    40
}
fn default_days() -> Vec<u8> {
    vec![0, 1, 2, 3, 4]
}
fn default_true() -> bool {
    true
}

fn bad_request(msg: &str) -> (StatusCode, Json<Value>) {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({ "ok": false, "error": msg })),
    )
}

fn validasi_jadwal(
    name: &str,
    days: Vec<u8>,
    duration: i32,
) -> Result<(String, Vec<u8>), (StatusCode, Json<Value>)> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(bad_request("nama jadwal wajib diisi"));
    }
    if !(1..=600).contains(&duration) {
        return Err(bad_request("menit harus antara 1 sampai 600, contoh 40"));
    }
    let days: Vec<u8> = days.into_iter().filter(|d| *d <= 6).collect();
    if days.is_empty() {
        return Err(bad_request("pilih minimal satu hari"));
    }
    Ok((name, days))
}

async fn create_schedule(
    State(state): State<Arc<AppState>>,
    Json(body): Json<CreateScheduleBody>,
) -> ApiResult {
    let (name, days) = validasi_jadwal(&body.name, body.days, body.duration_minutes)?;
    match state.db.create_schedule(&NewSchedule {
        profile_id: body.profile_id,
        name,
        time: body.time,
        duration_minutes: body.duration_minutes,
        days,
        audio_file: body.audio_file.filter(|s| !s.trim().is_empty()),
        is_active: body.is_active,
    }) {
        Ok(id) => ok(json!({ "id": id })),
        Err(e) => err(StatusCode::BAD_REQUEST, e),
    }
}

#[derive(Deserialize)]
struct UpdateScheduleBody {
    name: String,
    time: String,
    #[serde(default = "default_duration")]
    duration_minutes: i32,
    #[serde(default = "default_days")]
    days: Vec<u8>,
    audio_file: Option<String>,
    #[serde(default = "default_true")]
    is_active: bool,
}

async fn update_schedule(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Json(body): Json<UpdateScheduleBody>,
) -> ApiResult {
    let (name, days) = validasi_jadwal(&body.name, body.days, body.duration_minutes)?;
    let existing = match state.db.get_schedule(id) {
        Ok(Some(s)) => s,
        Ok(None) => return err(StatusCode::NOT_FOUND, "jadwal tidak ditemukan"),
        Err(e) => return err(StatusCode::INTERNAL_SERVER_ERROR, e),
    };
    let sched = BellSchedule {
        id,
        profile_id: existing.profile_id,
        name,
        time: body.time,
        duration_minutes: body.duration_minutes,
        days,
        audio_file: body.audio_file.filter(|s| !s.trim().is_empty()),
        is_active: body.is_active,
    };
    match state.db.update_schedule(&sched) {
        Ok(true) => ok(schedule_json(&sched)),
        Ok(false) => err(StatusCode::NOT_FOUND, "jadwal tidak ditemukan"),
        Err(e) => err(StatusCode::BAD_REQUEST, e),
    }
}

#[derive(Deserialize)]
struct RenameProfileBody {
    name: String,
}

async fn rename_profile(
    State(state): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Json(body): Json<RenameProfileBody>,
) -> ApiResult {
    if body.name.trim().is_empty() {
        return err(StatusCode::BAD_REQUEST, "nama profil wajib diisi");
    }
    match state.db.rename_profile(id, body.name.trim()) {
        Ok(true) => ok(json!({ "id": id, "name": body.name.trim() })),
        Ok(false) => err(StatusCode::NOT_FOUND, "profil tidak ditemukan"),
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

async fn delete_schedule(State(state): State<Arc<AppState>>, Path(id): Path<i64>) -> ApiResult {
    match state.db.delete_schedule(id) {
        Ok(true) => ok(json!({ "deleted": id })),
        Ok(false) => err(StatusCode::NOT_FOUND, "jadwal tidak ditemukan"),
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

async fn history(
    State(state): State<Arc<AppState>>,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult {
    let limit = q
        .get("limit")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(100)
        .clamp(1, 1000);
    match state.db.list_history(limit) {
        Ok(list) => {
            // rang_at di DB UTC; kirim dalam zona waktu setting
            // supaya sama dengan jam jadwal (lihat models::rang_at_ke_tz).
            let tz: chrono_tz::Tz = state
                .config()
                .timezone
                .parse()
                .unwrap_or_else(|_| "Asia/Jakarta".parse().unwrap());
            let data: Vec<Value> = list
                .iter()
                .map(|h| {
                    let mut v = json!(h);
                    v["rang_at"] = json!(crate::models::rang_at_ke_tz(&h.rang_at, tz));
                    v
                })
                .collect();
            ok(json!(data))
        }
        Err(e) => err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

async fn get_settings(State(state): State<Arc<AppState>>) -> ApiResult {
    let cfg = state.config();
    ok(json!({
        "volume": cfg.volume, "timezone": cfg.timezone, "theme": cfg.theme,
        "autostart": cfg.autostart, "web_enabled": cfg.web_enabled,
        "web_host": cfg.web_host, "web_port": cfg.web_port,
        "manual_bell_audio": cfg.manual_bell_audio,
        "perilaku_tutup": cfg.perilaku_tutup,
    }))
}

#[derive(Deserialize, Default)]
struct UpdateSettingsBody {
    volume: Option<u8>,
    theme: Option<String>,
    timezone: Option<String>,
    autostart: Option<bool>,
    manual_bell_audio: Option<String>,
    perilaku_tutup: Option<String>,
}

async fn update_settings(
    State(state): State<Arc<AppState>>,
    Json(body): Json<UpdateSettingsBody>,
) -> ApiResult {
    let mut autostart_apply: Option<bool> = None;
    let cfg = state.config.update(|c| {
        if let Some(v) = body.volume {
            c.volume = v.min(100);
        }
        // Tema GUI hanya tiga nilai ini (`config.theme` dinormalisasi
        // `clamped()` ke "dark-v1" bila lain) — nilai lain diabaikan
        // agar web tidak bisa menulis tema tak dikenal.
        if let Some(t) = &body.theme {
            if matches!(t.as_str(), "dark" | "dark-v1" | "light") {
                c.theme = t.clone();
            }
        }
        if let Some(tz) = &body.timezone {
            if tz.parse::<chrono_tz::Tz>().is_ok() {
                c.timezone = tz.clone();
            }
        }
        if let Some(a) = body.autostart {
            c.autostart = a;
            autostart_apply = Some(a);
        }
        if let Some(m) = &body.manual_bell_audio {
            c.manual_bell_audio = m.clone();
        }
        if let Some(p) = &body.perilaku_tutup {
            if matches!(p.as_str(), "tanya" | "tray" | "keluar") {
                c.perilaku_tutup = p.clone();
            }
        }
    });
    state.audio.set_volume(cfg.volume);
    if let Some(enabled) = autostart_apply {
        apply_autostart(&state, enabled);
    }
    ok(json!({
        "volume": cfg.volume, "theme": cfg.theme, "timezone": cfg.timezone,
        "autostart": cfg.autostart, "manual_bell_audio": cfg.manual_bell_audio,
        "perilaku_tutup": cfg.perilaku_tutup,
    }))
}

/// Sama persis dengan tombol toggle di GUI Pengaturan.
fn apply_autostart(state: &AppState, enabled: bool) {
    let exec = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("school-bell"));
    let icon = state.paths.find_icon();
    if let Err(e) = crate::autostart::sync_from_config(enabled, &exec, icon.as_deref()) {
        tracing::error!("autostart: {e:#}");
    }
}
