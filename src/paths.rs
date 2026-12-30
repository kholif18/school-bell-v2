//! Resolusi path aplikasi (GNU/Linux / XDG).
//!
//! Urutan:
//! 1. `SCHOOL_BELL_HOME` — dipakai test & mode portable/dev. Semua data di situ.
//! 2. XDG: config di `dirs::config_dir()/school-bell`,
//!    data (DB, audio user, backup) di `dirs::data_dir()/school-bell`.

use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Paths {
    /// Folder config user: `config.json`.
    pub config_dir: PathBuf,
    /// Folder data user: `school_bell.db`, `audio/`, `backups/`.
    pub data_dir: PathBuf,
    /// `true` bila memakai `SCHOOL_BELL_HOME` (dev/test/portable).
    pub portable: bool,
}

impl Paths {
    pub fn resolve() -> Self {
        if let Ok(home) = std::env::var("SCHOOL_BELL_HOME") {
            if !home.is_empty() {
                let base = PathBuf::from(home);
                return Self {
                    config_dir: base.clone(),
                    data_dir: base,
                    portable: true,
                };
            }
        }
        let config_dir = dirs::config_dir()
            .unwrap_or_else(|| {
                dirs::home_dir()
                    .unwrap_or_else(|| PathBuf::from("."))
                    .join(".config")
            })
            .join("school-bell");
        let data_dir = dirs::data_dir()
            .unwrap_or_else(|| {
                dirs::home_dir()
                    .unwrap_or_else(|| PathBuf::from("."))
                    .join(".local/share")
            })
            .join("school-bell");
        Self {
            config_dir,
            data_dir,
            portable: false,
        }
    }

    /// Path khusus test: base dir sementara, tanpa menyentuh data user asli.
    pub fn for_test(base: PathBuf) -> Self {
        Self {
            config_dir: base.clone(),
            data_dir: base,
            portable: true,
        }
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join("config.json")
    }

    pub fn db_file(&self) -> PathBuf {
        self.data_dir.join("school_bell.db")
    }

    pub fn user_audio_dir(&self) -> PathBuf {
        self.data_dir.join("audio")
    }

    pub fn backup_dir(&self) -> PathBuf {
        self.data_dir.join("backups")
    }

    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        for dir in [
            &self.config_dir,
            &self.data_dir,
            &self.user_audio_dir(),
            &self.backup_dir(),
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }

    /// Cari file audio default: audio user -> `assets/` di CWD -> `assets/`
    /// di samping executable -> `../share/school-bell/assets/` (AppImage /
    /// instalasi /usr) -> `assets/` dari manifest saat build (dev).
    pub fn find_default_bell(&self) -> Option<PathBuf> {
        let user = self.user_audio_dir().join("default_bell.wav");
        if user.exists() {
            return Some(user);
        }
        let candidates = [
            // Hasil `install.sh`: ~/.local/share/school-bell/assets/…
            self.data_dir.join("assets/audio/default_bell.wav"),
            PathBuf::from("assets/audio/default_bell.wav"),
            std::env::current_exe()
                .ok()?
                .parent()
                .map(|d| d.join("assets/audio/default_bell.wav"))?,
            std::env::current_exe()
                .ok()?
                .parent()
                .map(|d| d.join("../share/school-bell/assets/audio/default_bell.wav"))?,
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/audio/default_bell.wav"),
        ];
        candidates.into_iter().find(|p| p.exists())
    }

    /// Cari ikon untuk `.desktop` autostart (opsional, boleh `None`).
    pub fn find_icon(&self) -> Option<PathBuf> {
        let candidates = [
            self.data_dir.join("assets/icons/schoolbell.png"),
            PathBuf::from("assets/icons/schoolbell.png"),
            std::env::current_exe()
                .ok()?
                .parent()
                .map(|d| d.join("assets/icons/schoolbell.png"))?,
            std::env::current_exe()
                .ok()?
                .parent()
                .map(|d| d.join("../share/school-bell/assets/icons/schoolbell.png"))?,
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/icons/schoolbell.png"),
        ];
        candidates.into_iter().find(|p| p.exists())
    }
}
