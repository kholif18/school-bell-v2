//! Server web: runtime Tokio di thread sendiri, agar kegagalan bind
//! (port dipakai aplikasi lain) tidak menjatuhkan GUI desktop.
//!
//! Bisa dinyalakan/dimatikan kapan saja dari Pengaturan tanpa restart:
//! `spawn_web_server` memanggil `stop_web_server` secara internal tidak
//! — pemanggilan lewat `AppState.web` (status) + `Notify` (shutdown
//! graceful `axum::serve::with_graceful_shutdown`).

use crate::state::{AppState, WebStatus};
use axum::Router;
use std::sync::Arc;

pub fn build_router(state: Arc<AppState>) -> Router {
    crate::web::api::router(state)
}

/// Jalankan server di thread latar. Mengembalikan `false` bila
/// `web_enabled = false` di config (GUI tetap berjalan normal).
/// Aman dipanggil berulang: bila sudah jalan, tidak dibuat thread kedua.
pub fn spawn_web_server(state: Arc<AppState>) -> bool {
    let cfg = state.config();
    if !cfg.web_enabled {
        tracing::info!("web dashboard nonaktif (web_enabled=false)");
        state.web.set_running(false);
        state.web.set_error(None);
        return false;
    }
    if matches!(state.web.status(), WebStatus::Running) {
        return true; // sudah jalan — jangan dobel bind
    }
    state.web.set_error(None);
    let notify = Arc::new(tokio::sync::Notify::new());
    state.web.set_shutdown(Some(notify.clone()));
    state.web.set_running(true);

    let addr = format!("{}:{}", cfg.web_host, cfg.web_port);
    let router = build_router(state.clone());
    let st = state.clone();
    std::thread::Builder::new()
        .name("school-bell-web".to_string())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    tracing::error!("web: gagal membuat runtime tokio: {e}");
                    st.web.set_running(false);
                    st.web.set_shutdown(None);
                    st.web.set_error(Some(format!("gagal membuat runtime: {e}")));
                    return;
                }
            };
            runtime.block_on(async move {
                let listener = match tokio::net::TcpListener::bind(&addr).await {
                    Ok(l) => l,
                    Err(e) => {
                        let msg = format!(
                            "port {addr} tidak bisa dipakai ({e}) — kemungkinan sudah dipakai aplikasi lain"
                        );
                        tracing::error!("web: {msg}");
                        st.web.set_running(false);
                        st.web.set_shutdown(None);
                        st.web.set_error(Some(msg));
                        return;
                    }
                };
                tracing::info!("web dashboard: http://{addr}");
                let serve = axum::serve(listener, router).with_graceful_shutdown(async move {
                    notify.notified().await;
                    tracing::info!("web: server dihentikan dari Pengaturan");
                });
                if let Err(e) = serve.await {
                    tracing::error!("web: server berhenti: {e}");
                }
                st.web.set_running(false);
                st.web.set_shutdown(None);
            });
        })
        .expect("gagal membuat thread web");
    true
}

/// Hentikan server (graceful) bila sedang jalan — dipanggil saat
/// checkbox Pengaturan dimatikan. Aman dipanggil saat tidak jalan.
pub fn stop_web_server(state: &AppState) {
    let notify = state.web.take_shutdown();
    state.web.set_running(false);
    if let Some(n) = notify {
        // notify_one menyimpan permit bila listener belum mulai menunggu,
        // jadi tidak ada notifikasi yang hilang saat start vs stop cepat.
        n.notify_one();
    }
}
