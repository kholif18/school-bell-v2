//! School Bell Automation v2 — entrypoint desktop GNU/Linux.
//!
//! Satu binary, dua peran:
//! - **Induk** (default): thread scheduler + web dashboard, ikon
//!   tray sistem, dan loop kendali proses GUI anak. Berjalan
//!   terus walau window ditutup — bel tetap berbunyi dari tray.
//! - **Anak GUI** (`--gui-child`): hanya window egui + thread
//!   audio (uji bel dari GUI). Dibuat induk saat aplikasi dibuka
//!   dari tray, exited saat window ditutup ke tray. Cara inilah
//!   yang bersih di Wayland maupun X11: di Wayland `set_visible`
//!   winit adalah no-op dan unminimize dari klien dilarang, jadi
//!   window tidak bisa disembunyikan dari dalam loop egui yang
//!   sama; proses anak yang keluar membuat kompositor langsung
//!   menghapus window-nya tanpa sisa.
//!
//! Perintah tray diteruskan induk ke anak lewat stdin anak
//! (`show`/`hide`/`quit`/`sync`). Kode keluar anak: `0` =
//! ditutup ke tray, `3` = keluar dikonfirmasi di dialog, `1` =
//! gagal start. Config bersama lewat file config (induk memuat
//! ulang dari disk tiap 250ms; anak diminta sinkron oleh induk).

use school_bell::audio::spawn_audio_thread;
use school_bell::state::AppState;
use school_bell::ui::SchoolBellApp;
use std::io::{BufRead, Write};
use std::sync::Arc;
use tracing_subscriber::EnvFilter;

fn main() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(school_bell::state::log_writer)
        .with_ansi(false)
        .init();

    if std::env::args().any(|a| a == "--gui-child") {
        std::process::exit(gui_child());
    }
    parent_main();
}

/// Bangun `AppState` bersama (path XDG + config + DB + audio).
fn build_state() -> Arc<AppState> {
    let paths = school_bell::paths::Paths::resolve();
    if let Err(e) = paths.ensure_dirs() {
        tracing::error!("gagal membuat folder data: {e:#}");
    }
    let audio = spawn_audio_thread();
    match AppState::new(paths, audio) {
        Ok(s) => s,
        Err(e) => {
            tracing::error!("gagal inisialisasi aplikasi: {e:#}");
            eprintln!("School Bell gagal start: {e:#}");
            std::process::exit(1);
        }
    }
}

/// Pilihan viewport bersama untuk kedua peran.
fn viewport_options(cfg: &school_bell::config::AppConfig) -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Ravaa Bell")
            // Ukuran awal 800x600 (monitor kecil PC sekolah) bila belum
            // ada ukuran tersimpan; bila ada, ukuran terakhir user yang
            // dipakai dan hanya dibatasi ke ukuran monitor kecil sekali
            // di awal oleh `clamp_startup_size` di GUI. Minimum kecil
            // agar window bisa diperkecil mengikuti monitor kecil.
            .with_inner_size(if cfg.window_width >= 300.0 && cfg.window_height >= 200.0 {
                [cfg.window_width, cfg.window_height]
            } else {
                [800.0, 600.0]
            })
            .with_min_inner_size([700.0, 460.0]),
        ..Default::default()
    }
}

/// Peran anak GUI: jalankan satu loop egui lalu keluar dengan
/// kode penutup (lihat doc modul). Tanpa scheduler/web/tray —
/// semua itu milik induk.
fn gui_child() -> i32 {
    let state = build_state();

    let control = Arc::new(school_bell::tray::TrayControl::new());
    // Tray di proses ini hanya alat komunikasi dari induk; close
    // selalu berarti "tutup ke tray" (proses anak keluar), dan
    // notifikasi bel dikirim induk saja.
    control.set_available(true);
    control.set_notify_enabled(false);

    // Teruskan perintah induk dari stdin ("show"/"hide"/"quit"/"sync")
    // ke flag yang dipoll GUI. Stdin tertutup = induk mati → anak
    // ikut keluar agar tidak jadi proses yatim.
    let control_reader = control.clone();
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        for line in stdin.lock().lines() {
            match line {
                Ok(l) => match l.trim() {
                    "show" => control_reader.request_show(),
                    "hide" => control_reader.request_hide(),
                    "quit" => control_reader.request_quit(),
                    "sync" => control_reader.request_sync(),
                    _ => {}
                },
                Err(_) => break,
            }
        }
        std::process::exit(0);
    });

    let cfg = state.config();
    let restore = restore_from_env();
    let control_gui = control.clone();
    let result = eframe::run_native(
        "Ravaa Bell",
        viewport_options(&cfg),
        Box::new(move |cc| {
            school_bell::ui::theme::apply(&cc.egui_ctx, &cfg.theme, cfg.ui_scale);
            let mut app = SchoolBellApp::new(state, cc);
            app.set_tray(control_gui);
            if let Some(r) = &restore {
                app.apply_restore(r);
            }
            Ok(Box::new(app) as Box<dyn eframe::App>)
        }),
    );
    match result {
        Ok(()) => {
            if control.quit_confirmed() {
                3
            } else {
                0
            }
        }
        Err(e) => {
            tracing::error!("GUI gagal jalan: {e:#}");
            1
        }
    }
}

/// Data pemulihan GUI dari env yang dipasang induk saat spawn.
fn restore_from_env() -> Option<school_bell::tray::GuiRestoreData> {
    let tab_index: usize = std::env::var("SCHOOL_BELL_RESTORE_TAB")
        .ok()?
        .parse()
        .ok()?;
    let selected_profile = std::env::var("SCHOOL_BELL_RESTORE_PROFILE")
        .ok()
        .and_then(|v| v.parse::<i64>().ok());
    Some(school_bell::tray::GuiRestoreData {
        tab_index,
        selected_profile,
    })
}

/// Buat proses GUI anak baru (stdin dipipe untuk perintah tray).
fn spawn_gui_child(
    state: &Arc<AppState>,
) -> std::io::Result<(std::process::Child, std::process::ChildStdin)> {
    let restore_path = school_bell::tray::restore_path(&state.paths.config_file());
    let restore = school_bell::tray::read_restore_file(&restore_path);
    let _ = std::fs::remove_file(&restore_path);

    let mut cmd = std::process::Command::new(std::env::current_exe()?);
    cmd.arg("--gui-child").stdin(std::process::Stdio::piped());
    if let Some(r) = restore {
        cmd.env("SCHOOL_BELL_RESTORE_TAB", r.tab_index.to_string());
        if let Some(pid) = r.selected_profile {
            cmd.env("SCHOOL_BELL_RESTORE_PROFILE", pid.to_string());
        }
    }
    let mut child = cmd.spawn()?;
    let stdin = child.stdin.take().expect("stdin anak harus dipipe");
    Ok((child, stdin))
}

fn send_line(stdin: &mut Option<std::process::ChildStdin>, line: &str) {
    if let Some(s) = stdin.as_mut() {
        let _ = writeln!(s, "{line}");
        let _ = s.flush();
    }
}

/// Peran induk: scheduler + web + tray, dan loop kendali proses
/// GUI anak. Berjalan sampai keluar dikonfirmasi di dialog GUI
/// (kode keluar anak 3) — lalu proses ini berhenti total.
fn parent_main() {
    let state = build_state();
    sync_autostart(&state);
    school_bell::scheduler::spawn_scheduler(state.clone());
    #[cfg(feature = "web")]
    school_bell::web::spawn_web_server(state.clone());

    // Tray sistem seperti v1: close window menyembunyikan ke tray,
    // aplikasi tetap jalan. Gagal tray bukan fatal — GUI anak lalu
    // memakai dialog konfirmasi keluar seperti semula.
    let tray_control = Arc::new(school_bell::tray::TrayControl::new());
    match school_bell::tray::spawn_tray(state.clone(), tray_control.clone()) {
        Ok(handle) => {
            tray_control.set_handle(Some(handle));
            tracing::info!("ikon tray aktif");
        }
        Err(e) => {
            tracing::warn!(
                "ikon tray tidak tersedia ({e:#}) — tombol close akan menanyakan konfirmasi keluar"
            );
        }
    }

    let mut child: Option<std::process::Child> = None;
    let mut child_stdin: Option<std::process::ChildStdin> = None;
    let mut last_synced_running: Option<bool> = None;
    match spawn_gui_child(&state) {
        Ok((c, s)) => {
            child = Some(c);
            child_stdin = Some(s);
        }
        Err(e) => tracing::error!("gagal membuka GUI: {e:#}"),
    }

    loop {
        // Config bersama: perubahan dari GUI anak (volume, tema,
        // scheduler, ukuran window, ...) tertulis di file config;
        // induk memuat ulang berkala agar scheduler memakai nilai
        // terbaru. Parse gagal saat race tulis aman diabaikan
        // `reload_from_disk`.
        state.config.reload_from_disk();

        if tray_control.take_toggle_system() {
            let v = !state.config().scheduler_running;
            state.config.update(|c| c.scheduler_running = v);
            tray_control.refresh_menu();
            tracing::info!(
                "sistem bel {} dari tray",
                if v { "dimulai" } else { "diberhentikan" }
            );
            if child.is_some() {
                send_line(&mut child_stdin, "sync");
            }
        }
        if tray_control.take_hide() && child.is_some() {
            send_line(&mut child_stdin, "hide");
        }

        if child.is_none() {
            if tray_control.peek_quit() {
                tray_control.take_quit();
                match spawn_gui_child(&state) {
                    Ok((c, s)) => {
                        child = Some(c);
                        child_stdin = Some(s);
                        send_line(&mut child_stdin, "quit");
                    }
                    Err(e) => tracing::error!("gagal membuka GUI untuk dialog keluar: {e:#}"),
                }
            } else if tray_control.peek_show() {
                tray_control.take_show();
                match spawn_gui_child(&state) {
                    Ok((c, s)) => {
                        child = Some(c);
                        child_stdin = Some(s);
                    }
                    Err(e) => tracing::error!("gagal membuka GUI dari tray: {e:#}"),
                }
            }
        } else {
            if tray_control.take_show() {
                send_line(&mut child_stdin, "show");
            }
            if tray_control.take_quit() {
                send_line(&mut child_stdin, "quit");
            }
        }

        // Status scheduler berubah (web/anak): segarkan label tray
        // dan beri tahu anak agar muat ulang config-nya.
        let running = state.config().scheduler_running;
        if last_synced_running != Some(running) {
            last_synced_running = Some(running);
            tray_control.refresh_menu();
            if child.is_some() {
                send_line(&mut child_stdin, "sync");
            }
        }

        poll_bell_once(&tray_control, &state);

        if let Some(c) = &mut child {
            match c.try_wait() {
                Ok(Some(status)) => {
                    child = None;
                    child_stdin = None;
                    if status.code() == Some(3) {
                        tracing::info!("keluar dikonfirmasi dari dialog — aplikasi berhenti");
                        break;
                    }
                    tracing::info!(
                        "window ditutup ke tray (kode {:?}) — aplikasi tetap berjalan",
                        status.code()
                    );
                }
                Ok(None) => {}
                Err(e) => {
                    tracing::warn!("memantau proses GUI gagal: {e:#}");
                    child = None;
                    child_stdin = None;
                }
            }
        }

        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}

/// Cek bel terjadwal terbaru untuk notifikasi tray. Hanya proses
/// induk yang memanggil ini (anak GUI menonaktifkan notifikasinya
/// sendiri) agar tidak ganda.
fn poll_bell_once(control: &school_bell::tray::TrayControl, state: &Arc<AppState>) {
    if let Ok(mut rows) = state.db.list_history(1) {
        if let Some(entry) = rows.pop() {
            if control.note_bell(entry.id, entry.status == "SUCCESS") {
                school_bell::tray::notify_bell(entry.schedule_name.as_deref().unwrap_or("Bel"));
            }
        }
    }
}

/// Terapkan `config.autostart` ke `~/.config/autostart/school-bell.desktop`.
/// Default config = `true`, jadi pertama kali aplikasi jalan (atau
/// diaktifkan lagi dari Pengaturan) file autostart langsung dibuat.
fn sync_autostart(state: &Arc<AppState>) {
    let enabled = state.config().autostart;
    let exec = std::env::current_exe().unwrap_or_else(|_| "school-bell".into());
    let icon = state.paths.find_icon();
    match school_bell::autostart::sync_from_config(enabled, &exec, icon.as_deref()) {
        Ok(file) => tracing::info!("autostart={enabled} -> {}", file.display()),
        Err(e) => tracing::error!("gagal menyinkronkan autostart: {e:#}"),
    }
}
