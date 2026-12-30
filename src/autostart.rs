//! Autostart GNU/Linux via XDG `.desktop`.
//!
//! File: `~/.config/autostart/school-bell.desktop` — dibuat/dihapus dari
//! menu **Pengaturan → "Jalankan otomatis saat PC dinyalakan"**.
//! Desktop environment (GNOME/KDE/Xfce/dll.) menjalankan binary ini sekali
//! setelah user login. Cara ini dipilih (bukan systemd system-service)
//! karena pemutaran audio butuh sesi user (PipeWire/PulseAudio) yang baru
//! ada setelah login. Detail: skill `scheduler-audio-linux`.

use anyhow::Context;
use std::path::{Path, PathBuf};

pub const AUTOSTART_FILE: &str = "school-bell.desktop";

/// Folder autostart user: `$XDG_CONFIG_HOME/autostart` atau `~/.config/autostart`.
pub fn autostart_dir() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("autostart");
        }
    }
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".config/autostart")
}

pub fn desktop_file(dir: &Path) -> PathBuf {
    dir.join(AUTOSTART_FILE)
}

pub fn render_desktop_entry(exec: &Path, icon: Option<&Path>) -> String {
    let mut out = String::from(
        "[Desktop Entry]\n\
         Type=Application\n\
         Version=1.0\n\
         Name=School Bell Automation\n\
         Comment=Bel sekolah otomatis (School Bell v2)\n",
    );
    out.push_str(&format!("Exec=\"{}\"\n", exec.display()));
    if let Some(icon) = icon {
        // .desktop dibaca DE dari sembarang CWD — ikon harus absolut.
        let absolute = if icon.is_absolute() {
            icon.to_path_buf()
        } else {
            icon.canonicalize().unwrap_or_else(|_| icon.to_path_buf())
        };
        out.push_str(&format!("Icon={}\n", absolute.display()));
    }
    out.push_str(
        "Terminal=false\n\
         Categories=Education;Utility;\n\
         X-GNOME-Autostart-enabled=true\n",
    );
    out
}

/// Aktifkan autostart di `dir` (untuk test, isi dengan folder tmp).
pub fn enable_in(dir: &Path, exec: &Path, icon: Option<&Path>) -> anyhow::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let file = desktop_file(dir);
    std::fs::write(&file, render_desktop_entry(exec, icon))
        .with_context(|| format!("menulis {}", file.display()))?;
    // Beberapa DE mensyaratkan entri autostart bisa dieksekusi.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755));
    }
    Ok(file)
}

pub fn disable_in(dir: &Path) -> anyhow::Result<()> {
    let file = desktop_file(dir);
    if file.exists() {
        std::fs::remove_file(&file).with_context(|| format!("menghapus {}", file.display()))?;
    }
    Ok(())
}

pub fn is_enabled_in(dir: &Path) -> bool {
    desktop_file(dir).exists()
}

/// Terapkan setting `autostart` dari config ke file `.desktop` user.
/// Dipanggil saat aplikasi start (agar `Exec=` selalu menunjuk binary
/// terbaru setelah aplikasi dipindah/diperbarui) dan saat toggle diubah.
pub fn sync_from_config(
    enabled: bool,
    exec: &Path,
    icon: Option<&Path>,
) -> anyhow::Result<PathBuf> {
    let dir = autostart_dir();
    if enabled {
        enable_in(&dir, exec, icon)
    } else {
        disable_in(&dir)?;
        Ok(desktop_file(&dir))
    }
}

pub fn status_is_enabled() -> bool {
    is_enabled_in(&autostart_dir())
}
