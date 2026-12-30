//! State bersama aplikasi — dipegang GUI (egui), thread scheduler,
//! thread audio, dan server web (axum). Semua lewat `Arc<AppState>`.

use crate::audio::{audio_file_readable, AudioHandle};
use crate::config::{AppConfig, SharedConfig};
use crate::db::{Db, NewHistory};
use crate::models::{BellSchedule, Profile};
use crate::paths::Paths;
use crate::scheduler::NextBell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

/// Buffer log aplikasi untuk tab Log (pola konsol log v1): baris
/// tracing diteruskan ke stderr sekaligus disimpan di sini (maks 500).
static LOG_LINES: OnceLock<Arc<Mutex<VecDeque<String>>>> = OnceLock::new();

fn log_buffer() -> Arc<Mutex<VecDeque<String>>> {
    LOG_LINES
        .get_or_init(|| Arc::new(Mutex::new(VecDeque::new())))
        .clone()
}

pub fn log_lines_snapshot() -> Vec<String> {
    log_buffer()
        .lock()
        .expect("log lock beracun")
        .iter()
        .cloned()
        .collect()
}

pub fn clear_log_lines() {
    log_buffer().lock().expect("log lock beracun").clear();
}

/// Writer tracing: salin ke stderr dan simpan per baris ke buffer log.
pub struct LogWriter {
    buf: Arc<Mutex<VecDeque<String>>>,
    pending: String,
}

pub fn log_writer() -> LogWriter {
    LogWriter {
        buf: log_buffer(),
        pending: String::new(),
    }
}

impl std::io::Write for LogWriter {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        let _ = std::io::stderr().write_all(data);
        let text = String::from_utf8_lossy(data);
        self.pending.push_str(&text);
        while let Some(idx) = self.pending.find('\n') {
            let line = self.pending[..idx].trim().to_string();
            self.pending.drain(..=idx);
            if !line.is_empty() {
                let mut g = self.buf.lock().expect("log lock beracun");
                g.push_back(line);
                while g.len() > 500 {
                    g.pop_front();
                }
            }
        }
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        let line = self.pending.trim().to_string();
        if !line.is_empty() {
            self.pending.clear();
            let mut g = self.buf.lock().expect("log lock beracun");
            g.push_back(line);
            while g.len() > 500 {
                g.pop_front();
            }
        }
        std::io::stderr().flush()
    }
}

pub struct AppState {
    pub paths: Paths,
    pub config: SharedConfig,
    pub db: Arc<Db>,
    pub audio: AudioHandle,
    /// Kontrol & status server web (start/stop tanpa restart aplikasi).
    pub web: WebControl,
    /// Revisi baris jadwal — bertambah bila scheduler mengubah jam
    /// adzan/qiroah; GUI memuat ulang tabel bila angkanya berubah.
    pub schedules_rev: std::sync::atomic::AtomicU64,
    /// Penanda sinkron jadwal adzan sedang berjalan (dicegah dobel).
    pub adzan_sync_running: std::sync::atomic::AtomicBool,
    /// Revisi data `adzan_times` — bertambah setelah sinkron selesai
    /// (atau gagal), supaya scheduler & GUI membaca ulang.
    pub adzan_rev: std::sync::atomic::AtomicU64,
    /// Pesan error sinkron adzan terakhir (`None` = tidak ada error).
    adzan_error: Mutex<Option<String>>,
    runtime: Mutex<RuntimeState>,
}

/// Status server web untuk UI (Pengaturan & kotak sidebar).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebStatus {
    /// Tidak jalan (fitur nonaktif atau belum dinyalakan).
    Stopped,
    /// Thread web hidup dan listener terpasang.
    Running,
    /// Gagal — mis. port dipakai aplikasi lain.
    Error(String),
}

/// Penanda & pesan error server web. Dibaca UI tiap frame; thread web
/// (feature `web`) yang menuliskannya. Field shutdown bertipe tokio
/// hanya ada bila feature web aktif.
#[derive(Default)]
pub struct WebControl {
    running: std::sync::atomic::AtomicBool,
    error: Mutex<Option<String>>,
    #[cfg(feature = "web")]
    shutdown: Mutex<Option<Arc<tokio::sync::Notify>>>,
}

impl WebControl {
    pub fn status(&self) -> WebStatus {
        if let Some(e) = self.error.lock().expect("web lock beracun").clone() {
            return WebStatus::Error(e);
        }
        if self.running.load(std::sync::atomic::Ordering::SeqCst) {
            WebStatus::Running
        } else {
            WebStatus::Stopped
        }
    }

    pub(crate) fn set_running(&self, v: bool) {
        self.running.store(v, std::sync::atomic::Ordering::SeqCst);
    }

    pub(crate) fn set_error(&self, e: Option<String>) {
        *self.error.lock().expect("web lock beracun") = e;
    }

    #[cfg(feature = "web")]
    pub(crate) fn set_shutdown(&self, n: Option<Arc<tokio::sync::Notify>>) {
        *self.shutdown.lock().expect("web lock beracun") = n;
    }

    #[cfg(feature = "web")]
    pub(crate) fn take_shutdown(&self) -> Option<Arc<tokio::sync::Notify>> {
        self.shutdown.lock().expect("web lock beracun").take()
    }
}

#[derive(Debug, Default)]
pub struct RuntimeState {
    pub next_bell: Option<NextBell>,
    pub last_rung_name: Option<String>,
    pub last_rung_at: Option<String>,
    pub audio_error: Option<String>,
}

impl AppState {
    pub fn new(paths: Paths, audio: AudioHandle) -> anyhow::Result<Arc<Self>> {
        paths.ensure_dirs()?;
        let config = SharedConfig::load(&paths.config_file());
        let db = Arc::new(Db::open(&paths.db_file())?);
        Ok(Arc::new(Self {
            paths,
            config,
            db,
            audio,
            web: WebControl::default(),
            schedules_rev: std::sync::atomic::AtomicU64::new(0),
            adzan_sync_running: std::sync::atomic::AtomicBool::new(false),
            adzan_rev: std::sync::atomic::AtomicU64::new(0),
            adzan_error: Mutex::new(None),
            runtime: Mutex::new(RuntimeState::default()),
        }))
    }

    pub fn config(&self) -> AppConfig {
        self.config.get()
    }

    pub fn set_next_bell(&self, next: Option<NextBell>) {
        self.runtime.lock().expect("runtime lock beracun").next_bell = next;
    }

    pub fn next_bell(&self) -> Option<NextBell> {
        self.runtime
            .lock()
            .expect("runtime lock beracun")
            .next_bell
            .clone()
    }

    pub fn last_rung(&self) -> Option<(String, String)> {
        let rt = self.runtime.lock().expect("runtime lock beracun");
        Some((rt.last_rung_name.clone()?, rt.last_rung_at.clone()?))
    }

    pub fn audio_error(&self) -> Option<String> {
        self.runtime
            .lock()
            .expect("runtime lock beracun")
            .audio_error
            .clone()
    }

    /// Error sinkron jadwal adzan terakhir (None = tidak ada error).
    pub fn adzan_error(&self) -> Option<String> {
        self.adzan_error.lock().expect("adzan lock beracun").clone()
    }

    pub fn set_adzan_error(&self, e: Option<String>) {
        *self.adzan_error.lock().expect("adzan lock beracun") = e;
    }

    /// File audio efektif untuk sebuah jadwal: file jadwal bila ada &
    /// terbaca, else bel default. Mengembalikan juga nama tampilannya.
    pub fn resolve_audio(&self, schedule_audio: Option<&str>) -> PathBuf {
        if let Some(raw) = schedule_audio {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                let p = PathBuf::from(trimmed);
                if audio_file_readable(&p) {
                    return p;
                }
            }
        }
        self.paths
            .find_default_bell()
            .unwrap_or_else(|| PathBuf::from("assets/audio/default_bell.wav"))
    }

    /// Bunyikan bel untuk satu jadwal + catat ke riwayat.
    /// Dipakai scheduler (jadwal) — status `SUCCESS`/`FAILED` apa adanya.
    pub fn ring_schedule(&self, s: &BellSchedule, profile_name: &str) {
        let file = self.resolve_audio(s.audio_file.as_deref());
        let cfg = self.config();
        let readable = audio_file_readable(&file);
        if readable {
            self.audio.play(file.clone(), cfg.volume);
        }
        let status = if readable { "SUCCESS" } else { "FAILED" };
        let error = if readable {
            None
        } else {
            Some(format!("file audio tidak terbaca: {}", file.display()))
        };
        if let Err(e) = self.db.log_history(&NewHistory {
            schedule_id: Some(s.id),
            profile_name: Some(profile_name.to_string()),
            schedule_name: s.name.clone(),
            audio_played: Some(file.display().to_string()),
            status: status.to_string(),
            error_message: error.clone(),
        }) {
            tracing::error!("gagal mencatat riwayat bel: {e:#}");
        }
        {
            let mut rt = self.runtime.lock().expect("runtime lock beracun");
            rt.last_rung_name = Some(s.name.clone());
            rt.last_rung_at = Some(chrono::Local::now().format("%H:%M:%S").to_string());
            rt.audio_error = error;
        }
        tracing::info!("bel berbunyi: {} ({})", s.name, profile_name);
    }

    /// Bel manual dari tombol GUI/web (tidak terikat jadwal).
    pub fn ring_manual(&self, label: &str, audio_override: Option<&str>) {
        let cfg = self.config();
        let chosen = audio_override
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.trim().to_string())
            .or_else(|| {
                let m = cfg.manual_bell_audio.trim().to_string();
                if m.is_empty() {
                    None
                } else {
                    Some(m)
                }
            });
        let file = self.resolve_audio(chosen.as_deref());
        let readable = audio_file_readable(&file);
        if readable {
            self.audio.play(file.clone(), cfg.volume);
        }
        let _ = self.db.log_history(&NewHistory {
            schedule_id: None,
            profile_name: self.active_profile_name(),
            schedule_name: label.to_string(),
            audio_played: Some(file.display().to_string()),
            status: if readable { "MANUAL" } else { "FAILED" }.to_string(),
            error_message: (!readable)
                .then(|| format!("file audio tidak terbaca: {}", file.display())),
        });
    }

    pub fn active_profile_name(&self) -> Option<String> {
        self.db
            .active_profile()
            .ok()
            .flatten()
            .map(|p: Profile| p.name)
    }

    pub fn local_ip(&self) -> String {
        crate::net::local_ip()
    }
}
