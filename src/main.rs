//! School Bell Automation v2 — entrypoint desktop GNU/Linux.
//!
//! Satu binary, tiga peran:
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
//! - **Dialog keluar** (`--exit-dialog`): jendela kecil konfirmasi
//!   keluar untuk menu Keluar tray saat GUI utama sedang sembunyi,
//!   supaya window utama tidak ikut terbuka hanya untuk dialog.
//!   Induk menunggu hasil proses ini (stdin-nya tetap terbuka).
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
    if std::env::args().any(|a| a == "--exit-dialog") {
        std::process::exit(exit_dialog());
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

/// Aplikasi dialog keluar kecil (jendela egui tersendiri, tanpa
/// GUI utama). Keputusan dibagi ke induk lewat `hasil`.
struct DialogKeluar {
    hasil: Arc<std::sync::Mutex<Option<i32>>>,
}

impl eframe::App for DialogKeluar {
    fn update(&mut self, ctx: &eframe::egui::Context, _frame: &mut eframe::Frame) {
        use eframe::egui;
        let p = school_bell::ui::theme::apply(ctx, "dark-v1", 0.85);
        let mut hasil = self.hasil.lock().expect("hasil dialog beracun");
        let mut batal = false;
        let mut keluar = false;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(p.surface)
                    .rounding(egui::Rounding::same(8.0))
                    .inner_margin(egui::Margin::same(20.0)),
            )
            .show(ctx, |ui| {
                ui.set_width(340.0);
                ui.set_min_width(340.0);
                ui.set_max_width(340.0);
                ui.label(
                    egui::RichText::new(
                        "Sistem bel akan berhenti dan aplikasi keluar.\nYakin ingin keluar?",
                    )
                    .color(p.on_surface),
                );
                ui.add_space(16.0);
                let gap = ui.spacing().item_spacing.x.max(8.0);
                let col = ((ui.available_width() - gap) / 2.0).max(120.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    ui.allocate_ui_with_layout(
                        egui::vec2(col, 40.0),
                        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                        |ui| {
                            ui.set_min_width(col);
                            ui.set_max_width(col);
                            ui.set_min_height(40.0);
                            if ui
                                .add_sized(
                                    [col, 40.0],
                                    egui::Button::new(egui::RichText::new("Batal").strong())
                                        .fill(p.surface_low)
                                        .rounding(egui::Rounding::same(10.0)),
                                )
                                .clicked()
                            {
                                batal = true;
                            }
                        },
                    );
                    ui.allocate_ui_with_layout(
                        egui::vec2(col, 40.0),
                        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                        |ui| {
                            ui.set_min_width(col);
                            ui.set_max_width(col);
                            ui.set_min_height(40.0);
                            if ui
                                .add_sized(
                                    [col, 40.0],
                                    egui::Button::new(
                                        egui::RichText::new("Keluar")
                                            .strong()
                                            .color(p.on_error_container),
                                    )
                                    .fill(p.error_container)
                                    .rounding(egui::Rounding::same(10.0)),
                                )
                                .clicked()
                            {
                                keluar = true;
                            }
                        },
                    );
                });
            });
        if keluar {
            *hasil = Some(3);
        } else if batal || ctx.input(|i| i.viewport().close_requested()) {
            if batal {
                *hasil = Some(0);
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                *hasil = Some(0);
            }
        }
        if hasil.is_some() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
    }
}

/// Peran dialog keluar (`--exit-dialog`): SATU jendela kecil egui
/// tanpa seluruh GUI utama. Induk menunggu proses ini selesai;
/// kode 3 = user memilih Keluar, selain itu = batal.
fn exit_dialog() -> i32 {
    let state = build_state();
    let cfg = state.config();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Keluar dari Ravaa Bell")
            .with_inner_size([380.0, 165.0])
            .with_min_inner_size([380.0, 150.0])
            .with_resizable(false)
            .with_window_level(eframe::egui::WindowLevel::AlwaysOnTop),
        ..Default::default()
    };
    let hasil = Arc::new(std::sync::Mutex::new(None::<i32>));
    let hasil_app = hasil.clone();
    let app = DialogKeluar { hasil: hasil_app };
    let result = eframe::run_native(
        "Keluar dari Ravaa Bell",
        options,
        Box::new(move |cc| {
            school_bell::ui::theme::apply(&cc.egui_ctx, &cfg.theme, cfg.ui_scale);
            Ok(Box::new(app) as Box<dyn eframe::App>)
        }),
    );
    match result {
        Ok(()) => hasil.lock().expect("hasil dialog beracun").unwrap_or(0),
        Err(e) => {
            tracing::error!("dialog keluar gagal: {e:#}");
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
    // (dialog keluar memakai spawn_exit_dialog di bawah)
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

/// Spawn proses dialog keluar kecil (`--exit-dialog`). Dibandingkan
/// membuka GUI utama, proses ini hanya menggambar satu jendela
/// konfirmasi — window utama tetap sembunyi di tray.
fn spawn_exit_dialog(_state: &Arc<AppState>) -> std::io::Result<std::process::Child> {
    std::process::Command::new(std::env::current_exe()?)
        .arg("--exit-dialog")
        .stdin(std::process::Stdio::piped())
        .spawn()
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
                // GUI utama sedang sembunyi: tampilkan HANYA dialog
                // keluar kecil (proses --exit-dialog), bukan window
                // utama. Induk menunggu hasilnya tanpa memblokir
                // scheduler (thread ini tidur 250ms per putaran).
                tray_control.take_quit();
                match spawn_exit_dialog(&state) {
                    Ok(mut dlg) => {
                        // Biarkan stdin dialog tetap terbuka-thread
                        // pembaca di anak akan keluar sendiri saat
                        // proses induk... tidak: stdin kita tutup
                        // setelah wait agar anak tidak menggantung.
                        let code = dlg.wait().ok().and_then(|s| s.code());
                        if code == Some(3) {
                            tracing::info!(
                                "keluar dikonfirmasi dari dialog tray — aplikasi berhenti"
                            );
                            break;
                        }
                        tracing::info!("dialog keluar dibatalkan (kode {code:?}) — tetap di tray");
                    }
                    Err(e) => tracing::error!("gagal membuka dialog keluar: {e:#}"),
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
