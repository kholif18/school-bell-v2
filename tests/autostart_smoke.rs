//! Smoke test autostart XDG `.desktop` di folder tmp (tidak menyentuh
//! `~/.config/autostart` user asli).

use school_bell::autostart::{desktop_file, disable_in, enable_in, is_enabled_in};
use std::path::PathBuf;

#[test]
fn enable_tulis_disable_hapus() {
    let dir = std::env::temp_dir().join(format!("school-bell-auto-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let exec = PathBuf::from("/opt/school-bell/school-bell");

    assert!(!is_enabled_in(&dir));
    let file = enable_in(&dir, &exec, None).unwrap();
    assert_eq!(file, desktop_file(&dir));
    assert!(is_enabled_in(&dir));

    let content = std::fs::read_to_string(&file).unwrap();
    assert!(content.starts_with("[Desktop Entry]"));
    assert!(
        content.contains("Exec=\"/opt/school-bell/school-bell\""),
        "isi:\n{content}"
    );
    assert!(content.contains("X-GNOME-Autostart-enabled=true"));

    // Ikon relatif (dari CWD repo) harus ditulis absolut di file .desktop.
    let icon_rel = PathBuf::from("assets/icons/schoolbell.png");
    if icon_rel.exists() {
        let file = enable_in(&dir, &exec, Some(&icon_rel)).unwrap();
        let content = std::fs::read_to_string(&file).unwrap();
        assert!(
            content.contains("Icon=/"),
            "ikon harus absolut, isi:\n{content}"
        );
        assert!(
            !content.contains("Icon=assets/"),
            "ikon relatif tidak valid, isi:\n{content}"
        );
    }

    disable_in(&dir).unwrap();
    assert!(!is_enabled_in(&dir));
    // disable dua kali tetap aman.
    disable_in(&dir).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
