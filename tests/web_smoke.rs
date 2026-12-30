#![cfg(feature = "web")]
//! Smoke test web dashboard via tower `oneshot` (tidak bind port asli).

use axum::{body::to_bytes, http::Request, http::StatusCode};
use school_bell::paths::Paths;
use school_bell::state::AppState;
use school_bell::web::build_router;
use serde_json::Value;
use tower::ServiceExt;

fn tmp_state(tag: &str) -> (std::sync::Arc<AppState>, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("school-bell-web-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // Thread audio asli; tanpa perangkat pun ia keluar dengan aman.
    let audio = school_bell::audio::spawn_audio_thread();
    let state = AppState::new(Paths::for_test(dir.clone()), audio).unwrap();
    (state, dir)
}

async fn body_json(res: axum::response::Response) -> Value {
    let bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn status_dan_profil_via_api() {
    let (state, dir) = tmp_state("status");
    let app = build_router(state);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/status")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let v = body_json(res).await;
    assert_eq!(v["ok"], true);
    assert_eq!(v["data"]["autostart"], true);

    let res = app
        .oneshot(
            Request::builder()
                .uri("/api/profiles")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let v = body_json(res).await;
    assert_eq!(v["data"].as_array().unwrap().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn halaman_dashboard_tersaji() {
    let (state, dir) = tmp_state("page");
    let app = build_router(state);
    let res = app
        .oneshot(
            Request::builder()
                .uri("/")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    assert!(String::from_utf8_lossy(&bytes).contains("Ravaa Bell"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Favicon dashboard tersaji sebagai PNG (ikon aplikasi).
#[tokio::test]
async fn favicon_tersaji_png() {
    let (state, dir) = tmp_state("favicon");
    let app = build_router(state);
    let res = app
        .oneshot(
            Request::builder()
                .uri("/favicon.ico")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let ctype = res
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert_eq!(ctype, "image/png");
    let bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    assert!(
        bytes.starts_with(b"\x89PNG"),
        "isi favicon harus PNG, dapat {} byte pertama: {:?}",
        bytes.len(),
        &bytes[..bytes.len().min(4)]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Regresi bug dashboard kosong (`--:--:--`, jadwal "memuat…"):
/// id HTML harus unik (dulu `clock`/`nextBell`/`activeProfile` dobel
/// header+Dashboard sehingga yang di Dashboard tidak pernah terisi),
/// semua `$("…")` di JS harus menunjuk id yang ada (handler yatim
/// pernah membuat script berhenti sebelum `refresh()`), dan semua
/// `data-page` sidebar harus cocok dengan id section.
#[test]
fn html_id_unik_dan_referensi_js_valid() {
    let html = include_str!("../src/web/index.html");
    fn values_after<'a>(h: &'a str, needle: &str) -> Vec<&'a str> {
        h.match_indices(needle)
            .map(|(i, _)| {
                let rest = &h[i + needle.len()..];
                let end = rest.find('"').expect("nilai atribut tidak ditutup");
                &rest[..end]
            })
            .collect()
    }
    let mut seen = std::collections::HashSet::new();
    for id in values_after(html, "id=\"") {
        if id.contains('$') || id.contains('{') {
            continue; // template JS: data-*-id="${x.id}"
        }
        assert!(seen.insert(id.to_string()), "id ganda di index.html: {id}");
    }
    for r in values_after(html, "$(\"") {
        assert!(
            seen.contains(r),
            "JS merujuk id yang tidak ada di HTML: {r}"
        );
    }
    for page in values_after(html, "data-page=\"") {
        assert!(
            seen.contains(page),
            "data-page sidebar tidak cocok dengan id section: {page}"
        );
    }
}

/// Server bisa dinyalakan/dimatikan dari UI tanpa restart aplikasi:
/// spawn → HTTP 200 → stop → koneksi gagal. Status (`WebControl`)
/// menjadi satu-satunya sumber yang dibaca UI.
#[test]
fn start_stop_server_tanpa_restart() {
    use school_bell::state::WebStatus;
    let (state, dir) = tmp_state("spawn");
    // Port bebas: bind sementara lalu lepas agar OS menugaskannya ke kita.
    let port = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    state.config.update(|c| {
        c.web_enabled = true;
        c.web_host = "127.0.0.1".to_string();
        c.web_port = port;
    });

    assert!(school_bell::web::spawn_web_server(state.clone()));
    let url = format!("http://127.0.0.1:{port}/api/status");
    let mut ran = false;
    for _ in 0..50 {
        if matches!(state.web.status(), WebStatus::Running) && ureq::get(&url).call().is_ok() {
            ran = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(ran, "server web tidak jalan: {:?}", state.web.status());
    assert_eq!(ureq::get(&url).call().unwrap().status(), 200);

    // Panggilan kedua tidak boleh membuat thread/port kedua.
    assert!(school_bell::web::spawn_web_server(state.clone()));
    assert!(matches!(state.web.status(), WebStatus::Running));

    school_bell::web::stop_web_server(&state);
    let mut stopped = false;
    for _ in 0..50 {
        if matches!(state.web.status(), WebStatus::Stopped) {
            stopped = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(stopped, "server tidak berhenti: {:?}", state.web.status());

    // Setelah graceful shutdown selesai, port harus sudah dilepas.
    let mut refused = false;
    for _ in 0..30 {
        if ureq::get(&url).call().is_err() {
            refused = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(refused, "port masih terbuka setelah stop");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Editor web penuh: buat jadwal → ubah lewat PUT (nama/jam/aktif
/// berubah) → validasi hari kosong ditolak → ganti nama profil →
/// hapus jadwal. Semua lewat API yang sama dengan halaman web.
#[tokio::test]
async fn edit_jadwal_dan_profil_via_api() {
    let (state, dir) = tmp_state("edit");
    let app = build_router(state);

    async fn json_req(
        app: &axum::Router,
        method: &str,
        uri: &str,
        body: Option<serde_json::Value>,
    ) -> (StatusCode, Value) {
        let req = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .body(axum::body::Body::from(
                body.map(|b| b.to_string()).unwrap_or_default(),
            ))
            .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let v = body_json(res).await;
        (status, v)
    }

    let (status, v) = json_req(&app, "GET", "/api/profiles", None).await;
    assert_eq!(status, StatusCode::OK);
    let pid = v["data"][0]["id"].as_i64().unwrap();

    let (status, v) = json_req(
        &app,
        "POST",
        "/api/schedules",
        Some(serde_json::json!({
            "profile_id": pid, "name": "Bel Web", "time": "08:00",
            "duration_minutes": 30, "days": [0, 1, 2],
            "audio_file": null, "is_active": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{v}");
    let sid = v["data"]["id"].as_i64().unwrap();

    // PUT ubah nama/jam/menit/hari/suara/aktif sekaligus.
    let (status, v) = json_req(
        &app,
        "PUT",
        &format!("/api/schedules/{sid}"),
        Some(serde_json::json!({
            "name": "Bel Web Revisi", "time": "08:15",
            "duration_minutes": 45, "days": [1, 2],
            "audio_file": "/tmp/bel.mp3", "is_active": false
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["name"], "Bel Web Revisi");
    assert_eq!(v["data"]["time"], "08:15");
    assert_eq!(v["data"]["is_active"], false);
    assert_eq!(
        v["data"]["profile_id"], pid,
        "profil jadwal tidak boleh pindah"
    );

    // Daftar menampilkan revisi.
    let (status, v) = json_req(
        &app,
        "GET",
        &format!("/api/schedules?profile_id={pid}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let list = v["data"].as_array().unwrap();
    let direvisi = list
        .iter()
        .find(|x| x["id"].as_i64() == Some(sid))
        .expect("jadwal yang diubah harus ada di daftar");
    assert_eq!(direvisi["name"], "Bel Web Revisi");

    // Hari kosong ditolak server.
    let (status, v) = json_req(
        &app,
        "PUT",
        &format!("/api/schedules/{sid}"),
        Some(serde_json::json!({
            "name": "X", "time": "09:00", "duration_minutes": 10,
            "days": [], "audio_file": null, "is_active": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{v}");

    // Jadwal tidak ada → 404.
    let (status, _) = json_req(
        &app,
        "PUT",
        "/api/schedules/999999",
        Some(serde_json::json!({
            "name": "X", "time": "09:00", "duration_minutes": 10,
            "days": [0], "audio_file": null, "is_active": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Ganti nama profil.
    let (status, v) = json_req(
        &app,
        "PUT",
        &format!("/api/profiles/{pid}"),
        Some(serde_json::json!({ "name": "Profil Web" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{v}");
    assert_eq!(v["data"]["name"], "Profil Web");

    // Hapus jadwal.
    let (status, _) = json_req(&app, "DELETE", &format!("/api/schedules/{sid}"), None).await;
    assert_eq!(status, StatusCode::OK);
    let (status, v) = json_req(
        &app,
        "GET",
        &format!("/api/schedules?profile_id={pid}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        !v["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["id"].as_i64() == Some(sid)),
        "jadwal yang dihapus tidak boleh ada di daftar"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
