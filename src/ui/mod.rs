//! Lapisan presentasi desktop (egui). GUI hanya memanggil `AppState`;
//! tidak ada SQL/audio/scheduler langsung di sini (aturan skill `backend`).

pub mod app;
pub mod theme;

pub use app::SchoolBellApp;
