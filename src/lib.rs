//! School Bell Automation v2 (Rust) — library inti.
//!
//! GUI di `ui`, REST API + dashboard di `web`, backend sisanya:
//! `db`/`config`/`paths`, scheduler bel, audio, adzan, kalender
//! libur, tray, dan autostart.

pub mod adzan;
pub mod audio;
pub mod autostart;
pub mod config;
pub mod db;
pub mod holiday;
pub mod models;
pub mod net;
pub mod paths;
pub mod scheduler;
pub mod state;
pub mod tray;
pub mod ui;
pub mod update;
pub mod web;
