//! Ikon tray sistem GNU/Linux (StatusNotifierItem via `ksni`),
//! padanan `apps/desktop/tray_icon.py` v1:
//!
//! - Klik ikon / menu **Tampilkan Aplikasi** → window dimunculkan.
//! - Menu **Sembunyikan Aplikasi** → window disembunyikan; tombol
//!   close window berperilaku sama (aplikasi tetap jalan dan bel
//!   tetap berbunyi — hanya keluar lewat tray yang mematikan).
//! - Menu **Mulai/Hentikan Sistem** → nyala/matikan scheduler,
//!   labelnya mengikuti `config.scheduler_running`.
//! - Menu **Keluar** → GUI membuka dialog konfirmasi keluar yang
//!   sudah ada (seperti dialog Quit v1).
//! - Setiap bel terjadwal berbunyi (`SUCCESS`) → notifikasi desktop
//!   (padanan pesan tray v1 `BELL_TRIGGERED`).
//!
//! Komunikasi tray → GUI hanya lewat flag atomik di [`TrayControl`]
//! (callback ksni tidak boleh memblokir). GUI memollnya tiap frame.
//! Bila tray gagal dibuat (tidak ada host SNI/D-Bus), `available`
//! tetap `false` dan GUI kembali ke perilaku lama: tombol close
//! membuka dialog konfirmasi keluar.

use crate::state::AppState;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Kontrol bersama antara thread tray, proses induk, dan GUI.
pub struct TrayControl {
    show: AtomicBool,
    hide: AtomicBool,
    quit: AtomicBool,
    toggle_system: AtomicBool,
    /// Perintah sinkron config dari induk → GUI anak (tray toggle
    /// saat GUI berjalan diterapkan induk, anak diminta muat ulang
    /// file agar labelnya ikut berubah).
    sync: AtomicBool,
    available: AtomicBool,
    /// GUI sudah memastikan keluar lewat dialog (proses berhenti).
    quit_confirmed: AtomicBool,
    /// Notifikasi bel di-poll GUI bila `true`. Proses GUI anak
    /// mematikannya — notifikasi hanya dari proses induk agar
    /// tidak ganda (baseline bel ada di induk).
    notify_enabled: AtomicBool,
    #[cfg(target_os = "linux")]
    handle: Mutex<Option<ksni::blocking::Handle<SchoolBellTray>>>,
    #[cfg(not(target_os = "linux"))]
    handle: Mutex<Option<TrayHandleStub>>,
    /// id riwayat bel terakhir yang sudah diproses untuk notifikasi.
    last_bell_id: Mutex<Option<i64>>,
}

/// Data pemulihan GUI antar siklus tutup-ke-tray → buka dari tray.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuiRestoreData {
    /// Indeks ke `Tab::ALL`.
    pub tab_index: usize,
    pub selected_profile: Option<i64>,
}

/// Handle tray non-Linux: tidak ada ikon tray native pada build
/// ini, jadi GUI memakai dialog konfirmasi keluar yang sudah ada.
#[cfg(not(target_os = "linux"))]
pub struct TrayHandleStub;

/// Hasil spawn tray. Di Linux berisi handle ksni asli; di platform
/// lain kosong agar pemanggil tetap memakai jalur yang sama.
#[cfg(target_os = "linux")]
pub type TrayHandle = ksni::blocking::Handle<SchoolBellTray>;
#[cfg(not(target_os = "linux"))]
pub type TrayHandle = TrayHandleStub;

/// Error spawn tray yang bisa dipakai semua platform.
pub type TrayError = Box<dyn std::error::Error + Send + Sync>;

impl Default for TrayControl {
    fn default() -> Self {
        Self::new()
    }
}

impl TrayControl {
    pub fn new() -> Self {
        Self {
            show: AtomicBool::new(false),
            hide: AtomicBool::new(false),
            quit: AtomicBool::new(false),
            toggle_system: AtomicBool::new(false),
            sync: AtomicBool::new(false),
            available: AtomicBool::new(false),
            quit_confirmed: AtomicBool::new(false),
            notify_enabled: AtomicBool::new(true),
            handle: Mutex::new(None),
            last_bell_id: Mutex::new(None),
        }
    }

    /// Tray berhasil dibuat dan siap dipakai GUI untuk menyembunyikan
    /// window saat close.
    pub fn is_available(&self) -> bool {
        self.available.load(Ordering::SeqCst)
    }

    pub fn set_available(&self, v: bool) {
        self.available.store(v, Ordering::SeqCst);
    }

    pub fn request_show(&self) {
        self.show.store(true, Ordering::SeqCst);
    }

    pub fn request_hide(&self) {
        self.hide.store(true, Ordering::SeqCst);
    }

    pub fn request_quit(&self) {
        self.quit.store(true, Ordering::SeqCst);
    }

    pub fn request_toggle_system(&self) {
        self.toggle_system.store(true, Ordering::SeqCst);
    }

    pub fn request_sync(&self) {
        self.sync.store(true, Ordering::SeqCst);
    }

    /// Ambil (dan kosongkan) permintaan sinkron config.
    pub fn take_sync(&self) -> bool {
        self.sync.swap(false, Ordering::SeqCst)
    }

    pub fn set_notify_enabled(&self, v: bool) {
        self.notify_enabled.store(v, Ordering::SeqCst);
    }

    pub fn notify_enabled(&self) -> bool {
        self.notify_enabled.load(Ordering::SeqCst)
    }

    /// Intip flag tampil tanpa mengosongkannya (dipakai main loop
    /// saat GUI tertutup untuk memutuskan membuka GUI lagi).
    pub fn peek_show(&self) -> bool {
        self.show.load(Ordering::SeqCst)
    }

    /// Intip flag keluar tanpa mengosongkannya.
    pub fn peek_quit(&self) -> bool {
        self.quit.load(Ordering::SeqCst)
    }

    /// Tandai keluar sudah dikonfirmasi di dialog GUI.
    pub fn mark_quit_confirmed(&self) {
        self.quit_confirmed.store(true, Ordering::SeqCst);
    }

    pub fn quit_confirmed(&self) -> bool {
        self.quit_confirmed.load(Ordering::SeqCst)
    }

    /// Catat satu riwayat bel; kembalikan `true` bila harus
    /// dinotifikasi (bel terjadwal `SUCCESS` yang baru). Bel lama
    /// pertama kali terlihat hanya menjadi baseline.
    pub fn note_bell(&self, id: i64, success: bool) -> bool {
        let mut guard = self.last_bell_id.lock().expect("lock bel tray beracun");
        match *guard {
            None => {
                *guard = Some(id);
                false
            }
            Some(prev) if id == prev => false,
            Some(prev) => {
                *guard = Some(id);
                success && id > prev
            }
        }
    }

    pub fn bell_baseline(&self) -> Option<i64> {
        *self.last_bell_id.lock().expect("lock bel tray beracun")
    }

    /// Ambil (dan kosongkan) permintaan tampilkan window.
    pub fn take_show(&self) -> bool {
        self.show.swap(false, Ordering::SeqCst)
    }

    /// Ambil (dan kosongkan) permintaan sembunyikan window.
    pub fn take_hide(&self) -> bool {
        self.hide.swap(false, Ordering::SeqCst)
    }

    /// Ambil (dan kosongkan) permintaan keluar dari tray.
    pub fn take_quit(&self) -> bool {
        self.quit.swap(false, Ordering::SeqCst)
    }

    /// Ambil (dan kosongkan) permintaan nyala/matikan sistem dari tray.
    pub fn take_toggle_system(&self) -> bool {
        self.toggle_system.swap(false, Ordering::SeqCst)
    }

    pub fn set_handle(&self, handle: Option<TrayHandle>) {
        *self.handle.lock().expect("lock handle tray beracun") = handle;
    }

    /// Minta tray menggambar ulang menu (label Mulai/Hentikan Sistem
    /// mengikuti status scheduler terbaru). Aman dipanggil GUI;
    /// jangan dari callback tray. Di luar Linux ini no-op.
    #[cfg(target_os = "linux")]
    pub fn refresh_menu(&self) {
        let guard = self.handle.lock().expect("lock handle tray beracun");
        if let Some(handle) = guard.as_ref() {
            let _ = handle.update(|_| {});
        }
    }

    #[cfg(not(target_os = "linux"))]
    pub fn refresh_menu(&self) {}
}

#[cfg(target_os = "linux")]
/// Item tray ksni — hanya menyimpan referensi kontrol + state;
/// semua aksi nyata dilakukan GUI lewat flag.
pub struct SchoolBellTray {
    control: Arc<TrayControl>,
    state: Arc<AppState>,
    icon: Vec<ksni::Icon>,
}

#[cfg(target_os = "linux")]
impl ksni::Tray for SchoolBellTray {
    fn id(&self) -> String {
        "school-bell".to_string()
    }

    fn title(&self) -> String {
        "Ravaa Bell".to_string()
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        let running = self.state.config().scheduler_running;
        ksni::ToolTip {
            title: "Ravaa Bell".to_string(),
            description: if running {
                "Sistem bel berjalan".to_string()
            } else {
                "Sistem bel berhenti".to_string()
            },
            icon_pixmap: self.icon.clone(),
            ..Default::default()
        }
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        self.icon.clone()
    }

    fn activate(&mut self, _x: i32, _y: i32, _xdg_token: Option<String>) {
        self.control.request_show();
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        let running = self.state.config().scheduler_running;
        vec![
            StandardItem {
                label: "Tampilkan Aplikasi".to_string(),
                icon_name: "go-up".to_string(),
                activate: Box::new(|tray: &mut Self, _| tray.control.request_show()),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Sembunyikan Aplikasi".to_string(),
                icon_name: "go-down".to_string(),
                activate: Box::new(|tray: &mut Self, _| tray.control.request_hide()),
                ..Default::default()
            }
            .into(),
            ksni::MenuItem::Separator,
            StandardItem {
                label: if running {
                    "Hentikan Sistem".to_string()
                } else {
                    "Mulai Sistem".to_string()
                },
                icon_name: if running {
                    "media-playback-stop".to_string()
                } else {
                    "media-playback-start".to_string()
                },
                activate: Box::new(|tray: &mut Self, _| tray.control.request_toggle_system()),
                ..Default::default()
            }
            .into(),
            ksni::MenuItem::Separator,
            StandardItem {
                label: "Keluar".to_string(),
                icon_name: "application-exit".to_string(),
                activate: Box::new(|tray: &mut Self, _| tray.control.request_quit()),
                ..Default::default()
            }
            .into(),
        ]
    }

    fn tray_available(&self) {
        tracing::info!("tray: SNI tersedia lagi");
        self.control.set_available(true);
    }

    fn tray_unavailable(&self, _reason: ksni::Error) -> bool {
        tracing::warn!("tray: SNI tidak tersedia sementara");
        self.control.set_available(false);
        // Tetap hidup dan tunggu SNI tersedia lagi.
        true
    }
}

/// Buat dan jalankan tray di background. `assume_sni_available`
/// membuat spawn tetap berhasil walau host SNI belum siap (mis.
/// autostart sebelum desktop selesai naik); ketersediaan nyata
/// dilaporkan lewat callback `tray_available`/`tray_unavailable`.
#[cfg(target_os = "linux")]
pub fn spawn_tray(
    state: Arc<AppState>,
    control: Arc<TrayControl>,
) -> Result<TrayHandle, TrayError> {
    use ksni::blocking::TrayMethods as _;
    let tray = SchoolBellTray {
        control: control.clone(),
        state,
        icon: load_icon(),
    };
    let handle = tray.assume_sni_available(true).spawn()?;
    control.set_available(true);
    Ok(handle)
}

/// Di luar Linux tray native belum tersedia pada build ini.
/// Mengembalikan error agar pemanggil memakai fallback dialog
/// konfirmasi keluar yang sudah ada di GUI.
#[cfg(not(target_os = "linux"))]
pub fn spawn_tray(
    _state: Arc<AppState>,
    _control: Arc<TrayControl>,
) -> Result<TrayHandle, TrayError> {
    Err("tray native Windows belum tersedia".into())
}

#[cfg(target_os = "linux")]
/// Ikon tray dari `assets/icons/schoolbell.png` (ikon yang sama
/// dengan v1 dan file `.desktop` autostart), diperkecil ke 64×64
/// dan diubah RGBA → ARGB32 untuk SNI. Gagal decode bukan fatal:
/// host akan memakai nama ikon dari `id`.
fn load_icon() -> Vec<ksni::Icon> {
    use image::GenericImageView as _;
    let bytes = include_bytes!("../assets/icons/schoolbell.png");
    match image::load_from_memory_with_format(bytes, image::ImageFormat::Png) {
        Ok(img) => {
            let img = img.resize(64, 64, image::imageops::FilterType::Lanczos3);
            let (width, height) = img.dimensions();
            let mut data = img.to_rgba8().into_vec();
            rgba_to_argb(&mut data);
            vec![ksni::Icon {
                width: width as i32,
                height: height as i32,
                data,
            }]
        }
        Err(e) => {
            tracing::warn!("ikon tray gagal dimuat ({e:#}); host memakai ikon nama");
            Vec::new()
        }
    }
}

#[cfg(target_os = "linux")]
/// Putar tiap piksel RGBA → ARGB (kebutuhan format SNI IconPixmap).
fn rgba_to_argb(data: &mut [u8]) {
    let (chunks, _sisa) = data.as_chunks_mut::<4>();
    for pixel in chunks {
        pixel.rotate_right(1);
    }
}

/// File pemulihan GUI di sebelah `config.json`: ditulis proses
/// GUI anak saat ditutup ke tray, dibaca proses induk untuk
/// membuka GUI anak berikutnya di tab/profil yang sama (lewat
/// env `SCHOOL_BELL_RESTORE_*`).
pub fn restore_path(config_file: &std::path::Path) -> std::path::PathBuf {
    config_file.with_file_name("gui_restore.txt")
}

/// Tulis data pemulihan GUI (`"<tab_index> <profile_id|->"`).
pub fn write_restore_file(path: &std::path::Path, data: &GuiRestoreData) {
    let prof = data
        .selected_profile
        .map(|p| p.to_string())
        .unwrap_or_default();
    let _ = std::fs::write(path, format!("{} {}\n", data.tab_index, prof));
}

/// Baca data pemulihan GUI; `None` bila file tidak ada/rusak.
pub fn read_restore_file(path: &std::path::Path) -> Option<GuiRestoreData> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut parts = text.split_whitespace();
    let tab_index: usize = parts.next()?.parse().ok()?;
    let selected_profile = parts.next().and_then(|s| s.parse::<i64>().ok());
    Some(GuiRestoreData {
        tab_index,
        selected_profile,
    })
}

/// Notifikasi desktop "bel berbunyi" (padanan pesan tray v1).
/// Dikirim dari thread lepas agar tidak memblokir GUI.
#[cfg(target_os = "linux")]
pub fn notify_bell(schedule_name: &str) {
    let name = schedule_name.to_string();
    std::thread::spawn(move || {
        let result = notify_rust::Notification::new()
            .appname("Ravaa Bell")
            .summary("Bel Berbunyi")
            .body(&name)
            .icon("schoolbell")
            .show();
        if let Err(e) = result {
            tracing::debug!("notifikasi bel tray gagal: {e:#}");
        }
    });
}

#[cfg(not(target_os = "linux"))]
pub fn notify_bell(_schedule_name: &str) {}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn flag_permintaan_dikonsumsi_sekali() {
        let c = TrayControl::new();
        assert!(!c.is_available());
        assert!(!c.take_show());
        c.request_show();
        assert!(c.take_show());
        assert!(!c.take_show(), "flag tampil harus kosong setelah diambil");

        c.request_quit();
        assert!(c.take_quit());
        assert!(!c.take_quit());

        c.request_toggle_system();
        assert!(c.take_toggle_system());
        assert!(!c.take_toggle_system());

        c.set_available(true);
        assert!(c.is_available());
        c.set_available(false);
        assert!(!c.is_available());
        // Refresh tanpa handle (tray mati) tidak boleh panik.
        c.refresh_menu();
    }

    #[test]
    fn rgba_berubah_jadi_argb() {
        let mut data = vec![10, 20, 30, 40, 1, 2, 3, 4];
        rgba_to_argb(&mut data);
        assert_eq!(data, vec![40, 10, 20, 30, 4, 1, 2, 3]);
    }

    #[test]
    fn ikon_tray_terdecode_dari_png_bawaan() {
        let icons = load_icon();
        assert_eq!(icons.len(), 1, "ikon PNG bawaan harus terdecode");
        let icon = &icons[0];
        assert!(icon.width > 0 && icon.height > 0);
        assert_eq!(
            icon.data.len(),
            (icon.width * icon.height * 4) as usize,
            "data ARGB harus tepat width*height*4"
        );
    }

    #[test]
    fn baseline_bel_dan_restore_dan_quit() {
        let c = TrayControl::new();
        // Bel pertama hanya baseline, bel SUCCESS berikutnya notifikasi.
        assert!(!c.note_bell(10, true));
        assert!(!c.note_bell(10, true), "id sama tidak dinotifikasi ulang");
        assert!(c.note_bell(11, true));
        // Bel manual/failed tetap menggerakkan baseline tanpa notifikasi.
        assert!(!c.note_bell(12, false));
        assert_eq!(c.bell_baseline(), Some(12));
        // Riwayat dibersihkan (id mundur): baseline ikut mundur.
        assert!(!c.note_bell(3, true));
        assert_eq!(c.bell_baseline(), Some(3));

        assert!(!c.quit_confirmed());
        c.mark_quit_confirmed();
        assert!(c.quit_confirmed());

        c.request_show();
        assert!(c.peek_show());
        assert!(c.take_show());
        assert!(!c.peek_show());
    }

    #[test]
    fn file_restore_bulat() {
        let dir =
            std::env::temp_dir().join(format!("school-bell-restore-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("gui_restore.txt");
        assert_eq!(read_restore_file(&path), None);
        let data = GuiRestoreData {
            tab_index: 3,
            selected_profile: Some(7),
        };
        write_restore_file(&path, &data);
        assert_eq!(read_restore_file(&path), Some(data));
        write_restore_file(
            &path,
            &GuiRestoreData {
                tab_index: 0,
                selected_profile: None,
            },
        );
        assert_eq!(
            read_restore_file(&path),
            Some(GuiRestoreData {
                tab_index: 0,
                selected_profile: None
            })
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
