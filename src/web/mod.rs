//! Web dashboard (feature `web`) — Axum menyajikan satu halaman HTML
//! statis (tanpa build step frontend) + REST API JSON di `/api/*`.
//! Porting dari Flask v1: endpoint & nama field disetarakan sebisa mungkin.
//! Lihat `.opencode/skills/frontend-design/SKILL.md`.

#[cfg(feature = "web")]
mod api;
#[cfg(feature = "web")]
mod server;

#[cfg(feature = "web")]
pub use server::{build_router, spawn_web_server, stop_web_server};
