//! Window utama **Ravaa Bell** — tampilan mengikuti `DESIGN.md` di root
//! repo (token di `src/ui/theme.rs`, referensi rupabentuk di folder
//! `referensi/`): bilah judul, menu atas, konten yang bisa digulir, dan
//! bilah status bawah. Tanpa bilah samping / judul halaman besar /
//! spanduk. Logika bel tidak berubah — halaman hanya memanggil
//! `AppState`/`db`/`config` yang sudah ada.

use crate::db::NewSchedule;
use crate::models::{BellHistory, BellSchedule, Profile, DAY_NAMES};
use crate::state::{AppState, WebStatus};
use crate::ui::theme::{self, Palette};
use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, Timelike};
use eframe::egui;
use std::collections::HashMap;
use std::sync::Arc;

const MONTHS_ID: [&str; 12] = [
    "Januari",
    "Februari",
    "Maret",
    "April",
    "Mei",
    "Juni",
    "Juli",
    "Agustus",
    "September",
    "Oktober",
    "November",
    "Desember",
];

const MONTHS_ID_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

/// Satu baris data libur dari sinkron kalender: (tanggal, nama).
type HolidayRows = Vec<(NaiveDate, String)>;
/// Penerima hasil unduh kalender libur dari thread sinkron (non-blocking).
type HolidaySyncRx = std::sync::mpsc::Receiver<Result<HolidayRows, String>>;

/// Hasil kerja thread pembaruan untuk GUI.
enum UpdateEvent {
    Dicek(crate::update::ReleaseInfo),
    Dipasang(crate::update::HasilPasang),
}

/// Penerima hasil pengecekan/unduhan pembaruan dari thread latar.
type UpdateRx = std::sync::mpsc::Receiver<Result<UpdateEvent, String>>;

/// Penerima hasil pencarian kota dari thread: `(kota yang dicari,
/// hasil)`.
type KotaRx = std::sync::mpsc::Receiver<(String, Result<Vec<crate::adzan::CitySuggest>, String>)>;

/// Form **kota bebas** (Pengaturan → Waktu Adzan & Qiroah): draf ketikan
/// pengguna + saran lokasi dari Nominatim yang diambil di thread
/// terpisah supaya frame GUI tidak tersendat menunggu jaringan.
struct KotaForm {
    /// Isian `TextEdit` — belum tentu tersimpan ke config.
    draft: String,
    /// Salinan `draft` pada frame sebelumnya (mendeteksi ketikan baru).
    seen: String,
    /// Waktu pencarian dijadwalkan (debounce setelah berhenti mengetik).
    due: Option<std::time::Instant>,
    /// Waktu mulai permintaan terakhir — Nominatim maks. 1/detik.
    last_at: Option<std::time::Instant>,
    /// Hasil yang cocok dengan `draft` sekarang (dibuang bila mengetik lagi).
    hasil: Vec<crate::adzan::CitySuggest>,
    /// Alasan saran tidak tersedia (offline / ditolak server).
    error: Option<String>,
    /// Penerima hasil pencarian dari thread (`None` = tidak ada yang jalan).
    rx: Option<KotaRx>,
}

impl KotaForm {
    /// Form kosong yang isinya mengikuti kota yang sedang dipakai.
    fn baru(kota: &str) -> Self {
        Self {
            draft: kota.to_string(),
            seen: kota.to_string(),
            due: None,
            last_at: None,
            hasil: Vec::new(),
            error: None,
            rx: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Jadwal,
    Riwayat,
    Log,
    Pengaturan,
    Bantuan,
}

impl Tab {
    const ALL: [Tab; 5] = [
        Tab::Jadwal,
        Tab::Riwayat,
        Tab::Log,
        Tab::Pengaturan,
        Tab::Bantuan,
    ];

    fn label(self) -> &'static str {
        match self {
            Tab::Jadwal => "Schedules",
            Tab::Riwayat => "History",
            Tab::Log => "Log",
            Tab::Pengaturan => "Settings",
            Tab::Bantuan => "Help",
        }
    }

    /// Tab awal aplikasi: default Schedules; bisa dipaksa lewat env
    /// `SCHOOL_BELL_START_TAB`
    /// (`jadwal`/`riwayat`/`log`/`pengaturan`/`bantuan`)
    /// untuk pengujian & screenshot otomatis tanpa klik mouse.
    fn start_from_env() -> Tab {
        let tab = match std::env::var("SCHOOL_BELL_START_TAB") {
            Ok(v) if v.eq_ignore_ascii_case("riwayat") || v.eq_ignore_ascii_case("history") => {
                Tab::Riwayat
            }
            Ok(v) if v.eq_ignore_ascii_case("log") => Tab::Log,
            Ok(v) if v.eq_ignore_ascii_case("pengaturan") || v.eq_ignore_ascii_case("settings") => {
                Tab::Pengaturan
            }
            Ok(v) if v.eq_ignore_ascii_case("bantuan") || v.eq_ignore_ascii_case("help") => {
                Tab::Bantuan
            }
            _ => Tab::Jadwal,
        };
        tracing::info!("tab awal: {tab:?}");
        tab
    }
}

// ---------------------------------------------------------------------------
// Elemen visual bersama (semua warna dari Palette / token DESIGN.md)
// ---------------------------------------------------------------------------

fn card(ui: &mut egui::Ui, p: &Palette, fill: egui::Color32, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(fill)
        .rounding(egui::Rounding::same(16.0))
        .stroke(egui::Stroke::new(1.0_f32, p.outline))
        .inner_margin(egui::Margin::same(14.0))
        .show(ui, add);
}
/// Teks benar-benar tebal: egui 0.29 tidak punya varian bold otomatis
/// dari `strong()`, jaki pakai keluarga font OpenSans-Bold secara eksplisit.
fn bold_text(text: impl Into<String>, size: f32, color: egui::Color32) -> egui::RichText {
    egui::RichText::new(text.into())
        .font(egui::FontId::new(
            size,
            egui::FontFamily::Name("OpenSans-Bold".into()),
        ))
        .color(color)
}

fn filled_button(
    ui: &mut egui::Ui,
    text: &str,
    fill: egui::Color32,
    fg: egui::Color32,
) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(text).strong().color(fg))
            .fill(fill)
            .rounding(egui::Rounding::same(10.0))
            .min_size(egui::vec2(0.0, 40.0)),
    )
}

/// Tombol selebar kartu (kontrol manual Beranda, aksi bawah halaman).
/// Teks selalu rata tengah: layout baku `Ui` vertikal rata kiri, jadi
/// anak ui dibuat dengan align Center (horizontal + vertikal).
fn wide_button(
    ui: &mut egui::Ui,
    text: &str,
    fill: egui::Color32,
    fg: egui::Color32,
) -> egui::Response {
    let w = ui.available_width();
    ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
        ui.add(
            egui::Button::new(egui::RichText::new(text).strong().color(fg))
                .fill(fill)
                .rounding(egui::Rounding::same(10.0))
                .min_size(egui::vec2(w, 40.0)),
        )
    })
    .inner
}

fn tonal_button(ui: &mut egui::Ui, text: &str, p: &Palette) -> egui::Response {
    filled_button(ui, text, p.surface_high, p.on_surface)
}

fn danger_button(ui: &mut egui::Ui, text: &str, p: &Palette) -> egui::Response {
    filled_button(ui, text, p.error_container, p.on_error_container)
}

fn primary_button(ui: &mut egui::Ui, text: &str, p: &Palette) -> egui::Response {
    filled_button(ui, text, p.primary, p.on_primary)
}

/// Checkbox untuk Pengaturan dengan kotak yang tegas terlihat:
/// kotak kosong memakai `surface_high` + garis `on_variant` 1.5px,
/// dan tanda centang memakai `primary` 2.5px — bawaan egui terlalu
/// samar di atas kartu (kotak nyaris menyatu dengan latar).
/// Style hanya diubah selama checkbox ini digambar (pola sama
/// dengan `add_slider`), widget lain tidak terpengaruh.
fn prominent_checkbox(
    ui: &mut egui::Ui,
    checked: &mut bool,
    text: impl Into<egui::WidgetText>,
    p: &Palette,
) -> egui::Response {
    let style = ui.style();
    let lama = (
        style.visuals.widgets.inactive,
        style.visuals.widgets.hovered,
        style.visuals.widgets.active,
    );
    {
        let s = ui.style_mut();
        for w in [
            &mut s.visuals.widgets.inactive,
            &mut s.visuals.widgets.hovered,
            &mut s.visuals.widgets.active,
        ] {
            w.bg_fill = p.surface_high;
            w.bg_stroke = egui::Stroke::new(1.5_f32, p.on_surface);
            w.fg_stroke = egui::Stroke::new(2.5_f32, p.primary);
        }
    }
    let resp = ui.checkbox(checked, text);
    {
        let s = ui.style_mut();
        s.visuals.widgets.inactive = lama.0;
        s.visuals.widgets.hovered = lama.1;
        s.visuals.widgets.active = lama.2;
    }
    resp
}

/// Sidik jari isi daftar jadwal (semua field tampil) untuk
/// mendeteksi perubahan eksternal dari web dashboard.
fn fingerprint_schedules(list: &[BellSchedule]) -> String {
    list.iter()
        .map(|s| {
            format!(
                "{}:{}:{}:{}:{}:{}:{}",
                s.id,
                s.name,
                s.time,
                s.duration_minutes,
                s.days
                    .iter()
                    .map(|d| d.to_string())
                    .collect::<Vec<_>>()
                    .join(","),
                s.audio_file.as_deref().unwrap_or(""),
                s.is_active as u8
            )
        })
        .collect::<Vec<_>>()
        .join("|")
}

/// Sidik jari daftar profil (id+nama+aktif).
fn fingerprint_profiles(list: &[Profile]) -> String {
    list.iter()
        .map(|p| format!("{}:{}:{}", p.id, p.name, p.is_active as u8))
        .collect::<Vec<_>>()
        .join("|")
}

/// Gambar slider tanpa ketebalan berlebih.
///
/// `interact_size` aplikasi sengaja besar (38px) untuk tombol, dan
/// egui memakai angka yang sama untuk slider — pegangannya ikut
/// besar. Turunkan sementara hanya selama slider digambar.
fn add_slider<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let old = ui.spacing().interact_size.y;
    ui.style_mut().spacing.interact_size.y = old.min(20.0);
    let out = add(ui);
    ui.style_mut().spacing.interact_size.y = old;
    out
}

/// Titik status scheduler di SuperBar: hijau bila bel jalan.
/// Indeks radio perilaku tutup window dari nilai config.
fn perilaku_index(nilai: &str) -> u8 {
    match nilai {
        "tray" => 1,
        "keluar" => 2,
        _ => 0,
    }
}

/// Nilai config dari indeks radio perilaku tutup window.
fn perilaku_dari_index(i: u8) -> &'static str {
    match i {
        1 => "tray",
        2 => "keluar",
        _ => "tanya",
    }
}

/// Tombol selebar `lebar` persis (untuk kolom dialog yang sama
/// lebar): helper tombol biasa hanya mengatur tinggi minimal.
fn tombol_selebar(
    ui: &mut egui::Ui,
    text: &str,
    fill: egui::Color32,
    fg: egui::Color32,
    lebar: f32,
) -> egui::Response {
    ui.add_sized(
        [lebar, 40.0],
        egui::Button::new(egui::RichText::new(text).strong().color(fg))
            .fill(fill)
            .rounding(egui::Rounding::same(10.0))
            .min_size(egui::vec2(lebar, 40.0)),
    )
}

/// Satu sel dialog selebar tetap. Layout di dalamnya dibuat
/// `centered_and_justified` agar tombol benar-benar mengisi sel,
/// bukan mengikuti panjang teksnya.
fn sel_dialog<T>(ui: &mut egui::Ui, lebar: f32, isi: impl FnOnce(&mut egui::Ui) -> T) -> T {
    ui.allocate_ui_with_layout(
        egui::vec2(lebar, 40.0),
        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
        |ui| {
            ui.set_min_width(lebar);
            ui.set_max_width(lebar);
            ui.set_min_height(40.0);
            isi(ui)
        },
    )
    .inner
}

/// Isi dialog pemilih close di dalam window utama (tiga kolom):
/// centang Ingat di atas tombol, lalu
/// Sembunyikan ke Tray | Batal | Keluar.
fn isi_dialog_close(
    ui: &mut egui::Ui,
    p: &Palette,
    ingat: &mut bool,
    aksi: &mut Option<CloseAction>,
) {
    ui.set_width(640.0);
    ui.label(
        egui::RichText::new(
            "Window akan ditutup. Aplikasi tetap berjalan di tray — bel tetap berbunyi — kecuali bila Anda memilih Keluar.",
        )
        .color(p.on_surface),
    );
    ui.add_space(12.0);
    prominent_checkbox(ui, ingat, "Ingat pilihan ini (jangan tanya lagi)", p);
    ui.add_space(10.0);
    let gap = ui.spacing().item_spacing.x.max(8.0);
    let col = ((ui.available_width() - 2.0 * gap) / 3.0).max(110.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        if sel_dialog(ui, col, |ui| {
            tombol_selebar(ui, "Sembunyikan ke Tray", p.primary, p.on_primary, col)
        })
        .clicked()
        {
            *aksi = Some(CloseAction::Tray);
        }
        if sel_dialog(ui, col, |ui| {
            tombol_selebar(ui, "Batal", p.surface_low, p.on_surface, col)
        })
        .clicked()
        {
            *aksi = Some(CloseAction::Batal);
        }
        if sel_dialog(ui, col, |ui| {
            tombol_selebar(ui, "Keluar", p.error_container, p.on_error_container, col)
        })
        .clicked()
        {
            *aksi = Some(CloseAction::Keluar);
        }
    });
}

/// Isi dialog konfirmasi keluar di dalam window utama (dua kolom,
/// tanpa centang ingat: keluar dari tray selalu butuh konfirmasi).
fn isi_dialog_keluar(ui: &mut egui::Ui, p: &Palette, aksi: &mut Option<CloseAction>) {
    ui.set_width(390.0);
    ui.label(
        egui::RichText::new("Sistem bel akan berhenti dan aplikasi keluar.\nYakin ingin keluar?")
            .color(p.on_surface),
    );
    ui.add_space(12.0);
    let gap = ui.spacing().item_spacing.x.max(8.0);
    let col = ((ui.available_width() - gap) / 2.0).max(120.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        if sel_dialog(ui, col, |ui| {
            tombol_selebar(ui, "Batal", p.surface_low, p.on_surface, col)
        })
        .clicked()
        {
            *aksi = Some(CloseAction::Batal);
        }
        if sel_dialog(ui, col, |ui| {
            tombol_selebar(ui, "Keluar", p.error_container, p.on_error_container, col)
        })
        .clicked()
        {
            *aksi = Some(CloseAction::Keluar);
        }
    });
}

fn titik_status(ui: &mut egui::Ui, jalan: bool, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
    ui.painter()
        .circle_filled(rect.center(), 5.0, if jalan { p.ok } else { p.danger });
}

fn pill(ui: &mut egui::Ui, text: &str, fill: egui::Color32, fg: egui::Color32) {
    egui::Frame::none()
        .fill(fill)
        .rounding(egui::Rounding::same(999.0))
        .inner_margin(egui::Margin {
            left: 12.0,
            right: 12.0,
            top: 5.0,
            bottom: 5.0,
        })
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).strong().size(14.0).color(fg));
        });
}

fn day_pill(ui: &mut egui::Ui, name: &str, on: bool, p: &Palette) -> egui::Response {
    let (fill, fg) = if on {
        (p.primary, p.on_primary)
    } else {
        (p.surface_high, p.on_variant)
    };
    ui.add(
        egui::Button::new(egui::RichText::new(name).strong().color(fg))
            .fill(fill)
            .rounding(egui::Rounding::same(999.0))
            .min_size(egui::vec2(48.0, 36.0)),
    )
}

fn variant_label(ui: &mut egui::Ui, text: impl Into<String>, p: &Palette) {
    ui.label(
        egui::RichText::new(text.into())
            .size(14.0)
            .color(p.on_variant),
    );
}

/// Judul kartu (DESIGN.md 20px pada skala 100%; di sini diperkecil
/// agar pas di monitor kecil) — bukan judul halaman besar.
fn section_title(ui: &mut egui::Ui, text: impl Into<String>, p: &Palette) {
    ui.label(
        egui::RichText::new(text.into())
            .size(18.0)
            .strong()
            .color(p.on_surface),
    );
}

/// Ikon garis sederhana per halaman untuk menu bilah samping,
/// digambar langsung dengan painter (tanpa emoji/font ikon).
fn draw_tab_icon(painter: &egui::Painter, c: egui::Pos2, tab: Tab, col: egui::Color32) {
    let stroke = egui::Stroke::new(1.8_f32, col);
    let line = |a: egui::Pos2, b: egui::Pos2| painter.line_segment([a, b], stroke);
    let v = egui::vec2;
    match tab {
        Tab::Jadwal => {
            // Kalender: kotak + garis atas + dua pengikat.
            painter.rect_stroke(
                egui::Rect::from_min_size(c + v(-8.0, -6.0), v(16.0, 15.0)),
                egui::Rounding::same(2.0),
                stroke,
            );
            line(c + v(-8.0, -1.0), c + v(8.0, -1.0));
            line(c + v(-4.0, -9.0), c + v(-4.0, -4.0));
            line(c + v(4.0, -9.0), c + v(4.0, -4.0));
        }
        Tab::Log => {
            // Dokumen daftar: kotak + tiga garis isi.
            painter.rect_stroke(
                egui::Rect::from_min_size(c + v(-6.0, -8.0), v(12.0, 16.0)),
                egui::Rounding::same(2.0),
                stroke,
            );
            line(c + v(-3.0, -3.0), c + v(3.0, -3.0));
            line(c + v(-3.0, 0.0), c + v(3.0, 0.0));
            line(c + v(-3.0, 3.0), c + v(1.0, 3.0));
        }
        Tab::Riwayat => {
            // Jam: lingkaran + jarum.
            painter.circle_stroke(c, 8.0, stroke);
            line(c, c + v(0.0, -5.0));
            line(c, c + v(4.0, 1.5));
        }
        Tab::Pengaturan => {
            // Gir: dua lingkaran + jeruji.
            painter.circle_stroke(c, 3.2, stroke);
            painter.circle_stroke(c, 7.5, stroke);
            for i in 0..8 {
                let a = (i as f32 / 8.0) * std::f32::consts::TAU;
                let d = v(a.sin(), -a.cos());
                line(c + d * 4.6, c + d * 7.5);
            }
        }
        Tab::Bantuan => {
            // Tanda tanya: kait + batang + titik.
            painter.add(egui::Shape::line(
                vec![
                    c + v(-4.0, -2.5),
                    c + v(-3.0, -5.5),
                    c + v(0.0, -7.0),
                    c + v(3.0, -5.5),
                    c + v(4.0, -2.5),
                    c + v(0.0, -0.5),
                ],
                stroke,
            ));
            line(c + v(0.0, -0.5), c + v(0.0, 2.0));
            painter.circle_filled(c + v(0.0, 5.5), 1.6, col);
        }
    }
}

/// Tombol ikon kompak untuk toolbar tabel Jadwal (tanpa emoji — ikon
/// digambar langsung dengan painter, tooltip menjelaskan aksi + pintasan).
#[derive(Clone, Copy)]
enum ToolbarIcon {
    Add,
    StopSound,
    Play,
}

fn paint_toolbar_icon(
    painter: &egui::Painter,
    icon: ToolbarIcon,
    c: egui::Pos2,
    fg: egui::Color32,
) {
    let stroke = egui::Stroke::new(2.0_f32, fg);
    let v = egui::vec2;
    match icon {
        ToolbarIcon::Add => {
            painter.line_segment([c + v(-6.0, 0.0), c + v(6.0, 0.0)], stroke);
            painter.line_segment([c + v(0.0, -6.0), c + v(0.0, 6.0)], stroke);
        }
        ToolbarIcon::StopSound => {
            // Kotak stop solid.
            painter.rect_filled(
                egui::Rect::from_center_size(c, v(11.0, 11.0)),
                egui::Rounding::same(2.0),
                fg,
            );
        }
        ToolbarIcon::Play => {
            // Segitiga play (uji bel).
            painter.add(egui::Shape::convex_polygon(
                vec![c + v(-4.5, -6.5), c + v(7.0, 0.0), c + v(-4.5, 6.5)],
                fg,
                egui::Stroke::NONE,
            ));
        }
    }
}

fn icon_toolbar_button(
    ui: &mut egui::Ui,
    icon: ToolbarIcon,
    fill: egui::Color32,
    fg: egui::Color32,
    tooltip: &str,
    enabled: bool,
) -> egui::Response {
    // Nonaktif: hanya `hover` (tooltip tetap muncul, klik tidak
    // tertangkap, kursor tidak berubah jadi tangan) — pemanggil
    // memilih fill/fg abu-abu untuk keadaan ini.
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), sense);
    let painter = ui.painter();
    let bg = if enabled && resp.hovered() {
        fill.gamma_multiply(1.15)
    } else {
        fill
    };
    painter.rect_filled(rect, egui::Rounding::same(10.0), bg);
    paint_toolbar_icon(painter, icon, rect.center(), fg);
    resp.on_hover_text(tooltip)
}

/// Tombol ikon + teks untuk toolbar tabel Jadwal (tinggi 40px, ikut
/// baris tombol ikon di sebelahnya; ukuran dan ketebalan teksnya sama
/// dengan `primary_button` seperti Bel Pulang). Dipakai **Hentikan
/// Bel** supaya aksinya terbaca tanpa harus menebak makna ikon —
/// ikon stop tanpa keterangan mudah disalahpahami sebagai
/// hapus/berhenti sistem.
fn icon_text_toolbar_button(
    ui: &mut egui::Ui,
    icon: ToolbarIcon,
    fill: egui::Color32,
    fg: egui::Color32,
    text: &str,
    tooltip: &str,
) -> egui::Response {
    let (pad, icon_w, gap) = (14.0_f32, 24.0, 8.0);
    // Teks ditata persis seperti `egui::Button` pada `primary_button`
    // (Bel Pulang): RichText tebal tanpa ukuran eksplisit memakai
    // TextStyle::Button (16px). **Jangan** memakai
    // `text_style_height(Body)` sebagai ukuran FontId — fungsi itu
    // mengembalikan row_height (~20px), sehingga tulisan membesar.
    let galley = egui::WidgetText::RichText(egui::RichText::new(text).strong().color(fg))
        .into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::FontSelection::Default,
        );
    let width = pad + icon_w + gap + galley.size().x + pad;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 40.0), egui::Sense::click());
    let painter = ui.painter();
    let bg = if resp.hovered() {
        fill.gamma_multiply(1.15)
    } else {
        fill
    };
    painter.rect_filled(rect, egui::Rounding::same(10.0), bg);
    let icon_c = egui::pos2(rect.left() + pad + icon_w / 2.0, rect.center().y);
    paint_toolbar_icon(painter, icon, icon_c, fg);
    painter.galley(
        egui::pos2(
            icon_c.x + icon_w / 2.0 + gap,
            rect.center().y - galley.size().y / 2.0,
        ),
        galley,
        fg,
    );
    resp.on_hover_text(tooltip)
}

/// Ikon speaker garis untuk label Volume (kartu Beranda & Pengaturan):
/// badan speaker + dua lengkung gelombang suara.
fn draw_speaker_icon(painter: &egui::Painter, c: egui::Pos2, col: egui::Color32) {
    let stroke = egui::Stroke::new(1.8_f32, col);
    let body = vec![
        egui::pos2(c.x - 8.0, c.y - 2.0),
        egui::pos2(c.x - 3.0, c.y - 2.0),
        egui::pos2(c.x + 2.0, c.y - 6.5),
        egui::pos2(c.x + 2.0, c.y + 6.5),
        egui::pos2(c.x - 3.0, c.y + 2.0),
        egui::pos2(c.x - 8.0, c.y + 2.0),
        egui::pos2(c.x - 8.0, c.y - 2.0),
    ];
    painter.add(egui::Shape::line(body, stroke));
    for r in [5.5_f32, 9.0] {
        let mut arc = Vec::new();
        for i in 0..=10 {
            let t = -1.0 + (i as f32 / 10.0) * 2.0;
            let a = t * 0.9;
            arc.push(egui::pos2(c.x + 1.0 + a.cos() * r, c.y + a.sin() * r));
        }
        painter.add(egui::Shape::line(arc, stroke));
    }
}

/// Satu baris menu bilah samping: ikon + label, latar `primary` bila aktif.
/// Jam analog kecil di kartu Waktu Sekarang (elemen referensi PNG):
/// lingkaran penanda 12, angka 12/3/6/9 dan jarum detik teal
/// (token `Palette::teal`), jarum jam/menit warna teks.
fn draw_analog_clock(
    ui: &mut egui::Ui,
    p: &Palette,
    now: &chrono::DateTime<chrono_tz::Tz>,
    diameter: f32,
) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(diameter, diameter), egui::Sense::hover());
    let c = rect.center();
    let r = diameter / 2.0 - 3.0;
    let painter = ui.painter();
    painter.circle_stroke(c, r, egui::Stroke::new(1.8_f32, p.outline));
    for i in 0..12 {
        let a = (i as f32 / 12.0) * std::f32::consts::TAU;
        let dir = egui::vec2(a.sin(), -a.cos());
        painter.line_segment(
            [c + dir * (r - 5.0), c + dir * (r - 1.5)],
            egui::Stroke::new(1.2_f32, p.on_variant),
        );
    }
    for (label, turns) in [("12", 0.0_f32), ("3", 0.25), ("6", 0.5), ("9", 0.75)] {
        let a = turns * std::f32::consts::TAU;
        let dir = egui::vec2(a.sin(), -a.cos());
        painter.text(
            c + dir * (r * 0.68),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::new(
                (diameter * 0.125).max(8.0),
                egui::FontFamily::Name("OpenSans-Bold".into()),
            ),
            p.teal,
        );
    }
    let sec = now.second() as f32;
    let min = now.minute() as f32 + sec / 60.0;
    let hr = (now.hour() % 12) as f32 + min / 60.0;
    let hand = |turns: f32, len: f32, w: f32, col: egui::Color32| {
        let a = turns * std::f32::consts::TAU;
        painter.line_segment(
            [c, c + egui::vec2(a.sin(), -a.cos()) * len],
            egui::Stroke::new(w, col),
        );
    };
    hand(hr / 12.0, r * 0.5, 2.4, p.on_surface);
    hand(min / 60.0, r * 0.75, 1.8, p.on_surface);
    hand(sec / 60.0, r * 0.85, 1.0, p.teal);
    painter.circle_filled(c, 2.4, p.teal);
}

/// `"07:40"` → `"07.40"` seperti tampilan referensi (format simpan tetap `"HH:MM"`).
fn dot_time(hhmm: &str) -> String {
    hhmm.trim().replace(':', ".")
}

fn minutes_of(hhmm: &str) -> Option<i32> {
    BellSchedule::parse_time(hhmm).map(|(h, m)| h as i32 * 60 + m as i32)
}

fn fmt_hhmm_dot(total_minutes: i32) -> String {
    format!("{:02}.{:02}", (total_minutes / 60) % 24, total_minutes % 60)
}

/// Zona waktu terpilih untuk tampilan; jatuh ke Asia/Jakarta bila
/// nama di config tidak dikenal.
fn tz_config(state: &AppState) -> chrono_tz::Tz {
    state
        .config()
        .timezone
        .parse()
        .unwrap_or_else(|_| "Asia/Jakarta".parse().unwrap())
}

/// Pecah `rang_at` DB (`"2027-01-04 08:20:00"`, tersimpan UTC — lihat
/// `models::rang_at_ke_tz`) → (tanggal ID, jam bertitik) dalam `tz`.
fn tanggal_jam_id(rang_at: &str, tz: chrono_tz::Tz) -> (String, String) {
    let lokal = crate::models::rang_at_ke_tz(rang_at, tz);
    for fmt in [
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%d %H:%M",
    ] {
        if let Ok(dt) = NaiveDateTime::parse_from_str(&lokal, fmt) {
            let day = crate::models::DAY_NAMES_LONG
                [crate::scheduler::weekday_mon0(dt.weekday()) as usize];
            return (
                format!(
                    "{day}, {} {} {}",
                    dt.day(),
                    MONTHS_ID_SHORT[(dt.month() - 1) as usize],
                    dt.year()
                ),
                format!("{:02}.{:02}", dt.hour(), dt.minute()),
            );
        }
    }
    let mut parts = lokal.split(' ');
    let d = parts.next().unwrap_or(&lokal).to_string();
    let t = parts.next().unwrap_or("");
    (d, dot_time(t))
}

// ---------------------------------------------------------------------------
// Aplikasi
// ---------------------------------------------------------------------------

/// Aksi yang dipilih di window close/keluar terpisah.
#[derive(Debug, Clone, Copy, PartialEq)]
enum CloseAction {
    /// Sembunyikan window ke tray (aplikasi tetap jalan).
    Tray,
    /// Batal: window utama tetap tampil.
    Batal,
    /// Bursa keluar aplikasi sungguhan.
    Keluar,
}

pub struct SchoolBellApp {
    state: Arc<AppState>,
    palette: Palette,
    tab: Tab,
    profiles: Vec<Profile>,
    selected_profile: Option<i64>,
    /// Draf jadwal yang bisa diedit; tersimpan ke DB hanya saat Simpan.
    schedules: Vec<BellSchedule>,
    history: Vec<BellHistory>,
    notice: Option<(String, bool)>, // (pesan, is_error) — tampil sementara di bilah status
    notice_until: Option<std::time::Instant>,
    quit_confirm_open: bool,
    quit_confirmed: bool,
    /// Dialog di dalam window utama saat tombol X ditekan dan
    /// `perilaku_tutup` masih `"tanya"`: tampilkan / sembunyikan ke
    /// tray / keluar, dengan centang "Ingat pilihan ini" yang
    /// menulis config permanen. Dialog internal dipilih agar tidak
    /// hilang di belakang window utama pada Wayland.
    close_prompt_open: bool,
    close_remember: bool,
    /// Proses GUI anak memang sedang ditutup (ke tray atau keluar).
    /// `ViewportCommand::Close` yang kita kirim sendiri akan muncul
    /// lagi sebagai `close_requested` pada pass berikutnya; tanpa
    /// penanda ini handler di awal frame menganggapnya klik X baru
    /// dan membatalkan/membuka dialog lagi selamanya.
    penutupan_diproses: bool,
    /// Satu event close lama yang harus diabaikan pada frame
    /// berikutnya setelah dialog dibatalkan. eframe sudah
    /// membersihkan event jalur winit setelah frame, tetapi
    /// `ViewportCommand::Close` internal bisa muncul sekali lagi
    /// pada pass berikutnya; penanda satu kali ini mencegahnya
    /// membuka kembali dialog yang baru saja dibatalkan.
    abaikan_close_lama: bool,
    /// Edge-trigger close: tetap true selama egui masih melaporkan
    /// satu permintaan close yang sama. Setelah event itu lenyap
    /// satu frame, klik X berikutnya dianggap permintaan baru.
    close_masih_aktif: bool,
    /// Aksi yang dipilih di dialog close/keluar, diterapkan setelah
    /// dialog selesai digambar pada frame yang sama.
    pending_close_action: Option<CloseAction>,
    /// Draf pilihan radio Pengaturan → Perilaku Window (0=tanya,
    /// 1=tray, 2=keluar); diterapkan langsung saat berubah.
    perilaku_tutup_draft: u8,
    /// Kontrol tray sistem (`crate::tray`): tombol close menyembunyikan
    /// window ke tray bila tray tersedia; keluar hanya dari menu tray.
    tray: Arc<crate::tray::TrayControl>,
    /// Window sedang disembunyikan ke tray (aplikasi tetap jalan).
    window_hidden: bool,
    /// Status scheduler terakhir yang diketahui menu tray, untuk
    /// menyegarkan label Mulai/Hentikan Sistem bila berubah.
    tray_last_running: Option<bool>,
    /// Sidik jari daftar jadwal/profil terakhir yang dimuat GUI,
    /// untuk mendeteksi perubahan eksternal (web dashboard di
    /// proses lain) tanpa reload manual. Lihat
    /// `refresh_external_changes`.
    schedules_fp: Option<String>,
    profiles_fp: Option<String>,
    /// Tekstur QRIS — didekode sekali lalu disimpan (gambar besar,
    /// jangan didekode ulang tiap frame); ditampilkan di tab Help.
    qris_texture: Option<egui::TextureHandle>,
    last_window_save: Option<std::time::Instant>,

    new_profile_name: String,
    pending_delete_profile: Option<i64>,
    pending_delete_schedule: Option<i64>,
    pending_clear_history: bool,

    form_name: String,
    form_time: String,
    form_duration: String,
    form_days: [bool; 7],
    form_audio: String,
    show_add_form: bool,
    wide_layout: bool,
    show_new_profile: bool,
    renaming_profile_id: Option<i64>,
    rename_draft: String,
    /// Beri fokus ke field Ubah Nama pada frame berikutnya setelah
    /// menu klik-kanan memilihnya.
    rename_focus_pending: bool,
    /// Tinggi terakhir blok bawah sidebar yang sticky (tombol profil +
    /// kotak Web Dashboard), diukur tiap frame agar daftar profil di
    /// atasnya bisa digulir pada sisa ruang yang pas.
    sidebar_bottom_height: f32,
    /// Tinggi chrome tabel Jadwal di luar area gulir baris (header +
    /// pemisah + toolbar), diukur tiap frame agar area baris memenuhi
    /// sisa tinggi panel utama (full window).
    jadwal_chrome_height: f32,
    /// id jadwal bel berikutnya yang sudah digulirkan ke tampilan;
    /// `None` = belum pernah, atau bel berikutnya sudah berganti/
    /// tidak ada di daftar ini (di-reset agar tabel bergulir lagi
    /// saat kembali cocok).
    next_scroll_for: Option<i64>,
    /// Pembatas ukuran awal jendela ke monitor sudah dicoba/diterapkan.
    startup_size_checked: bool,
    /// Ukuran hasil clamp startup; tidak disimpan balik ke config
    /// agar ukuran pilihan user di monitor besar tidak hilang saat
    /// aplikasi dibuka di monitor kecil (mis. 800x600).
    startup_clamped_size: Option<egui::Vec2>,
    log_filter_draft: String,
    /// Jadwal yang sedang diubah lewat window form (`None` = tambah baru).
    editing_schedule_id: Option<i64>,
    editing_active: bool,
    /// Baris tabel Jadwal terpilih (untuk tombol toolbar Edit/Hapus/Tes).
    selected_schedule_id: Option<i64>,
    /// Urutan tabel Jadwal: false = urut Mulai, true = urut Nama.
    sort_by_name: bool,
    sort_desc: bool,
    /// Durasi pemakaian profil terpilih: 0=hari ini, 1=rentang, 2=seterusnya.
    profil_duration: u8,
    range_from_draft: String,
    range_until_draft: String,
    /// Field tanggal yang sedang dipilih lewat kalender popup:
    /// 0 = Dari, 1 = Sampai (`None` = popup tertutup).
    calendar_for: Option<u8>,
    calendar_month: NaiveDate,
    /// Posisi pojok kiri-atas popup kalender (di bawah ikon yang diklik).
    calendar_anchor: egui::Pos2,
    history_failed_only: bool,

    volume_draft: i32,
    /// Teks nilai volume yang bisa diketik manual (disinkronkan di save_volume).
    volume_text: String,
    /// Akumulator gulir mouse volume: wheel kecil/inersia dikumpulkan
    /// dulu lalu diterapkan pelan (maks. 5 step per frame), tidak loncat.
    volume_wheel_acc: f32,
    autostart_draft: bool,
    web_draft: bool,
    timezone_draft: String,
    manual_audio_draft: String,
    /// Draf "Nada Bel Pulang" (Pengaturan → Suara).
    pulang_audio_draft: String,
    /// Draf toggle bel adzan — centang terpisah dari qiroah
    /// (Pengaturan → Waktu Adzan & Qiroah).
    adzan_draft: bool,
    /// Draf toggle bel qiroah (Pengaturan → Waktu Adzan & Qiroah).
    qiroah_draft: bool,
    /// Draf jeda qiroah sebelum adzan, menit (Pengaturan → Waktu Adzan).
    adzan_qiroah_draft: u8,
    /// Teks status adzan (waktu hari ini / hasil sinkron) — diperbarui
    /// tiap frame selama kartu Waktu Adzan tampil.
    adzan_status: String,
    /// Form kota bebas + saran Nominatim (Pengaturan → Waktu Adzan).
    kota: KotaForm,
    /// Salinan `AppState.schedules_rev` terakhir; bila berubah, tabel
    /// jadwal dimuat ulang (scheduler mengubah jam adzan harian).
    sched_rev_seen: u64,
    /// Draf URL kalender libur `.ics` (Pengaturan → Data dan hari libur).
    holiday_ics_draft: String,
    /// Hasil unduh kalender libur dari thread sinkron (non-blocking).
    holiday_sync_rx: Option<HolidaySyncRx>,
    /// Ringkasan data libur tersinkron untuk label Pengaturan.
    holiday_summary: String,
    /// Konfirmasi dua-langkah "Hapus Data Libur".
    holiday_clear_armed: bool,
    /// Status Pembaruan di tab Bantuan.
    update_rx: Option<UpdateRx>,
    update_rilis: Option<crate::update::ReleaseInfo>,
    update_sedang_cek: bool,
    update_sedang_pasang: bool,
    update_pesan: String,
    update_cek_pernah: bool,
    ui_scale_draft: f32,
}

impl SchoolBellApp {
    pub fn new(state: Arc<AppState>, cc: &eframe::CreationContext<'_>) -> Self {
        Self::new_with_ctx(state, &cc.egui_ctx)
    }

    pub fn new_with_ctx(state: Arc<AppState>, ctx: &egui::Context) -> Self {
        let cfg = state.config();
        let palette = theme::apply(ctx, &cfg.theme, cfg.ui_scale);
        let today0 = Local::now().date_naive();
        let range_from0 = today0.format("%Y-%m-%d").to_string();
        let range_until0 = (today0 + chrono::Duration::days(6))
            .format("%Y-%m-%d")
            .to_string();
        let mut app = Self {
            state,
            palette,
            tab: Tab::start_from_env(),
            profiles: Vec::new(),
            selected_profile: None,
            schedules: Vec::new(),
            history: Vec::new(),
            notice: None,
            notice_until: None,
            quit_confirm_open: false,
            quit_confirmed: false,
            close_prompt_open: false,
            close_remember: false,
            penutupan_diproses: false,
            abaikan_close_lama: false,
            close_masih_aktif: false,
            pending_close_action: None,
            perilaku_tutup_draft: perilaku_index(&cfg.perilaku_tutup),
            tray: Arc::new(crate::tray::TrayControl::new()),
            window_hidden: false,
            tray_last_running: None,
            schedules_fp: None,
            profiles_fp: None,
            qris_texture: None,
            last_window_save: None,
            new_profile_name: String::new(),
            pending_delete_profile: None,
            pending_delete_schedule: None,
            pending_clear_history: false,
            form_name: String::new(),
            form_time: "07:00".to_string(),
            form_duration: "40".to_string(),
            form_days: [true, true, true, true, true, true, false],
            form_audio: String::new(),
            show_add_form: false,
            wide_layout: false,
            show_new_profile: false,
            renaming_profile_id: None,
            rename_draft: String::new(),
            rename_focus_pending: false,
            sidebar_bottom_height: 380.0,
            jadwal_chrome_height: 170.0,
            next_scroll_for: None,
            startup_size_checked: false,
            startup_clamped_size: None,
            log_filter_draft: String::new(),
            editing_schedule_id: None,
            editing_active: true,
            selected_schedule_id: None,
            sort_by_name: false,
            sort_desc: false,
            profil_duration: 2,
            range_from_draft: range_from0,
            range_until_draft: range_until0,
            calendar_for: None,
            calendar_month: today0.with_day(1).unwrap_or(today0),
            calendar_anchor: egui::Pos2::ZERO,
            history_failed_only: false,
            volume_draft: cfg.volume as i32,
            volume_text: cfg.volume.to_string(),
            volume_wheel_acc: 0.0,
            autostart_draft: cfg.autostart,
            web_draft: cfg.web_enabled,
            timezone_draft: cfg.timezone.clone(),
            manual_audio_draft: cfg.manual_bell_audio.clone(),
            pulang_audio_draft: cfg.pulang_audio.clone(),
            adzan_draft: cfg.adzan_enabled,
            qiroah_draft: cfg.adzan_qiroah_enabled,
            adzan_qiroah_draft: cfg.adzan_qiroah_minutes,
            adzan_status: String::new(),
            kota: KotaForm::baru(&cfg.adzan_city),
            sched_rev_seen: 0,
            holiday_ics_draft: cfg.holiday_ics_url.clone(),
            holiday_sync_rx: None,
            holiday_summary: String::new(),
            holiday_clear_armed: false,
            update_rx: None,
            update_rilis: None,
            update_sedang_cek: false,
            update_sedang_pasang: false,
            update_pesan: String::new(),
            update_cek_pernah: false,
            ui_scale_draft: cfg.ui_scale,
        };
        app.reload_profiles();
        app.selected_profile = app
            .profiles
            .iter()
            .find(|p| p.is_active)
            .map(|p| p.id)
            .or_else(|| app.profiles.first().map(|p| p.id));
        app.reload_schedules();
        app.reload_history();
        app.reload_holiday_summary();
        app
    }

    /// Pasang kontrol tray yang dibuat `main` (di test dibiarkan
    /// nonaktif — close window lalu membuka dialog keluar lama).
    pub fn set_tray(&mut self, tray: Arc<crate::tray::TrayControl>) {
        self.tray = tray;
    }

    /// Sembunyikan window ke tray: proses GUI anak ditutup
    /// (`Close` → proses anak keluar, window lenyap bersih dari
    /// kompositor di Wayland maupun X11), proses induk tetap
    /// berjalan di tray. `Visible(false)`/`Minimized` tidak
    /// dipakai: di Wayland winit menjadikannya no-op dan
    /// unminimize dari klien dilarang. Ukuran window disimpan
    /// dulu; tab & profil terpilih ditulis ke file pemulihan
    /// untuk dibuka lagi dari tray.
    fn hide_to_tray(&mut self, ctx: &egui::Context) {
        self.persist_window_size(ctx);
        let restore = crate::tray::GuiRestoreData {
            tab_index: Tab::ALL.iter().position(|t| *t == self.tab).unwrap_or(0),
            selected_profile: self.selected_profile,
        };
        crate::tray::write_restore_file(
            &crate::tray::restore_path(&self.state.paths.config_file()),
            &restore,
        );
        self.penutupan_diproses = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        self.window_hidden = true;
    }

    /// Ingat pilihan perilaku tutup (atau kembalikan ke "tanya" bila
    /// centang belum dicentang) lalu simpan config — satu jalur untuk
    /// popup close, Pengaturan, dan tray sync.
    fn set_perilaku_tutup(&mut self, nilai: &str) {
        let v = self
            .state
            .config
            .update(|c| c.perilaku_tutup = nilai.to_string());
        self.perilaku_tutup_draft = perilaku_index(&v.perilaku_tutup);
    }

    /// Keluar aplikasi sungguhan: tandai terkonfirmasi (induk ikut
    /// berhenti lewat kode 3) lalu tutup proses GUI anak.
    fn keluar_aplikasi(&mut self, ctx: &egui::Context) {
        self.quit_confirmed = true;
        self.penutupan_diproses = true;
        self.tray.mark_quit_confirmed();
        self.quit_confirm_open = false;
        self.close_prompt_open = false;
        self.persist_window_size(ctx);
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// Setelah dialog dibatalkan, abaikan tepat satu event close
    /// lama pada frame berikutnya. Penanda dikonsumsi saat event
    /// itu benar-benar muncul, sehingga klik X baru sesudahnya
    /// tetap berfungsi normal.
    fn tandai_abaikan_close_lama(&mut self) {
        self.abaikan_close_lama = true;
    }

    /// True sekali bila event close ini adalah sisa event lama
    /// setelah dialog dibatalkan.
    fn close_lama_hendak_diabaikan(&mut self) -> bool {
        let abaikan = self.abaikan_close_lama;
        self.abaikan_close_lama = false;
        abaikan
    }

    /// Terapkan pilihan dari dialog close: ingat pilihan bila
    /// centang aktif, lalu sembunyikan / batal / keluar.
    fn terapkan_aksi_close(&mut self, ctx: &egui::Context, aksi: CloseAction) {
        let ingat = self.close_remember;
        match aksi {
            CloseAction::Tray => {
                if ingat {
                    self.set_perilaku_tutup("tray");
                }
                self.close_prompt_open = false;
                if self.tray.is_available() {
                    self.hide_to_tray(ctx);
                } else {
                    // Tanpa tray tidak ada tempat sembunyi — dialog
                    // konfirmasi keluar terpisah yang dipakai.
                    self.quit_confirm_open = true;
                }
            }
            CloseAction::Keluar => {
                if ingat {
                    self.set_perilaku_tutup("keluar");
                }
                self.keluar_aplikasi(ctx);
            }
            CloseAction::Batal => {
                self.close_prompt_open = false;
                self.close_remember = false;
                self.tandai_abaikan_close_lama();
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
        }
    }

    /// Tampilkan kembali window dari tray (menu/klik ikon tray).
    /// GUI yang sedang jalan berarti window-nya ada; cukup fokuskan
    /// (Visible(true) membantu sesi X11).
    fn show_from_tray(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        self.penutupan_diproses = false;
        self.window_hidden = false;
    }

    /// Pulihkan tab & profil terpilih setelah GUI dibuka lagi dari
    /// tray (`main` meneruskan data dari penutupan sebelumnya).
    pub fn apply_restore(&mut self, restore: &crate::tray::GuiRestoreData) {
        if let Some(tab) = Tab::ALL.get(restore.tab_index) {
            self.tab = *tab;
        }
        if let Some(pid) = restore.selected_profile {
            if self.profiles.iter().any(|p| p.id == pid) {
                self.selected_profile = Some(pid);
                self.reload_schedules();
            }
        }
    }

    /// Poll flag dari thread tray: tampil/sembunyi/nyala-matikan
    /// sistem/keluar, segarkan label menu tray bila status
    /// scheduler berubah (termasuk dari web), dan notifikasi bel.
    fn poll_tray(&mut self, ctx: &egui::Context) {
        if self.tray.take_sync() {
            // Perubahan config dari proses induk (toggle tray/web)
            // sudah tertulis di file config — muat ulang agar
            // label status GUI ikut berubah.
            self.state.config.reload_from_disk();
            // Perilaku tutup bisa diubah dari web dashboard (proses
            // induk): ikuti tanpa membuka Pengaturan.
            let cfg = self.state.config();
            let idx = perilaku_index(&cfg.perilaku_tutup);
            if idx != self.perilaku_tutup_draft {
                self.perilaku_tutup_draft = idx;
            }
        }
        if self.tray.take_toggle_system() {
            let v = !self.state.config().scheduler_running;
            self.state.config.update(|c| c.scheduler_running = v);
            self.say(
                if v {
                    "Sistem bel dimulai — bel akan berbunyi sesuai jadwal."
                } else {
                    "Sistem bel diberhentikan — bel tidak akan berbunyi."
                },
                false,
            );
        }
        if self.tray.take_show() {
            self.show_from_tray(ctx);
        }
        if self.tray.take_hide() {
            self.hide_to_tray(ctx);
        }
        if self.tray.take_quit() {
            // Seperti Quit v1: dialog konfirmasi tetap dipakai,
            // window dimunculkan dulu agar dialognya terlihat.
            self.show_from_tray(ctx);
            self.quit_confirm_open = true;
        }
        let running = self.state.config().scheduler_running;
        if self.tray_last_running != Some(running) {
            self.tray_last_running = Some(running);
            self.tray.refresh_menu();
        }
        if self.tray.is_available() && self.tray.notify_enabled() {
            self.poll_bell_notification();
        }
        self.refresh_external_changes();
    }

    /// Perubahan dari web dashboard (proses induk) tidak menaikkan
    /// revisi internal proses GUI anak, jadi deteksi lewat sidik
    /// jari isi DB: profil berubah → muat ulang profil (+ jadwal
    /// bila profil terpilih hilang); jadwal berubah → muat ulang
    /// jadwal profil yang sedang ditampilkan.
    fn refresh_external_changes(&mut self) {
        if let Ok(list) = self.state.db.list_profiles() {
            let fp = fingerprint_profiles(&list);
            if self.profiles_fp.as_deref() != Some(&fp) {
                self.profiles_fp = Some(fp);
                self.profiles = list;
                if !self
                    .profiles
                    .iter()
                    .any(|p| Some(p.id) == self.selected_profile)
                {
                    self.selected_profile = self
                        .profiles
                        .iter()
                        .find(|p| p.is_active)
                        .map(|p| p.id)
                        .or_else(|| self.profiles.first().map(|p| p.id));
                    self.reload_schedules();
                }
            }
        }
        if let Some(pid) = self.selected_profile {
            if let Ok(list) = self.state.db.list_schedules(pid) {
                let fp = fingerprint_schedules(&list);
                if self.schedules_fp.as_deref() != Some(&fp) {
                    self.schedules_fp = Some(fp);
                    self.schedules = list;
                    if !self
                        .schedules
                        .iter()
                        .any(|s| Some(s.id) == self.selected_schedule_id)
                    {
                        self.selected_schedule_id = self.schedules.first().map(|s| s.id);
                    }
                }
            }
        }
    }

    /// Notifikasi tray untuk bel terjadwal terbaru (`SUCCESS` saja —
    /// bel manual/failed tidak dinotifikasi, seperti pesan tray v1
    /// yang hanya untuk bel jadwal yang berbunyi). Baseline ada di
    /// `TrayControl` agar tetap jalan saat GUI tertutup di tray
    /// (main loop yang mempoll sebagai gantinya).
    fn poll_bell_notification(&mut self) {
        let latest = match self.state.db.list_history(1) {
            Ok(mut rows) => rows.pop(),
            Err(_) => return,
        };
        let Some(entry) = latest else {
            return;
        };
        if self.tray.note_bell(entry.id, entry.status == "SUCCESS") {
            crate::tray::notify_bell(entry.schedule_name.as_deref().unwrap_or("Bel"));
        }
    }

    /// Simpan ukuran window terakhir (piksel logis OS, sebelum zoom
    /// `ui_scale`) ke config user (hanya bila berubah).
    fn persist_window_size(&mut self, ctx: &egui::Context) {
        let Some(size) = ctx.input(|i| {
            i.viewport()
                .inner_rect
                .map(|r| r.size())
                .or_else(|| Some(i.screen_rect().size()))
        }) else {
            return;
        };
        let zoom = ctx.zoom_factor().max(0.1);
        let logical = size * zoom;
        if logical.x < 300.0 || logical.y < 200.0 {
            return;
        }
        // Ukuran hasil clamp startup (monitor kecil) tidak menimpa
        // ukuran pilihan user di config.
        if let Some(clamped) = self.startup_clamped_size {
            if (logical.x - clamped.x).abs() <= 2.0 && (logical.y - clamped.y).abs() <= 2.0 {
                return;
            }
        }
        let cfg = self.state.config();
        if (logical.x - cfg.window_width).abs() <= 2.0
            && (logical.y - cfg.window_height).abs() <= 2.0
        {
            return;
        }
        self.state.config.update(|c| {
            c.window_width = logical.x;
            c.window_height = logical.y;
        });
        self.last_window_save = Some(std::time::Instant::now());
    }

    /// Batasi ukuran awal jendela ke ukuran monitor (margin lebar 16,
    /// tinggi 56 untuk bilah judul/dekorasi) agar aplikasi muat dibuka
    /// di monitor kecil 800x600: ukuran dari config terakhir (atau
    /// bawaan 800x600) yang melebihi monitor dikecilkan sekali di
    /// awal. Hasilnya tidak disimpan balik (lihat guard di
    /// `persist_window_size`).
    fn clamp_startup_size(&mut self, ctx: &egui::Context) {
        if self.startup_size_checked {
            return;
        }
        let Some(monitor) = ctx.input(|i| i.viewport().monitor_size) else {
            return;
        };
        self.startup_size_checked = true;
        let zoom = ctx.zoom_factor().max(0.1);
        let monitor_logical = monitor * zoom;
        let cfg = self.state.config();
        let desired = if cfg.window_width >= 300.0 && cfg.window_height >= 200.0 {
            egui::vec2(cfg.window_width, cfg.window_height)
        } else {
            egui::vec2(800.0, 600.0)
        };
        let clamped = egui::vec2(
            desired.x.min((monitor_logical.x - 16.0).max(300.0)),
            desired.y.min((monitor_logical.y - 56.0).max(200.0)),
        );
        if (clamped.x - desired.x).abs() > 1.0 || (clamped.y - desired.y).abs() > 1.0 {
            self.startup_clamped_size = Some(clamped);
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(clamped / zoom));
            tracing::info!(
                "ukuran awal jendela dibatasi ke monitor: {desired:?} -> {clamped:?} (monitor {monitor_logical:?})"
            );
        }
    }

    fn say(&mut self, msg: impl Into<String>, is_error: bool) {
        let secs = if is_error { 6 } else { 4 };
        self.notice = Some((msg.into(), is_error));
        self.notice_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(secs));
    }

    fn reload_profiles(&mut self) {
        match self.state.db.list_profiles() {
            Ok(list) => {
                self.profiles_fp = Some(fingerprint_profiles(&list));
                self.profiles = list;
            }
            Err(e) => self.say(format!("Gagal membaca profil: {e:#}"), true),
        }
    }

    fn reload_schedules(&mut self) {
        let Some(pid) = self.selected_profile else {
            self.schedules.clear();
            self.schedules_fp = Some(String::new());
            self.selected_schedule_id = None;
            return;
        };
        match self.state.db.list_schedules(pid) {
            Ok(list) => {
                self.schedules_fp = Some(fingerprint_schedules(&list));
                self.schedules = list;
                // Baris pertama otomatis terpilih agar tombol toolbar
                // (Edit/Hapus/Tes) langsung aktif dan tidak tampak disabled.
                if !self
                    .schedules
                    .iter()
                    .any(|s| Some(s.id) == self.selected_schedule_id)
                {
                    self.selected_schedule_id = self.schedules.first().map(|s| s.id);
                }
            }
            Err(e) => self.say(format!("Gagal membaca jadwal: {e:#}"), true),
        }
    }

    fn reload_history(&mut self) {
        match self.state.db.list_history(100) {
            Ok(list) => self.history = list,
            Err(e) => self.say(format!("Gagal membaca riwayat: {e:#}"), true),
        }
    }

    fn active_profile(&self) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.is_active)
    }

    fn save_volume(&mut self) {
        let v = self.volume_draft.clamp(0, 100) as u8;
        self.volume_draft = v as i32;
        self.volume_text = v.to_string();
        self.state.config.update(|c| c.volume = v);
        self.state.audio.set_volume(v);
    }

    /// Inti syarat aplikasi: toggle di Pengaturan langsung menulis/menghapus
    /// `~/.config/autostart/school-bell.desktop` dan menyimpan config.
    fn apply_autostart(&mut self, enabled: bool) {
        self.state.config.update(|c| c.autostart = enabled);
        let exec = std::env::current_exe().unwrap_or_else(|_| "school-bell".into());
        let icon = self.state.paths.find_icon();
        match crate::autostart::sync_from_config(enabled, &exec, icon.as_deref()) {
            Ok(file) => {
                if enabled {
                    self.say(
                        format!("Autostart AKTIF — aplikasi akan jalan otomatis setelah login. File: {}", file.display()),
                        false,
                    );
                } else {
                    self.say("Autostart NONAKTIF — aplikasi tidak lagi jalan otomatis saat PC dinyalakan.", false);
                }
            }
            Err(e) => self.say(format!("Gagal mengubah autostart: {e:#}"), true),
        }
    }

    fn now_in_config_tz(&self) -> chrono::DateTime<chrono_tz::Tz> {
        Local::now().with_timezone(&self.state.config().tz_or_utc())
    }

    /// Bel berikutnya untuk tampilan; bila scheduler berhenti (state
    /// kosong) hitung dari DB agar tetap bisa dibaca guru. Tanggal
    /// libur ikut dihitung agar tidak menampilkan bel yang tidak
    /// akan berbunyi.
    fn next_bell_display(
        &self,
        now: &chrono::DateTime<chrono_tz::Tz>,
    ) -> Option<crate::scheduler::NextBell> {
        self.state.next_bell().or_else(|| {
            let active = self.state.db.active_profile().ok().flatten()?;
            let schedules = self.state.db.list_schedules(active.id).ok()?;
            let holidays = crate::scheduler::holiday_dates(&self.state.db, now.date_naive(), 7);
            crate::scheduler::next_bell_after(&schedules, *now, &holidays)
        })
    }

    /// Muat ringkasan data libur untuk label Pengaturan.
    fn reload_holiday_summary(&mut self) {
        self.holiday_summary = match self.state.db.holiday_summary() {
            Ok(Some((n, from, until))) => {
                format!("{n} tanggal libur tersinkron ({from} s.d. {until})")
            }
            Ok(None) => "Belum ada data libur — tempel alamat kalender .ics lalu Sinkron.".into(),
            Err(e) => format!("Gagal membaca data libur: {e:#}"),
        };
    }

    /// Terima hasil unduh kalender libur dari thread sinkron tanpa
    /// memblokir frame GUI (channel + `try_recv` tiap frame).
    fn poll_holiday_sync(&mut self) {
        use std::sync::mpsc::TryRecvError;
        let Some(rx) = self.holiday_sync_rx.take() else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(rows)) => match self.state.db.replace_source_holidays("ics", &rows) {
                Ok(n) => {
                    self.holiday_clear_armed = false;
                    self.reload_holiday_summary();
                    self.say(format!("Sinkron libur selesai: {n} tanggal."), false);
                }
                Err(e) => self.say(format!("Gagal menyimpan data libur: {e:#}"), true),
            },
            Ok(Err(e)) => self.say(format!("Sinkron libur gagal: {e}"), true),
            Err(TryRecvError::Empty) => self.holiday_sync_rx = Some(rx),
            Err(TryRecvError::Disconnected) => {
                self.say("Sinkron libur berhenti tanpa hasil.", true);
            }
        }
    }

    /// Mulai pengecekan rilis terbaru di thread latar. GUI tidak
    /// pernah menunggu jaringan pada thread render.
    fn mulai_cek_update(&mut self) {
        if self.update_sedang_cek || self.update_rx.is_some() {
            return;
        }
        self.update_sedang_cek = true;
        self.update_cek_pernah = true;
        self.update_pesan = "Memeriksa rilis terbaru…".into();
        let (tx, rx) = std::sync::mpsc::channel();
        self.update_rx = Some(rx);
        std::thread::spawn(move || {
            let mapped = crate::update::fetch_latest()
                .map(UpdateEvent::Dicek)
                .map_err(|e| e.to_string());
            let _ = tx.send(mapped);
        });
    }

    /// Terima hasil thread Pembaruan tanpa memblokir frame GUI.
    fn poll_update(&mut self) {
        use std::sync::mpsc::TryRecvError;
        let Some(rx) = self.update_rx.take() else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(UpdateEvent::Dicek(rilis))) => {
                let terbaru = rilis.version.clone();
                let jalan = env!("CARGO_PKG_VERSION");
                self.update_sedang_cek = false;
                if crate::update::versi_lebih_baru(&terbaru, jalan) {
                    self.update_pesan = format!("Versi v{terbaru} tersedia.");
                } else {
                    self.update_pesan = format!("Sudah versi terbaru (v{jalan}).");
                }
                self.update_rilis = Some(rilis);
            }
            Ok(Ok(UpdateEvent::Dipasang(hasil))) => {
                self.update_sedang_pasang = false;
                match hasil {
                    crate::update::HasilPasang::TerpasangPortable { jalur } => {
                        self.update_pesan = format!(
                            "Pembaruan terunduh di {} — tutup lalu buka lagi aplikasi untuk memakai versi baru.",
                            jalur.display()
                        );
                        self.say(
                            "Pembaruan selesai diunduh. Mulai ulang aplikasi untuk memakainya.",
                            false,
                        );
                    }
                    crate::update::HasilPasang::PerluPerintahManual {
                        perintah,
                        jalur_unduhan,
                    } => {
                        self.update_pesan =
                            format!("Terunduh: {}. {perintah}", jalur_unduhan.display());
                        self.say("Paket pembaruan terunduh. Jalankan perintah pasang yang tampil di kartu Pembaruan, lalu mulai ulang aplikasi.", false);
                    }
                }
            }
            Ok(Err(e)) => {
                self.update_sedang_cek = false;
                self.update_sedang_pasang = false;
                self.update_pesan = format!("Tidak dapat memeriksa pembaruan: {e}");
                self.say(
                    "Pemeriksaan pembaruan gagal. Periksa sambungan internet lalu coba lagi.",
                    true,
                );
            }
            Err(TryRecvError::Empty) => self.update_rx = Some(rx),
            Err(TryRecvError::Disconnected) => {
                self.update_sedang_cek = false;
                self.update_sedang_pasang = false;
                self.update_pesan = "Pemeriksaan pembaruan berhenti tanpa hasil.".into();
            }
        }
    }

    /// Unduh dan proses artefak terpilih pada thread latar. GUI tetap
    /// responsif dan tidak membuka window baru.
    fn mulai_pasang_update(&mut self) {
        if self.update_sedang_pasang || self.update_sedang_cek {
            return;
        }
        let Some(rilis) = self.update_rilis.clone() else {
            self.mulai_cek_update();
            return;
        };
        let exe =
            std::env::current_exe().unwrap_or_else(|_| std::path::PathBuf::from("school-bell"));
        let format = crate::update::format_instalasi(&exe);
        let Some(aset) = crate::update::pilih_aset(&rilis, format).cloned() else {
            self.update_pesan = format!(
                "Rilis v{} belum menyediakan paket {format} yang cocok.",
                rilis.version
            );
            return;
        };
        self.update_sedang_pasang = true;
        self.update_pesan = format!("Mengunduh {}…", aset.name);
        let (tx, rx) = std::sync::mpsc::channel();
        self.update_rx = Some(rx);
        std::thread::spawn(move || {
            let mapped = crate::update::unduh_dan_pasang_portable(&rilis, &aset, format)
                .map(UpdateEvent::Dipasang)
                .map_err(|e| e.to_string());
            let _ = tx.send(mapped);
        });
    }

    /// Form kota bebas: jadwalkan pencarian Nominatim setelah pengguna
    /// berhenti mengetik (debounce ±0,9 dtk + jeda ≥1 dtk sejak
    /// permintaan terakhir, sesuai kebijakan Nominatim), lalu terima
    /// hasilnya lewat `try_recv` tanpa memblokir frame GUI. Dipanggil
    /// tiap frame selama tab Pengaturan terbuka.
    fn kota_poll(&mut self) {
        use std::sync::mpsc::TryRecvError;
        use std::time::{Duration, Instant};

        // Ketikan baru → saran lama jadi basi: buang, lalu jadwalkan
        // pencarian baru bila teksnya sudah cukup panjang.
        if self.kota.draft != self.kota.seen {
            self.kota.seen = self.kota.draft.clone();
            self.kota.hasil.clear();
            self.kota.error = None;
            self.kota.due = if self.kota.draft.trim().chars().count() >= 3 {
                Some(Instant::now() + Duration::from_millis(900))
            } else {
                None
            };
        }

        // Tunggu jadwal debounce **dan** jeda sejak permintaan
        // terakhir; hanya satu pencarian yang jalan pada satu waktu.
        if let Some(due) = self.kota.due {
            let jeda_ok = self
                .kota
                .last_at
                .map(|t| t.elapsed() >= Duration::from_secs(1))
                .unwrap_or(true);
            if Instant::now() >= due && jeda_ok && self.kota.rx.is_none() {
                self.kota.due = None;
                self.kota.last_at = Some(Instant::now());
                let q = self.kota.draft.trim().to_string();
                let (tx, rx) = std::sync::mpsc::channel();
                self.kota.rx = Some(rx);
                std::thread::spawn(move || {
                    let hasil = crate::adzan::search_city(&q);
                    let _ = tx.send((q, hasil));
                });
            }
        }

        if let Some(rx) = self.kota.rx.take() {
            match rx.try_recv() {
                Ok((q, hasil)) => {
                    // Hasil untuk teks yang sudah diganti → abaikan.
                    if q == self.kota.draft.trim() {
                        match hasil {
                            Ok(list) => self.kota.hasil = list,
                            Err(e) => self.kota.error = Some(e),
                        }
                    }
                }
                Err(TryRecvError::Empty) => self.kota.rx = Some(rx),
                Err(TryRecvError::Disconnected) => {}
            }
        }
    }

    /// Simpan kota pilihan: nama pendek untuk API Aladhan
    /// (`adzan_city`) + alamat lengkap untuk tampilan
    /// (`adzan_city_label`), lalu reset form isian agar tidak ada
    /// saran basi.
    fn terapkan_kota(&mut self, kota: String, label: String) {
        self.state.config.update(|c| {
            c.adzan_city = kota;
            c.adzan_city_label = label;
        });
        let kota = self.state.config().adzan_city;
        self.kota = KotaForm::baru(&kota);
    }

    fn volume_slider(&mut self, ui: &mut egui::Ui) {
        let p = self.palette;
        ui.horizontal(|ui| {
            let (icon_rect, _) =
                ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover());
            draw_speaker_icon(ui.painter(), icon_rect.center(), p.accent);
            ui.add_space(2.0);
            variant_label(ui, "Volume", &p);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(egui::RichText::new("%").color(p.on_variant));
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.volume_text)
                        .hint_text("80")
                        .desired_width(44.0)
                        .font(egui::FontId::new(14.0, egui::FontFamily::Proportional))
                        .text_color(p.on_surface),
                );
                if resp.lost_focus() {
                    match self.volume_text.trim().parse::<i32>() {
                        Ok(v) => {
                            self.volume_draft = v.clamp(0, 100);
                            self.save_volume();
                        }
                        Err(_) => {
                            self.volume_text = self.volume_draft.to_string();
                        }
                    }
                }
            });
        });
        // Slider diberi lebar eksplisit selebar kartu (bukan sisa ruang
        // baris) agar relnya selalu terlihat penuh, bukan hanya handle.
        let w = ui.available_width().max(120.0);
        let mut slider_resp: Option<egui::Response> = None;
        ui.allocate_ui_with_layout(
            egui::vec2(w, 30.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                let old_width = ui.spacing().slider_width;
                ui.style_mut().spacing.slider_width = w;
                let resp = add_slider(ui, |ui| {
                    ui.add(egui::Slider::new(&mut self.volume_draft, 0..=100).show_value(false))
                });
                ui.style_mut().spacing.slider_width = old_width;
                if resp.changed() {
                    self.save_volume();
                }
                slider_resp = Some(resp);
            },
        );
        // Gulir mouse / tombol panah saat kursor di atas slider mengubah
        // volume secara pelan: delta wheel (termasuk ekor inersia egui)
        // dikumpulkan di akumulator, 60 poin ≈ 1 step, maksimal 5 step
        // per frame — tidak loncat jauh. Delta scroll dikonsumsi agar
        // halaman tidak ikut bergulir. Panah: 1 step per tekan.
        if let Some(resp) = slider_resp {
            if resp.hovered() {
                let (wheel, up, down) = ui.input(|i| {
                    (
                        i.smooth_scroll_delta.y + i.raw_scroll_delta.y,
                        i.num_presses(egui::Key::ArrowUp),
                        i.num_presses(egui::Key::ArrowDown),
                    )
                });
                let mut delta: i32 = up as i32 - down as i32;
                if wheel.abs() > 0.01 {
                    self.volume_wheel_acc += wheel;
                    let steps = (self.volume_wheel_acc / 60.0).trunc();
                    if steps != 0.0 {
                        delta += steps.clamp(-5.0, 5.0) as i32;
                        self.volume_wheel_acc -= steps * 60.0;
                    }
                    ui.ctx().input_mut(|i| {
                        i.smooth_scroll_delta = egui::Vec2::ZERO;
                        i.raw_scroll_delta = egui::Vec2::ZERO;
                    });
                }
                delta = delta.clamp(-5, 5);
                if delta != 0 {
                    self.volume_draft = (self.volume_draft + delta).clamp(0, 100);
                    self.save_volume();
                }
                resp.on_hover_text(
                    "Gulir mouse (pelan, maks. 5 step) atau tombol panah untuk mengubah volume",
                );
            } else {
                self.volume_wheel_acc = 0.0;
            }
        }
    }

    /// Ekspor riwayat yang sedang tampil ke CSV di folder cadangan data.
    fn export_history_csv(&mut self) {
        fn esc(s: &str) -> String {
            if s.contains([',', '"', '\n']) {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s.to_string()
            }
        }
        let mut out = String::from("tanggal,jam,bel,pemicu,status,error\n");
        let tz = tz_config(&self.state);
        for h in &self.history {
            if self.history_failed_only && h.status != "FAILED" {
                continue;
            }
            let (tgl, jam) = tanggal_jam_id(&h.rang_at, tz);
            let pemicu = if h.status.starts_with("MANUAL") {
                "Manual"
            } else {
                "Otomatis"
            };
            let status = match h.status.as_str() {
                "SUCCESS" => "Berbunyi".to_string(),
                "FAILED" => "Gagal".to_string(),
                other => other.to_string(),
            };
            out.push_str(&format!(
                "{},{},{},{},{},{}\n",
                esc(&tgl),
                esc(&jam),
                esc(h.schedule_name.as_deref().unwrap_or("")),
                pemicu,
                esc(&status),
                esc(h.error_message.as_deref().unwrap_or("")),
            ));
        }
        let dir = self.state.paths.backup_dir();
        if let Err(e) = std::fs::create_dir_all(&dir) {
            self.say(format!("Gagal membuat folder ekspor: {e}"), true);
            return;
        }
        let path = dir.join(format!(
            "riwayat-{}.csv",
            Local::now().format("%Y%m%d-%H%M%S")
        ));
        match std::fs::write(&path, out) {
            Ok(()) => self.say(format!("Riwayat diekspor: {}", path.display()), false),
            Err(e) => self.say(format!("Gagal mengekspor CSV: {e}"), true),
        }
    }
}

impl eframe::App for SchoolBellApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.render(ctx);
    }
}

impl SchoolBellApp {
    fn render(&mut self, ctx: &egui::Context) {
        let p = self.palette;
        // Hasil sinkron kalender libur (thread unduh) — cek tiap frame.
        self.poll_holiday_sync();
        self.poll_update();
        // Scheduler mengubah baris jadwal (jam adzan harian) → muat ulang
        // tabel agar jam terbaru terlihat tanpa pindah tab.
        let rev = self
            .state
            .schedules_rev
            .load(std::sync::atomic::Ordering::SeqCst);
        if rev != self.sched_rev_seen {
            self.sched_rev_seen = rev;
            self.reload_schedules();
        }
        // Pintasan: Esc hentikan bunyi; Ctrl+S hanya berarti di
        // window form (simpan jam). Di luar form jadwal sudah
        // tersimpan otomatis saat diubah — Tambah/Ubah/Hapus dan
        // centang Aktif langsung menulis ke database.
        let (esc, ctrl_s) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Escape),
                i.modifiers.ctrl && i.key_pressed(egui::Key::S),
            )
        });
        if esc {
            if self.calendar_for.is_some() {
                self.calendar_for = None;
            } else if self.tab == Tab::Jadwal && self.show_add_form {
                self.clear_add_form();
                self.show_add_form = false;
            } else {
                self.state.audio.stop();
            }
        }
        if ctrl_s {
            match self.tab {
                Tab::Jadwal => {
                    if self.show_add_form {
                        self.save_form_window();
                    } else {
                        self.say("Jadwal sudah tersimpan otomatis.", false);
                    }
                }
                Tab::Pengaturan => {
                    // Semua pengaturan halaman ini tersimpan otomatis
                    // saat diubah — tidak ada tombol simpan yang perlu
                    // dipanggil dari pintasan.
                    self.say("Pengaturan sudah tersimpan otomatis.", false);
                }
                _ => {}
            }
        }
        self.poll_tray(ctx);
        // Hook uji screenshot (hanya bila env diset): perlakukan
        // frame ini seperti tombol X ditekan. Tidak aktif di build
        // normal karena env-nya tidak pernah diset di sana.
        let uji_close = std::env::var_os("SCHOOL_BELL_TEST_CLOSE").is_some()
            && !self.close_prompt_open
            && !self.quit_confirm_open
            && !self.quit_confirmed;
        // Tombol tutup window: bila tray tersedia, sembunyikan ke
        // tray seperti closeEvent v1 — aplikasi tetap jalan dan bel
        // tetap berbunyi; keluar hanya lewat menu tray (atau tidak
        // bisa keluar sama sekali bila tray mati di tengah jalan,
        // karena itu fallback-nya dialog keluar lama).
        let close_dari_winit = ctx.input(|i| i.viewport().close_requested());
        let close_baru = close_dari_winit && !self.close_masih_aktif;
        self.close_masih_aktif = close_dari_winit;
        let abaikan_close = close_dari_winit
            && (self.penutupan_diproses || !close_baru || self.close_lama_hendak_diabaikan());
        if abaikan_close && !self.penutupan_diproses {
            // Event lama yang tertinggal setelah dialog dibatalkan:
            // batalkan penutupan root dan jangan buka dialog lagi.
            // Bila penutupan memang sedang diproses, event Close dari
            // perintah kita sendiri justru harus dibiarkan berjalan
            // sampai eframe menutup loop GUI anak.
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if ((close_dari_winit && !abaikan_close) || uji_close)
            && !self.quit_confirmed
            && !self.penutupan_diproses
        {
            match perilaku_index(&self.state.config().perilaku_tutup) {
                // Selalu tanya (bawaan): tahan penutupan lalu popup.
                0 => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                    self.close_prompt_open = true;
                }
                // Langsung sembunyi ke tray bila tray tersedia;
                // tanpa tray, tetap butuh konfirmasi keluar.
                1 if self.tray.is_available() => {
                    self.hide_to_tray(ctx);
                }
                _ => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                    self.quit_confirm_open = true;
                }
            }
        }
        self.clamp_startup_size(ctx);
        theme::paint_background(ctx, &p);
        // Shell v1: SuperBar atas selalu tampil; desktop lebar memakai
        // bilah samping profil, layar sempit memakai tab bar di konten.
        self.wide_layout = ctx.available_rect().width() >= 1000.0;
        self.super_bar(ctx, p);
        if self.wide_layout {
            self.sidebar(ctx, p);
        }
        self.status_bar(ctx, p);
        // Frame panel ditetapkan eksplisit: bawaan CentralPanel
        // menambah margin 8px sendiri, yang membuat kartu main
        // masuk 16px dari tepi jendela (tidak sejajar kartu
        // SuperBar 8px) dan 12px dari atas/bawah (tidak sejajar
        // kartu sidebar). Dengan margin 0 di sini, inset kartu
        // main sepenuhnya dari frame berikutnya (8/4).
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(p.bg))
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(p.bg)
                    .inner_margin(egui::Margin::symmetric(8.0, 4.0))
                    .show(ui, |ui| {
                        egui::Frame::none()
                            .fill(p.surface)
                            .rounding(egui::Rounding::same(16.0))
                            .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    for tab in Tab::ALL {
                                        let active = self.tab == tab;
                                        let (fill, fg) = if active {
                                            (p.primary, p.on_primary)
                                        } else {
                                            (p.surface, p.on_variant)
                                        };
                                        let resp = ui.add(
                                            egui::Button::new(
                                                egui::RichText::new(tab.label()).strong().color(fg),
                                            )
                                            .fill(fill)
                                            .rounding(egui::Rounding::same(20.0))
                                            .min_size(egui::vec2(0.0, 40.0)),
                                        );
                                        if resp.clicked() {
                                            self.tab = tab;
                                            if tab == Tab::Riwayat {
                                                self.reload_history();
                                            }
                                        }
                                    }
                                });
                                ui.add_space(10.0);
                                // Jadwal tidak dibungkus ScrollArea luar:
                                // area baris tabelnya sendiri yang digulir
                                // dan harus memenuhi sisa tinggi panel utama.
                                match self.tab {
                                    Tab::Jadwal => self.ui_jadwal(ui),
                                    Tab::Riwayat => {
                                        egui::ScrollArea::vertical()
                                            .auto_shrink([false, false])
                                            .show(ui, |ui| self.ui_riwayat(ui));
                                    }
                                    Tab::Log => {
                                        egui::ScrollArea::vertical()
                                            .auto_shrink([false, false])
                                            .show(ui, |ui| self.ui_log(ui));
                                    }
                                    Tab::Pengaturan => {
                                        egui::ScrollArea::vertical()
                                            .auto_shrink([false, false])
                                            .show(ui, |ui| self.ui_pengaturan(ui));
                                    }
                                    Tab::Bantuan => {
                                        // QRIS di kolom kanan sengaja tidak
                                        // dibungkus scroll luar: ia menjadi
                                        // panel sticky, sedangkan hanya
                                        // kolom kiri yang menggulir.
                                        self.ui_bantuan(ui);
                                    }
                                };
                            });
                    });
            });
        // Dialog pemilih close di dalam window utama. Sengaja bukan
        // window OS terpisah: di Wayland window baru bisa lahir di
        // belakang window utama dan tidak terlihat oleh guru.
        // Tiga kolom Sembunyikan ke Tray | Batal | Keluar, centang
        // Ingat di atas tombolnya.
        if self.close_prompt_open && !self.quit_confirmed {
            let mut ingat = self.close_remember;
            let mut aksi: Option<CloseAction> = None;
            let mut keep_open = true;
            egui::Window::new("Tutup Ravaa Bell")
                .open(&mut keep_open)
                .collapsible(false)
                .resizable(false)
                .movable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .frame(
                    egui::Frame::window(&ctx.style())
                        .fill(p.surface)
                        .rounding(egui::Rounding::same(16.0))
                        .stroke(egui::Stroke::new(1.0_f32, p.outline))
                        .shadow(egui::Shadow::NONE)
                        .inner_margin(egui::Margin::same(20.0)),
                )
                .show(ctx, |ui| {
                    ui.set_width(640.0);
                    isi_dialog_close(ui, &p, &mut ingat, &mut aksi);
                });
            self.close_remember = ingat;
            if let Some(a) = aksi {
                self.pending_close_action = Some(a);
            }
            if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Escape))
                || ctx.input(|i| i.key_pressed(egui::Key::Escape))
            {
                self.pending_close_action = Some(CloseAction::Batal);
            }
            if !keep_open {
                self.pending_close_action = Some(CloseAction::Batal);
            }
            if let Some(a) = self.pending_close_action.take() {
                self.terapkan_aksi_close(ctx, a);
            }
        }
        // Dialog konfirmasi keluar di dalam window utama (dua kolom).
        if self.quit_confirm_open && !self.quit_confirmed {
            let mut aksi: Option<CloseAction> = None;
            let mut keep_open = true;
            egui::Window::new("Keluar dari Ravaa Bell")
                .open(&mut keep_open)
                .collapsible(false)
                .resizable(false)
                .movable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .frame(
                    egui::Frame::window(&ctx.style())
                        .fill(p.surface)
                        .rounding(egui::Rounding::same(16.0))
                        .stroke(egui::Stroke::new(1.0_f32, p.outline))
                        .shadow(egui::Shadow::NONE)
                        .inner_margin(egui::Margin::same(20.0)),
                )
                .show(ctx, |ui| {
                    ui.set_width(390.0);
                    isi_dialog_keluar(ui, &p, &mut aksi);
                });
            if let Some(a) = aksi {
                self.pending_close_action = Some(a);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) || !keep_open {
                self.pending_close_action = Some(CloseAction::Batal);
            }
            if let Some(a) = self.pending_close_action.take() {
                match a {
                    CloseAction::Keluar => self.keluar_aplikasi(ctx),
                    _ => {
                        self.quit_confirm_open = false;
                        self.tandai_abaikan_close_lama();
                        self.close_remember = false;
                        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                        ctx.request_repaint_after(std::time::Duration::from_millis(50));
                    }
                }
            }
        }
        if self
            .last_window_save
            .map(|t| t.elapsed() >= std::time::Duration::from_secs(2))
            .unwrap_or(true)
        {
            self.persist_window_size(ctx);
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
    }

    /// SuperBar atas ala v1, dibagi tiga bagian simetris: profil aktif
    /// dan status di kiri, jam digital besar dengan analog kecil tepat
    /// di tengah (satu-satunya tambahan dari v1), NEXT BELL dengan
    /// hitung mundur amber di kanan.
    fn super_bar(&mut self, ctx: &egui::Context, p: Palette) {
        let cfg = self.state.config();
        let now = self.now_in_config_tz();
        let next = self.next_bell_display(&now);
        let active_name = self
            .active_profile()
            .map(|pr| pr.name.clone())
            .unwrap_or_else(|| "—".to_string());
        egui::TopBottomPanel::top("ravaa-superbar")
            // Tanpa garis pemisah bawaan egui di tepi panel — kartu
            // melayang di atas latar sudah cukup memberi batas.
            .show_separator_line(false)
            .frame(
                egui::Frame::none()
                    .fill(p.bg)
                    .inner_margin(egui::Margin::symmetric(8.0, 8.0)),
            )
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(p.surface)
                    .rounding(egui::Rounding::same(16.0))
                    .inner_margin(egui::Margin::symmetric(16.0, 10.0))
                    .show(ui, |ui| {
                        let total = ui.available_width();
                        let gap_x = ui.spacing().item_spacing.x;
                        let digital_text = now.format("%H:%M:%S").to_string();
                        let date_text = format!(
                            "{}, {} {} {}",
                            crate::models::DAY_NAMES_LONG
                                [crate::scheduler::weekday_mon0(now.weekday()) as usize],
                            now.day(),
                            MONTHS_ID[(now.month() - 1) as usize],
                            now.year()
                        );
                        let digital_w = ui
                            .fonts(|f| {
                                f.layout_no_wrap(
                                    digital_text.clone(),
                                    egui::FontId::new(
                                        34.0,
                                        egui::FontFamily::Name("OpenSans-Bold".into()),
                                    ),
                                    p.on_surface,
                                )
                            })
                            .size()
                            .x;
                        let date_w = ui
                            .fonts(|f| {
                                f.layout_no_wrap(
                                    date_text.clone(),
                                    egui::FontId::new(14.0, egui::FontFamily::Proportional),
                                    p.on_variant,
                                )
                            })
                            .size()
                            .x;
                        let content_w = digital_w.max(date_w) + gap_x + 76.0;
                        // Kolom tengah cukup lebar untuk jam + bantalan simetris,
                        // sehingga kiri & kanan sama lebar dan jam tetap di tengah
                        // sementara nama profil inline muat di 800x600.
                        let avail = (total - 2.0 * gap_x).max(400.0);
                        let min_mid = (content_w + 12.0).max(250.0);
                        let mid_w = (avail * 0.32)
                            .max(min_mid)
                            .min((avail - 300.0).max(min_mid));
                        let side_w = ((avail - mid_w) * 0.5).max(150.0);
                        let right_w = (avail - mid_w - side_w).max(80.0);
                        ui.horizontal(|ui| {
                            // Baris dipaksa selebar frame agar kartu
                            // SuperBar selalu penuh sampai tepi kanan.
                            ui.set_min_width(total);
                            // Kiri: profil aktif inline dengan titik fill + status.
                            ui.allocate_ui_with_layout(
                                egui::vec2(side_w, 76.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.set_min_width(side_w);
                                    ui.set_max_width(side_w);
                                    ui.vertical(|ui| {
                                        ui.horizontal(|ui| {
                                            titik_status(ui, cfg.scheduler_running, &p);
                                            let prof_text =
                                                format!("Active Profile: {active_name}");
                                            ui.add(
                                                egui::Label::new(bold_text(
                                                    prof_text.clone(),
                                                    14.0,
                                                    p.on_surface,
                                                ))
                                                .selectable(false)
                                                .truncate(),
                                            )
                                            .on_hover_text(prof_text);
                                        });
                                        ui.add_space(4.0);
                                        ui.horizontal(|ui| {
                                            titik_status(ui, cfg.scheduler_running, &p);
                                            ui.label(
                                                egui::RichText::new(if cfg.scheduler_running {
                                                    "RUNNING"
                                                } else {
                                                    "STOPPED"
                                                })
                                                .strong()
                                                .color(p.on_surface),
                                            );
                                        });
                                    });
                                },
                            );
                            // Tengah: jam digital + analog + tanggal.
                            // Lebar teks diukur lalu diberi bantalan sama
                            // besar di kiri, agar blok jam tepat di tengah
                            // kolom tengah. `set_min_width` wajib agar kolom
                            // tengah tidak menyusut dan menarik NEXT BELL ke kiri.
                            let pad = ((mid_w - content_w) / 2.0).max(0.0);
                            ui.allocate_ui_with_layout(
                                egui::vec2(mid_w, 76.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.set_min_width(mid_w);
                                    ui.set_max_width(mid_w);
                                    ui.add_space(pad);
                                    ui.horizontal_centered(|ui| {
                                        ui.vertical(|ui| {
                                            ui.add_space(6.0);
                                            ui.label(bold_text(
                                                digital_text.clone(),
                                                34.0,
                                                p.on_surface,
                                            ));
                                            variant_label(ui, date_text.clone(), &p);
                                        });
                                        draw_analog_clock(ui, &p, &now, 76.0);
                                    });
                                },
                            );
                            // Kanan (1): bel berikutnya. `allocate_exact_size`
                            // memesan lebar penuh `right_w` sampai tepi kanan
                            // SuperBar, lalu teks digambar rata kanan
                            // (`Align2::RIGHT_*`) tepat di `rect.right()`.
                            let (countdown_text, countdown_color, next_name) = match &next {
                                Some(n) => {
                                    let secs = (n.at - now).num_seconds().max(0);
                                    let countdown = if secs >= 3600 {
                                        format!("{}h {}m", secs / 3600, (secs % 3600) / 60)
                                    } else if secs >= 60 {
                                        format!("{}m {}s", secs / 60, secs % 60)
                                    } else {
                                        format!("{secs}s")
                                    };
                                    (countdown, p.amber, n.name.clone())
                                }
                                None => (
                                    "—".to_string(),
                                    p.on_variant,
                                    "Tidak ada jadwal".to_string(),
                                ),
                            };
                            let measure_next = |ui: &egui::Ui, text: &str, font: egui::FontId| {
                                ui.fonts(|f| f.layout_no_wrap(text.to_owned(), font, p.on_variant))
                                    .size()
                                    .x
                            };
                            let small_font =
                                egui::FontId::new(14.0, egui::FontFamily::Proportional);
                            let bold_font = egui::FontId::new(
                                24.0,
                                egui::FontFamily::Name("OpenSans-Bold".into()),
                            );
                            let mut next_name_fit = next_name.clone();
                            if measure_next(ui, &next_name_fit, small_font.clone()) > right_w {
                                let mut chars = next_name.chars().count();
                                while chars > 4 {
                                    chars -= 1;
                                    let cand = ellipsize(&next_name, chars);
                                    if measure_next(ui, &cand, small_font.clone()) <= right_w {
                                        next_name_fit = cand;
                                        break;
                                    }
                                }
                                if measure_next(ui, &next_name_fit, small_font.clone()) > right_w {
                                    next_name_fit = ellipsize(&next_name, 4);
                                }
                            }
                            let (rect, resp) = ui.allocate_exact_size(
                                egui::vec2(right_w, 76.0),
                                egui::Sense::hover(),
                            );
                            let painter = ui.painter();
                            let rx = rect.right();
                            painter.text(
                                egui::pos2(rx, rect.top() + 4.0),
                                egui::Align2::RIGHT_TOP,
                                "NEXT BELL",
                                small_font.clone(),
                                p.on_variant,
                            );
                            painter.text(
                                egui::pos2(rx, rect.center().y),
                                egui::Align2::RIGHT_CENTER,
                                &countdown_text,
                                bold_font,
                                countdown_color,
                            );
                            painter.text(
                                egui::pos2(rx, rect.bottom() - 4.0),
                                egui::Align2::RIGHT_BOTTOM,
                                &next_name_fit,
                                small_font,
                                p.on_variant,
                            );
                            if next_name_fit != next_name {
                                resp.on_hover_text(next_name);
                            }
                        });
                    });
            });
    }

    /// Bilah samping kiri ala v1: daftar profil yang digulir (klik =
    /// pilih profil yang diedit, klik-kanan = menu Aktifkan/Duplikat/
    /// Ubah Nama/Hapus), blok bawah sticky berisi tombol profil baru,
    /// Activate hijau, Delete merah, dan kotak Web Dashboard (URL dan
    /// QR). Lebar bisa digeser (resizable).
    fn sidebar(&mut self, ctx: &egui::Context, p: Palette) {
        let cfg = self.state.config();
        let mut select_id: Option<i64> = None;
        let mut add_confirm = false;
        let mut cancel_new = false;
        let mut activate_clicked = false;
        let mut delete_clicked = false;
        let mut system_toggle_clicked = false;
        let mut reload_clicked = false;
        let mut menu_activate_id: Option<i64> = None;
        let mut menu_duplicate_id: Option<i64> = None;
        let mut menu_rename_id: Option<i64> = None;
        let mut menu_arm_delete_id: Option<i64> = None;
        let mut menu_delete_id: Option<i64> = None;
        let mut rename_save_id: Option<i64> = None;
        let mut rename_cancel_clicked = false;
        egui::SidePanel::left("ravaa-sidebar")
            // Tanpa garis pemisah bawaan egui di tepi panel (hanya
            // muncul saat hover/resize sebagai umpan balik geser).
            .show_separator_line(false)
            .default_width(300.0)
            .width_range(180.0..=360.0)
            .resizable(true)
            .frame(egui::Frame::none().fill(p.bg).inner_margin(egui::Margin {
                left: 8.0,
                // Kanan 8px (bukan 4px): frame panel tengah yang
                // digambar sesudahnya menimpa ~4px tepi kanan kartu
                // sidebar, sehingga busur sudut kanan terpotong dan
                // tampak lebih kecil dari kiri (terukur dari
                // screenshot). Margin ekstra ini menjauhkan kartu
                // dari zona tertimpa itu; celah antar kartu kini
                // 16px (8 sidebar + 8 margin kiri kartu main).
                right: 8.0,
                // Atas/bawah 4px sama dengan margin kartu main
                // (`CentralPanel` symmetric(8, 4)) supaya tepi atas
                // & bawah kedua kartu sejajar persis.
                top: 4.0,
                bottom: 4.0,
            }))
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(p.surface)
                    // Keempat sudut membulat sama seperti kartu main
                    // (sebelumnya sudut kiri 0 sehingga tampak belum
                    // selesai di tepi kiri jendela).
                    .rounding(egui::Rounding::same(16.0))
                    .inner_margin(egui::Margin::same(14.0))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("PROFILES")
                                .size(13.0)
                                .strong()
                                .color(p.on_variant),
                        );
                        ui.add_space(8.0);
                        // Daftar profil digulir pada sisa ruang; blok
                        // bawah (tombol profil + Web Dashboard/QR)
                        // ditempel sticky di dasar sidebar.
                        let list_h = (ui.available_height() - self.sidebar_bottom_height).max(60.0);
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .max_height(list_h)
                            .id_salt("profil-sidebar")
                            .show(ui, |ui| {
                                for prof in self.profiles.clone() {
                                    let selected = self.selected_profile == Some(prof.id);
                                    let w = ui.available_width();
                                    let (rect, resp) = ui.allocate_exact_size(
                                        egui::vec2(w, 40.0),
                                        egui::Sense::click(),
                                    );
                                    let painter = ui.painter();
                                    if selected {
                                        painter.rect_filled(
                                            rect,
                                            egui::Rounding::same(10.0),
                                            p.primary,
                                        );
                                    } else if resp.hovered() {
                                        painter.rect_filled(
                                            rect,
                                            egui::Rounding::same(10.0),
                                            p.surface_high,
                                        );
                                    }
                                    let fg = if selected { p.on_primary } else { p.on_surface };
                                    let font = if selected {
                                        egui::FontId::new(
                                            15.0,
                                            egui::FontFamily::Name("OpenSans-Bold".into()),
                                        )
                                    } else {
                                        egui::FontId::new(15.0, egui::FontFamily::Proportional)
                                    };
                                    // Ruang teks nama: profil aktif
                                    // menyisakan ruang untuk label
                                    // "Aktif" di kanan; profil tidak
                                    // aktif hampir selebar baris, agar
                                    // nama panjang lebih banyak terlihat.
                                    let reserve_w = if prof.is_active { 56.0 } else { 20.0 };
                                    let max_chars = (((w - reserve_w) / 9.0) as usize).max(6);
                                    let shown = ellipsize(&prof.name, max_chars);
                                    painter.text(
                                        egui::pos2(rect.left() + 12.0, rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        shown.clone(),
                                        font,
                                        fg,
                                    );
                                    if prof.is_active {
                                        painter.text(
                                            egui::pos2(rect.right() - 10.0, rect.center().y),
                                            egui::Align2::RIGHT_CENTER,
                                            "Aktif",
                                            egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                            if selected { p.on_primary } else { p.ok },
                                        );
                                    }
                                    let clicked = resp.clicked();
                                    if shown != prof.name {
                                        resp.clone().on_hover_text(prof.name.clone());
                                    }
                                    if clicked {
                                        select_id = Some(prof.id);
                                    }
                                    if resp.secondary_clicked() {
                                        select_id = Some(prof.id);
                                    }
                                    // Menu klik-kanan profil: Aktifkan,
                                    // Duplikat, Ubah Nama, Hapus (dua langkah).
                                    let pid = prof.id;
                                    let prof_active = prof.is_active;
                                    let delete_armed = self.pending_delete_profile == Some(pid);
                                    resp.context_menu(|ui| {
                                        ui.set_min_width(180.0);
                                        let act_label = if prof_active {
                                            "Sudah aktif"
                                        } else {
                                            "Aktifkan"
                                        };
                                        if ui
                                            .add_enabled(!prof_active, egui::Button::new(act_label))
                                            .clicked()
                                        {
                                            menu_activate_id = Some(pid);
                                            ui.close_menu();
                                        }
                                        if ui.button("Duplikat").clicked() {
                                            menu_duplicate_id = Some(pid);
                                            ui.close_menu();
                                        }
                                        if ui.button("Ubah Nama").clicked() {
                                            menu_rename_id = Some(pid);
                                            ui.close_menu();
                                        }
                                        ui.separator();
                                        let del_label = if delete_armed {
                                            "Yakin hapus?"
                                        } else {
                                            "Hapus"
                                        };
                                        if ui
                                            .button(egui::RichText::new(del_label).color(p.danger))
                                            .clicked()
                                        {
                                            if delete_armed {
                                                menu_delete_id = Some(pid);
                                            } else {
                                                menu_arm_delete_id = Some(pid);
                                            }
                                            ui.close_menu();
                                        }
                                    });
                                    // Editor Ubah Nama inline di bawah barisnya.
                                    if self.renaming_profile_id == Some(prof.id) {
                                        ui.add_space(4.0);
                                        let edit_resp = ui.add(
                                            egui::TextEdit::singleline(&mut self.rename_draft)
                                                .hint_text("Nama profil…")
                                                .text_color(p.on_surface)
                                                .margin(egui::Margin::symmetric(10.0, 8.0))
                                                .desired_width(ui.available_width()),
                                        );
                                        if self.rename_focus_pending {
                                            edit_resp.request_focus();
                                            self.rename_focus_pending = false;
                                        }
                                        if edit_resp.lost_focus()
                                            && ui.input(|i| i.key_pressed(egui::Key::Enter))
                                        {
                                            rename_save_id = Some(prof.id);
                                        }
                                        ui.horizontal(|ui| {
                                            if tonal_button(ui, "Batal", &p).clicked() {
                                                rename_cancel_clicked = true;
                                            }
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if primary_button(ui, "Simpan", &p).clicked() {
                                                        rename_save_id = Some(prof.id);
                                                    }
                                                },
                                            );
                                        });
                                        ui.add_space(4.0);
                                    }
                                    ui.add_space(4.0);
                                }
                                if self.profiles.is_empty() {
                                    variant_label(ui, "Belum ada profil.", &p);
                                }
                            });
                        // Blok bawah sticky: tombol profil baru,
                        // Activate/Delete, lalu kotak Web Dashboard.
                        let bottom_top = ui.cursor().top();
                        ui.vertical(|ui| {
                            ui.add_space(8.0);
                            // Profil terpilih untuk tombol Activate/Delete.
                            let sel_prof = self.selected_profile.and_then(|id| {
                                self.profiles.iter().find(|pr| pr.id == id).cloned()
                            });
                            let sel_exists = sel_prof.is_some();
                            let sel_is_active =
                                sel_prof.as_ref().map(|pr| pr.is_active).unwrap_or(false);
                            let del_label = if self.pending_delete_profile == self.selected_profile
                                && self.selected_profile.is_some()
                            {
                                "Yakin hapus?"
                            } else {
                                "Delete"
                            };
                            // Baris 2 kolom: profil baru + hapus berdampingan
                            // (menggantikan dua tombol yang ditumpuk).
                            ui.horizontal(|ui| {
                                let gap = 10.0;
                                let w = ((ui.available_width() - gap) * 0.5).max(0.0);
                                let new_resp = ui.add(
                                    egui::Button::new(
                                        egui::RichText::new("+ New Profile")
                                            .strong()
                                            .color(p.on_surface),
                                    )
                                    .fill(p.surface_high)
                                    .rounding(egui::Rounding::same(10.0))
                                    .min_size(egui::vec2(w, 40.0)),
                                );
                                if new_resp.clicked() {
                                    self.show_new_profile = !self.show_new_profile;
                                }
                                ui.add_space(gap);
                                let del_resp = ui.add_enabled(
                                    sel_exists,
                                    egui::Button::new(
                                        egui::RichText::new(del_label)
                                            .strong()
                                            .color(p.on_error_container),
                                    )
                                    .fill(p.error_container)
                                    .rounding(egui::Rounding::same(10.0))
                                    .min_size(egui::vec2(w, 40.0)),
                                );
                                if del_resp.clicked() {
                                    delete_clicked = true;
                                }
                            });
                            if self.show_new_profile {
                                ui.add_space(6.0);
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.new_profile_name)
                                        .hint_text("Nama profil baru…")
                                        .text_color(p.on_surface)
                                        .margin(egui::Margin::symmetric(10.0, 8.0))
                                        .desired_width(ui.available_width()),
                                );
                                ui.horizontal(|ui| {
                                    if tonal_button(ui, "Batal", &p).clicked() {
                                        cancel_new = true;
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if primary_button(ui, "Tambah", &p).clicked() {
                                                add_confirm = true;
                                            }
                                        },
                                    );
                                });
                            }
                            ui.add_space(8.0);
                            let act_enabled = sel_exists && !sel_is_active;
                            // Sengaja TIDAK memakai `add_enabled_ui(false)`:
                            // egui memudar semua isinya ke
                            // `widgets.noninteractive.weak_bg_fill` (token
                            // `surface_low` ≈ putih di tema terang), sehingga
                            // tombol hilang samasekali. Status nonaktif
                            // ditampilkan lewat warna yang tetap terbaca.
                            let resp = ui.scope(|ui| {
                                let w = ui.available_width();
                                let sense = if act_enabled {
                                    egui::Sense::click()
                                } else {
                                    egui::Sense::hover()
                                };
                                let (rect, resp) =
                                    ui.allocate_exact_size(egui::vec2(w, 40.0), sense);
                                // Hijau selalu — ikut token success milik
                                // tema masing-masing. Status nonaktif hanya
                                // diredupkan fill-nya (bukan memudar egui).
                                let fill = if act_enabled {
                                    if resp.hovered() {
                                        p.success_container.gamma_multiply(1.15)
                                    } else {
                                        p.success_container
                                    }
                                } else {
                                    p.success_container.gamma_multiply(0.7)
                                };
                                let fg = p.on_success_container;
                                let painter = ui.painter();
                                painter.rect_filled(rect, egui::Rounding::same(10.0), fill);
                                let font = egui::FontId::new(
                                    14.0,
                                    egui::FontFamily::Name("OpenSans-Bold".into()),
                                );
                                let galley = ui
                                    .fonts(|f| f.layout_no_wrap("Activate".to_string(), font, fg));
                                let icon_w = 14.0;
                                let gap = 8.0;
                                let total_w = icon_w + gap + galley.size().x;
                                let start_x = rect.center().x - total_w * 0.5;
                                let ic = egui::pos2(start_x + icon_w * 0.5, rect.center().y);
                                let stroke = egui::Stroke::new(2.0_f32, fg);
                                painter.circle_stroke(ic, 6.5, stroke);
                                painter.add(egui::Shape::line(
                                    vec![
                                        ic + egui::vec2(-3.2, 0.2),
                                        ic + egui::vec2(-0.7, 2.7),
                                        ic + egui::vec2(3.6, -2.5),
                                    ],
                                    stroke,
                                ));
                                painter.galley(
                                    egui::pos2(
                                        start_x + icon_w + gap,
                                        rect.center().y - galley.size().y * 0.5,
                                    ),
                                    galley,
                                    fg,
                                );
                                resp
                            });
                            if resp.inner.clicked() {
                                activate_clicked = true;
                            }
                            // Kontrol sistem (dipindah dari halaman Jadwal):
                            // mulai/berhentikan scheduler + muat ulang jadwal.
                            ui.add_space(8.0);
                            let sys_running = cfg.scheduler_running;
                            let sys_resp = if sys_running {
                                wide_button(
                                    ui,
                                    "Berhentikan Sistem",
                                    p.error_container,
                                    p.on_error_container,
                                )
                            } else {
                                wide_button(ui, "Mulai Sistem", p.primary, p.on_primary)
                            };
                            if sys_resp.clicked() {
                                system_toggle_clicked = true;
                            }
                            ui.add_space(8.0);
                            if wide_button(ui, "Muat Ulang", p.surface_high, p.on_surface).clicked()
                            {
                                reload_clicked = true;
                            }
                            ui.add_space(12.0);
                            // Kotak Web Dashboard ala v1: URL + QR untuk dibuka dari HP.
                            egui::Frame::none()
                                .fill(p.surface_low)
                                .rounding(egui::Rounding::same(10.0))
                                .inner_margin(egui::Margin::same(10.0))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.label(
                                        egui::RichText::new("WEB DASHBOARD")
                                            .size(13.0)
                                            .strong()
                                            .color(p.on_variant),
                                    );
                                    ui.add_space(6.0);
                                    let web_status = self.state.web.status();
                                    // Di proses GUI anak server web
                                    // tidak jalan (milik induk), jadi
                                    // status lokalnya selalu Stopped —
                                    // tampilkan URL dari config saja.
                                    if (matches!(web_status, WebStatus::Running)
                                        || !self.tray.notify_enabled())
                                        && cfg.web_enabled
                                    {
                                        let url = format!(
                                            "http://{}:{}",
                                            self.state.local_ip(),
                                            cfg.web_port
                                        );
                                        ui.hyperlink(url.clone());
                                        ui.add_space(8.0);
                                        let avail_w = ui.available_width();
                                        let qr_d = 140.0_f32.min(avail_w);
                                        let quiet = 10.0_f32;
                                        ui.horizontal(|ui| {
                                            ui.add_space(((avail_w - qr_d) / 2.0).max(0.0));
                                            let (rect, _) = ui.allocate_exact_size(
                                                egui::vec2(qr_d, qr_d),
                                                egui::Sense::hover(),
                                            );
                                            let painter = ui.painter();
                                            painter.rect_filled(
                                                rect,
                                                egui::Rounding::same(8.0),
                                                egui::Color32::WHITE,
                                            );
                                            let inner = rect.shrink(quiet);
                                            if let Ok(code) = qrcode::QrCode::new(url.as_bytes()) {
                                                let w = code.width();
                                                if w > 0 && inner.width() > 0.0 {
                                                    let cell = inner.width() / w as f32;
                                                    for (i, cell_color) in
                                                        code.to_colors().iter().enumerate()
                                                    {
                                                        if *cell_color == qrcode::Color::Dark {
                                                            let cx = inner.left()
                                                                + (i % w) as f32 * cell;
                                                            let cy =
                                                                inner.top() + (i / w) as f32 * cell;
                                                            painter.rect_filled(
                                                                egui::Rect::from_min_size(
                                                                    egui::pos2(cx, cy),
                                                                    egui::vec2(cell, cell),
                                                                ),
                                                                0.0,
                                                                egui::Color32::BLACK,
                                                            );
                                                        }
                                                    }
                                                }
                                            }
                                        });
                                    } else if let WebStatus::Error(e) = web_status {
                                        variant_label(ui, format!("Gagal: {e}"), &p);
                                    } else if cfg.web_enabled {
                                        variant_label(ui, "Menyalakan server web…", &p);
                                    } else {
                                        variant_label(
                                            ui,
                                            "Web dashboard nonaktif (nyalakan di Settings).",
                                            &p,
                                        );
                                    }
                                });
                        });
                        self.sidebar_bottom_height = (ui.cursor().top() - bottom_top
                            + ui.spacing().item_spacing.y)
                            .max(160.0);
                    });
            });
        if let Some(pid) = select_id {
            self.selected_profile = Some(pid);
            // Jangan batalkan "Yakin hapus?" saat profil yang sama
            // diklik-kanan lagi untuk konfirmasi lewat menu konteks.
            if self.pending_delete_profile != Some(pid) {
                self.pending_delete_profile = None;
            }
            self.selected_schedule_id = None;
            if self.renaming_profile_id.is_some() && self.renaming_profile_id != Some(pid) {
                self.renaming_profile_id = None;
                self.rename_draft.clear();
                self.rename_focus_pending = false;
            }
            self.reload_schedules();
        }
        if let Some(pid) = menu_rename_id {
            self.selected_profile = Some(pid);
            self.selected_schedule_id = None;
            self.rename_draft = self
                .profiles
                .iter()
                .find(|pr| pr.id == pid)
                .map(|pr| pr.name.clone())
                .unwrap_or_default();
            self.renaming_profile_id = Some(pid);
            self.rename_focus_pending = true;
            self.reload_schedules();
        }
        if let Some(pid) = menu_duplicate_id {
            match self.state.db.duplicate_profile(pid) {
                Ok(Some(new_id)) => {
                    self.reload_profiles();
                    self.selected_profile = Some(new_id);
                    self.pending_delete_profile = None;
                    self.selected_schedule_id = None;
                    self.reload_schedules();
                    self.say("Profil diduplikat beserta jadwalnya.", false);
                }
                Ok(None) => self.say("Profil asal tidak ditemukan.", true),
                Err(e) => self.say(format!("Gagal menduplikat profil: {e:#}"), true),
            }
        }
        if let Some(pid) = menu_arm_delete_id {
            self.selected_profile = Some(pid);
            self.pending_delete_profile = Some(pid);
            self.say(
                "Klik Hapus lagi di menu klik-kanan profil ini untuk yakin menghapus.",
                true,
            );
        }
        if rename_cancel_clicked {
            self.renaming_profile_id = None;
            self.rename_draft.clear();
            self.rename_focus_pending = false;
        }
        if let Some(pid) = rename_save_id {
            let name = self.rename_draft.trim().to_string();
            if name.is_empty() {
                self.say("Nama profil tidak boleh kosong.", true);
            } else {
                match self.state.db.rename_profile(pid, &name) {
                    Ok(true) => {
                        self.renaming_profile_id = None;
                        self.rename_draft.clear();
                        self.rename_focus_pending = false;
                        self.reload_profiles();
                        self.say("Nama profil diubah.", false);
                    }
                    Ok(false) => self.say("Profil tidak ditemukan.", true),
                    Err(e) => self.say(format!("Gagal mengubah nama: {e:#}"), true),
                }
            }
        }
        if add_confirm {
            let name = self.new_profile_name.trim().to_string();
            if name.is_empty() {
                self.say("Nama profil tidak boleh kosong.", true);
            } else {
                match self.state.db.create_profile(&name, None, "#3b82f6") {
                    Ok(id) => {
                        self.new_profile_name.clear();
                        self.show_new_profile = false;
                        self.reload_profiles();
                        self.selected_profile = Some(id);
                        self.selected_schedule_id = None;
                        self.reload_schedules();
                        self.say("Profil dibuat. Aktifkan agar dipakai bel.", false);
                    }
                    Err(e) => self.say(format!("Gagal membuat profil: {e:#}"), true),
                }
            }
        }
        if cancel_new {
            self.new_profile_name.clear();
            self.show_new_profile = false;
        }
        let activate_target = menu_activate_id.or(if activate_clicked {
            self.selected_profile
        } else {
            None
        });
        if let Some(pid) = activate_target {
            self.selected_profile = Some(pid);
            self.state.config.update(|c| c.clear_profile_range());
            match self.state.db.set_active_profile(pid) {
                Ok(_) => {
                    self.reload_profiles();
                    self.say("Profil diaktifkan — scheduler langsung memakainya.", false);
                }
                Err(e) => self.say(format!("Gagal mengaktifkan: {e:#}"), true),
            }
        }
        let delete_target = menu_delete_id.or(if delete_clicked {
            self.selected_profile
        } else {
            None
        });
        if let Some(pid) = delete_target {
            if menu_delete_id.is_some() || self.pending_delete_profile == Some(pid) {
                match self.state.db.delete_profile(pid) {
                    Ok(_) => {
                        self.pending_delete_profile = None;
                        if self.renaming_profile_id == Some(pid) {
                            self.renaming_profile_id = None;
                            self.rename_draft.clear();
                            self.rename_focus_pending = false;
                        }
                        if self.state.config().profile_range_profile_id == pid {
                            self.state.config.update(|c| c.clear_profile_range());
                        }
                        self.reload_profiles();
                        self.selected_profile = self
                            .active_profile()
                            .map(|x| x.id)
                            .or_else(|| self.profiles.first().map(|x| x.id));
                        self.selected_schedule_id = None;
                        self.reload_schedules();
                        self.say("Profil dihapus.", false);
                    }
                    Err(e) => self.say(format!("Gagal menghapus: {e:#}"), true),
                }
            } else {
                self.pending_delete_profile = Some(pid);
            }
        }
        if system_toggle_clicked {
            let v = !self.state.config().scheduler_running;
            self.state.config.update(|c| c.scheduler_running = v);
            self.say(
                if v {
                    "Sistem bel dimulai — bel akan berbunyi sesuai jadwal."
                } else {
                    "Sistem bel diberhentikan — bel tidak akan berbunyi."
                },
                false,
            );
        }
        if reload_clicked {
            self.pending_delete_schedule = None;
            self.reload_schedules();
            self.say("Jadwal dimuat ulang dari data.", false);
        }
    }

    /// Bilah status bawah (token `nav`): status sistem, bel berikutnya,
    /// dan petunjuk Esc — selalu terlihat.
    fn status_bar(&mut self, ctx: &egui::Context, p: Palette) {
        let cfg = self.state.config();
        let now = self.now_in_config_tz();
        let next = self.next_bell_display(&now);
        // Pesan feedback sementara ala QStatusBar.showMessage (v1):
        // tampil di bilah status menggantikan "Berikutnya", lalu hilang.
        let notice_now = match (&self.notice, self.notice_until) {
            (Some((msg, is_error)), Some(until)) if std::time::Instant::now() < until => {
                Some((msg.clone(), *is_error))
            }
            (Some(_), Some(_)) => {
                self.notice = None;
                self.notice_until = None;
                None
            }
            _ => None,
        };
        egui::TopBottomPanel::bottom("ravaa-status")
            .show_separator_line(false)
            .frame(
                egui::Frame::none()
                    .fill(p.nav)
                    .inner_margin(egui::Margin::symmetric(16.0, 7.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if cfg.scheduler_running {
                        pill(ui, "Sistem aktif", p.success_container, p.ok);
                    } else {
                        pill(
                            ui,
                            "Sistem berhenti",
                            p.error_container,
                            p.on_error_container,
                        );
                    }
                    if let Some((msg, is_error)) = &notice_now {
                        let short: String = if msg.chars().count() > 90 {
                            msg.chars().take(90).collect::<String>() + "…"
                        } else {
                            msg.clone()
                        };
                        if *is_error {
                            pill(ui, &short, p.error_container, p.on_error_container);
                        } else {
                            pill(ui, &short, p.success_container, p.ok);
                        }
                    } else {
                        match &next {
                            Some(n) => {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Berikutnya {}, {}",
                                        dot_time(&n.at.format("%H:%M").to_string()),
                                        n.name
                                    ))
                                    .color(p.nav_text),
                                );
                            }
                            None => {
                                ui.label(
                                    egui::RichText::new("Bel berikutnya: —").color(p.nav_muted),
                                );
                            }
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            egui::RichText::new("Esc: hentikan bunyi")
                                .size(14.0)
                                .color(p.nav_muted),
                        );
                        ui.label(
                            egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .size(14.0)
                                .color(p.nav_muted),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "© {} Ravaa Creative",
                                chrono::Local::now().year()
                            ))
                            .size(14.0)
                            .color(p.nav_muted),
                        );
                    });
                });
            });
    }

    // -- Beranda ------------------------------------------------------------

    // -- Jadwal -------------------------------------------------------------

    fn ui_jadwal(&mut self, ui: &mut egui::Ui) {
        let p = self.palette;
        // Profil yang diedit dipilih lewat dropdown select — banyak
        // profil tidak menumpuk menjadi chip-chip bertumpuk. Di
        // desktop lebar pemilihannya lewat daftar profil di sidebar v1.
        if !self.wide_layout {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Profil").strong().color(p.on_surface));
                let mut chosen_pid = self.selected_profile.unwrap_or(0);
                let current_label = self
                    .profiles
                    .iter()
                    .find(|pr| pr.id == chosen_pid)
                    .map(|pr| {
                        if pr.is_active {
                            format!("{} (aktif)", pr.name)
                        } else {
                            pr.name.clone()
                        }
                    })
                    .unwrap_or_else(|| "Pilih profil".to_string());
                egui::ComboBox::from_id_salt("profil-jadwal")
                    .selected_text(current_label)
                    .width(260.0)
                    .show_ui(ui, |ui| {
                        for prof in self.profiles.clone() {
                            let label = if prof.is_active {
                                format!("{} (aktif)", prof.name)
                            } else {
                                prof.name.clone()
                            };
                            ui.selectable_value(&mut chosen_pid, prof.id, label);
                        }
                    });
                if chosen_pid != self.selected_profile.unwrap_or(0) && chosen_pid != 0 {
                    self.selected_profile = Some(chosen_pid);
                    self.pending_delete_schedule = None;
                    self.selected_schedule_id = None;
                    self.reload_schedules();
                }
            });
        }
        ui.add_space(12.0);

        // Semua jadwal profil terpilih ditampilkan (filter hari dihapus:
        // baris "Diterapkan pada hari" tidak perlu).
        let filtered_idx: Vec<usize> = (0..self.schedules.len()).collect();

        if self.selected_profile.is_none() {
            card(ui, &p, p.surface_low, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    egui::RichText::new(
                        "Belum ada profil. Buat profil di halaman Profil, lalu atur jadwalnya di sini.",
                    )
                    .color(p.on_variant),
                );
            });
            return;
        }
        if self.active_profile().map(|x| x.id) != self.selected_profile {
            variant_label(
                ui,
                "Profil yang dibuka ini TIDAK aktif — bel tidak berbunyi darinya. Aktifkan di halaman Profil bila ingin memakainya.",
                &p,
            );
            ui.add_space(8.0);
        }

        // Window OS baru yang terpisah untuk tambah jam (bukan modal
        // overlay): viewport egui tersendiri berjudul "Tambah Jam"
        // dengan tombol Simpan/Batal. Simpan yang gagal validasi tetap
        // membuka window; tombol X/Esc/Batal mengosongkan form.
        if self.show_add_form {
            let mut form_save = false;
            let mut form_cancel = false;
            let mut form_test = false;
            let mut form_pick = false;
            let form_title = if self.editing_schedule_id.is_some() {
                "Ubah Jam"
            } else {
                "Tambah Jam"
            };
            let builder = egui::ViewportBuilder::default()
                .with_title(form_title)
                .with_inner_size([540.0, 600.0])
                .with_min_inner_size([420.0, 420.0]);
            ui.ctx().show_viewport_immediate(
                egui::ViewportId::from_hash_of("tambah-jam"),
                builder,
                |ctx, class| {
                    if class == egui::ViewportClass::Embedded {
                        // Backend tanpa multi-viewport: jatuh ke Window biasa.
                        egui::Window::new(form_title)
                            .collapsible(false)
                            .resizable(false)
                            .default_width(440.0)
                            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                            .show(ctx, |ui| {
                                add_form_content(
                                    ui,
                                    &p,
                                    &mut self.form_name,
                                    &mut self.form_time,
                                    &mut self.form_duration,
                                    &mut self.form_days,
                                    &mut self.form_audio,
                                    &mut form_pick,
                                    &mut form_test,
                                );
                                ui.add_space(12.0);
                                add_form_buttons(ui, &p, &mut form_save, &mut form_cancel);
                            });
                    } else {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            egui::Frame::none()
                                .inner_margin(egui::Margin::same(16.0))
                                .show(ui, |ui| {
                                    let avail_h = ui.available_height();
                                    egui::ScrollArea::vertical()
                                        .auto_shrink([false, false])
                                        .max_height((avail_h - 96.0).max(180.0))
                                        .show(ui, |ui| {
                                            add_form_content(
                                                ui,
                                                &p,
                                                &mut self.form_name,
                                                &mut self.form_time,
                                                &mut self.form_duration,
                                                &mut self.form_days,
                                                &mut self.form_audio,
                                                &mut form_pick,
                                                &mut form_test,
                                            );
                                        });
                                    ui.add_space(8.0);
                                    ui.separator();
                                    ui.add_space(8.0);
                                    add_form_buttons(ui, &p, &mut form_save, &mut form_cancel);
                                });
                        });
                    }
                    if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::S)) {
                        form_save = true;
                    }
                    if ctx.input(|i| i.key_pressed(egui::Key::Escape))
                        || ctx.input(|i| i.viewport().close_requested())
                    {
                        form_cancel = true;
                    }
                },
            );
            if form_pick {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Pilih File Audio")
                    .set_directory(self.state.paths.user_audio_dir())
                    .add_filter("Audio", &["mp3", "wav", "ogg"])
                    .pick_file()
                {
                    self.form_audio = path.to_string_lossy().into_owned();
                }
            }
            if form_test {
                let f = none_if_empty(self.form_audio.clone());
                self.state
                    .ring_manual("Tes Audio (Tambah Jam)", f.as_deref());
                self.say("Tes audio diputar.", false);
            }
            if form_save {
                self.save_form_window();
            } else if form_cancel {
                self.clear_add_form();
                self.show_add_form = false;
            }
        }

        // Tabel: Nama | Mulai | Menit | Selesai | Suara | Uji | (aktif, hapus)
        // Menit = jeda ke bel berikutnya pada daftar ini (model belum
        // menyimpan durasi) — Selesai dihitung otomatis darinya.
        let mut derived: HashMap<usize, (String, String, bool)> = HashMap::new();
        {
            // Menit/Selesai dari durasi tersimpan; tabrakan bila bel
            // berikutnya mulai sebelum bel ini selesai (atau jam sama).
            let mut starts: Vec<(usize, i32, i32)> = filtered_idx
                .iter()
                .filter_map(|&i| {
                    let s = &self.schedules[i];
                    minutes_of(&s.time).map(|m| (i, m, s.duration_minutes))
                })
                .collect();
            starts.sort_by_key(|&(_, m, _)| m);
            for (pos, (idx, start, dur)) in starts.iter().enumerate() {
                let collision = starts
                    .get(pos + 1)
                    .map(|n| n.1 < start + dur)
                    .unwrap_or(false)
                    || starts.iter().any(|&(j, st, _)| j != *idx && st == *start);
                derived.insert(
                    *idx,
                    (dur.to_string(), fmt_hhmm_dot(start + dur), collision),
                );
            }
        }

        // Bel berikutnya: dari thread scheduler, atau dihitung ulang
        // dari DB bila scheduler berhenti. Hanya dipakai bila jadwalnya
        // ada di daftar yang sedang ditampilkan (bila profil berbeda
        // dengan profil aktif, tidak ada baris yang disorot).
        let next_now = self.now_in_config_tz();
        let next_row: Option<(i64, String)> = self
            .next_bell_display(&next_now)
            .filter(|n| self.schedules.iter().any(|s| s.id == n.schedule_id))
            .map(|n| {
                let jam = dot_time(&n.at.format("%H:%M").to_string());
                (n.schedule_id, format!("{jam}, {}", n.name))
            });
        let next_id = next_row.as_ref().map(|(id, _)| *id);
        // Bila tidak ada bel berikutnya di daftar ini (mis. profil yang
        // dibuka berbeda dari profil aktif), reset penanda gulir agar
        // tabel bergulir lagi ke barisnya saat daftar cocok kembali.
        if next_row.is_none() {
            self.next_scroll_for = None;
        }

        let mut reload_after = false;
        let mut select_sched: Option<i64> = None;
        let mut bel_pulang_clicked = false;
        card(ui, &p, p.surface, |ui| {
            ui.set_width(ui.available_width());
            // Kartu diisi setinggi sisa panel utama (full window);
            // area gulir baris tabel mengambil ruang selebihnya.
            ui.set_height(ui.available_height());
            let chrome_top = ui.cursor().top();
            let mut rows_h_used = 0.0f32;
            if filtered_idx.is_empty() {
                variant_label(
                    ui,
                    "Tidak ada jadwal pada pilihan ini. Gunakan tombol \"+ Tambah jam\" di bawah untuk menambah.",
                    &p,
                );
            } else {
                let card_w = ui.available_width();
                let table_w = card_w.max(848.0);
                // Kolom tetap (No/aktif/Mulai/Menit/Selesai/Uji/Hapus +
                // jarak) dihitung dari lebar kartu; sisa lebarnya dibagi
                // ke Nama & Suara agar setiap baris panjang penuh seperti
                // referensi — dihitung di sini, bukan dari sisa ruang
                // ScrollArea (yang membuat Grid memampatkan kolom).
                let fixed_w = 44.0 + 44.0 + 100.0 + 88.0 + 72.0 + 48.0;
                let flex_w = (table_w - fixed_w).max(250.0);
                // Tanpa batas atas: Nama & Suara selalu mengisi sisa
                // lebar kartu penuh berapapun lebar jendelanya.
                let name_w = (flex_w * 0.55).max(130.0);
                let audio_w = (flex_w * 0.45).max(120.0);
                // Urutan tampil sesuai sort header (Nama/Mulai, naik/turun);
                // tabrakan tetap dihitung kronologis dari durasi tersimpan.
                let mut display_idx = filtered_idx.clone();
                if self.sort_by_name {
                    display_idx.sort_by(|&a, &b| {
                        self.schedules[a]
                            .name
                            .to_lowercase()
                            .cmp(&self.schedules[b].name.to_lowercase())
                            .then_with(|| {
                                minutes_of(&self.schedules[a].time)
                                    .cmp(&minutes_of(&self.schedules[b].time))
                            })
                    });
                } else {
                    display_idx.sort_by(|&a, &b| {
                        minutes_of(&self.schedules[a].time)
                            .cmp(&minutes_of(&self.schedules[b].time))
                            .then_with(|| {
                                self.schedules[a]
                                    .name
                                    .to_lowercase()
                                    .cmp(&self.schedules[b].name.to_lowercase())
                            })
                    });
                }
                if self.sort_desc {
                    display_idx.reverse();
                }
                // Minimum kecil agar di monitor pendek (800x600) toolbar
                // tetap terlihat — barisnya cukup digulir di area sempit.
                let rows_h = (ui.available_height() - self.jadwal_chrome_height).max(48.0);
                rows_h_used = rows_h;
                egui::ScrollArea::horizontal()
                    .id_salt("jadwal-hscroll")
                    .max_width(card_w)
                    .show(ui, |ui| {
                        ui.set_min_width(table_w);
                        egui::Frame::none()
                            .fill(p.soft)
                            .rounding(egui::Rounding::same(8.0))
                            .inner_margin(egui::Margin::symmetric(0.0, 4.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    table_header(ui, "No", 44.0, &p);
                                    table_header(ui, "Aktif", 44.0, &p);
                                    let nama_label = if self.sort_by_name {
                                        if self.sort_desc {
                                            "Nama (Z-A)"
                                        } else {
                                            "Nama (A-Z)"
                                        }
                                    } else {
                                        "Nama"
                                    };
                                    if table_header_sort(ui, nama_label, name_w, &p).clicked() {
                                        if self.sort_by_name {
                                            self.sort_desc = !self.sort_desc;
                                        } else {
                                            self.sort_by_name = true;
                                            self.sort_desc = false;
                                        }
                                    }
                                    let mulai_label = if !self.sort_by_name {
                                        if self.sort_desc {
                                            "Mulai (v)"
                                        } else {
                                            "Mulai (^)"
                                        }
                                    } else {
                                        "Mulai"
                                    };
                                    if table_header_sort(ui, mulai_label, 100.0, &p).clicked() {
                                        if !self.sort_by_name {
                                            self.sort_desc = !self.sort_desc;
                                        } else {
                                            self.sort_by_name = false;
                                            self.sort_desc = false;
                                        }
                                    }
                                    table_header(ui, "Menit", 88.0, &p);
                                    table_header(ui, "Selesai", 72.0, &p);
                                    table_header(ui, "Suara", audio_w, &p);
                                });
                                draw_column_separators(
                                    ui.painter(),
                                    ui.min_rect(),
                                    &[44.0, 44.0, name_w, 100.0, 88.0, 72.0],
                                    p.outline_variant,
                                );
                            });
                        egui::ScrollArea::vertical()
                            .id_salt("jadwal-vscroll")
                            .auto_shrink([false, false])
                            .max_height(rows_h)
                            .show(ui, |ui| {
                                ui.set_min_width(table_w);
                                // Baris rapat tanpa jeda vertikal: jarak
                                // antar baris (item_spacing bawaan egui)
                                // adalah area mati yang tidak bisa diklik
                                // — baris jadi bedempetan dan seluruh
                                // tinggi baris menjadi hit-box klik.
                                ui.spacing_mut().item_spacing.y = 0.0;
                                let n_rows = display_idx.len();
                                for (pos, &idx) in display_idx.iter().enumerate() {
                                    let mut row = self.schedules[idx].clone();
                                    let mut test_clicked = false;
                                    let mut edit_clicked = false;
                                    let mut delete_clicked = false;
                                    let is_selected = self.selected_schedule_id == Some(row.id);
                                    // Baris yang akan berbunyi berikutnya
                                    // disorot (warna + strip kiri).
                                    let is_next = next_id == Some(row.id);
                                    let (menit, selesai, collision) = derived
                                        .get(&idx)
                                        .cloned()
                                        .unwrap_or_else(|| ("—".into(), "—".into(), false));
                                    // Hit-box baris didaftarkan sebelum checkbox
                                    // di dalamnya; margin baris 0 supaya rect
                                    // hit-box sama dengan baris terlihat
                                    // (tidak ada band mati yang gagal diklik).
                                    let rounding = if n_rows == 1 {
                                        egui::Rounding::same(8.0)
                                    } else if pos == 0 {
                                        egui::Rounding {
                                            nw: 8.0,
                                            ne: 8.0,
                                            sw: 0.0,
                                            se: 0.0,
                                        }
                                    } else if pos + 1 == n_rows {
                                        egui::Rounding {
                                            nw: 0.0,
                                            ne: 0.0,
                                            sw: 8.0,
                                            se: 8.0,
                                        }
                                    } else {
                                        // Baris tengah tanpa sudut membulat
                                        // agar baris rapat tidak bergerigi.
                                        egui::Rounding::ZERO
                                    };
                                    let was_active = row.is_active;
                                    let frame_resp = egui::Frame::none()
                                        .fill(if is_selected {
                                            p.primary_container
                                        } else if is_next {
                                            next_row_fill(&p)
                                        } else if pos % 2 == 0 {
                                            p.surface
                                        } else {
                                            p.surface_low
                                        })
                                        .rounding(rounding)
                                        .inner_margin(egui::Margin::same(0.0))
                                        .show(ui, |ui| {
                                            ui.scope_builder(
                                                egui::UiBuilder::new()
                                                    .id_salt(("sched-row", row.id))
                                                    .sense(egui::Sense::click()),
                                                |ui| {
                                                    manual_table_row(
                                                        ui,
                                                        &p,
                                                        pos + 1,
                                                        &mut row,
                                                        &menit,
                                                        &selesai,
                                                        collision,
                                                        is_selected,
                                                        is_next,
                                                        name_w,
                                                        audio_w,
                                                    );
                                                },
                                            )
                                            .response
                                        });
                                    self.schedules[idx] = row.clone();
                                    if row.is_active != was_active {
                                        // Centang Aktif langsung tersimpan ke
                                        // database (tanpa tombol Simpan, sama
                                        // seperti toggle lain) — scheduler
                                        // membaca dari database sehingga bel
                                        // langsung ikut/nonaktif. Baris lain
                                        // tidak ditulis ulang.
                                        match self.state.db.update_schedule(&row) {
                                            Ok(_) => {
                                                let keterangan = if row.is_active {
                                                    "diaktifkan"
                                                } else {
                                                    "dinonaktifkan"
                                                };
                                                self.say(
                                                    format!(
                                                        "Jadwal '{}' {keterangan}.",
                                                        row.name
                                                    ),
                                                    false,
                                                );
                                            }
                                            Err(e) => {
                                                // Gagal tulis: kembalikan draf
                                                // agar centang cocok dengan DB.
                                                let mut revert = row.clone();
                                                revert.is_active = was_active;
                                                self.schedules[idx] = revert;
                                                self.say(
                                                    format!(
                                                        "Gagal menyimpan status jadwal '{}': {e:#}",
                                                        row.name
                                                    ),
                                                    true,
                                                );
                                            }
                                        }
                                    }
                                    let mut row_resp = frame_resp.inner;
                                    if is_next {
                                        // Strip 4px di tepi kiri baris:
                                        // penanda "akan berbunyi" yang tetap
                                        // terbaca saat baris ikut terpilih
                                        // (latar biru `primary_container`).
                                        let r = row_resp.rect;
                                        ui.painter().rect_filled(
                                            egui::Rect::from_min_max(
                                                r.min,
                                                egui::pos2(r.min.x + 4.0, r.max.y),
                                            ),
                                            egui::Rounding {
                                                nw: rounding.nw,
                                                sw: rounding.sw,
                                                ne: 0.0,
                                                se: 0.0,
                                            },
                                            p.amber,
                                        );
                                        if let Some((_, ket)) = &next_row {
                                            row_resp = row_resp
                                                .on_hover_text(format!("Bel berikutnya: {ket}"));
                                        }
                                    }
                                    if is_next && self.next_scroll_for != Some(row.id) {
                                        // Gulir sekali ke baris ini — saat
                                        // pertama tampil dan setiap kali bel
                                        // berikutnya berganti — supaya
                                        // sorotan tidak tersembunyi di bawah
                                        // lipatan tabel. Sesudah itu posisi
                                        // gulir bebas dipegang user.
                                        ui.scroll_to_rect(
                                            row_resp.rect,
                                            Some(egui::Align::Center),
                                        );
                                        self.next_scroll_for = Some(row.id);
                                    }
                                    if row_resp.clicked() || row_resp.secondary_clicked() {
                                        select_sched = Some(row.id);
                                    }
                                    row_resp.context_menu(|ui| {
                                        ui.set_min_width(170.0);
                                        if ui.button("Putar (uji bel)").clicked() {
                                            test_clicked = true;
                                            ui.close_menu();
                                        }
                                        if ui.button("Ubah").clicked() {
                                            edit_clicked = true;
                                            ui.close_menu();
                                        }
                                        ui.separator();
                                        let del_label =
                                            if self.pending_delete_schedule == Some(row.id) {
                                                "Yakin hapus?"
                                            } else {
                                                "Hapus"
                                            };
                                        if ui
                                            .button(egui::RichText::new(del_label).color(p.danger))
                                            .clicked()
                                        {
                                            delete_clicked = true;
                                            ui.close_menu();
                                        }
                                    });
                                    if test_clicked {
                                        self.state
                                            .ring_manual(&row.name, row.audio_file.as_deref());
                                        self.say("Bel uji dibunyikan.", false);
                                    }
                                    if edit_clicked {
                                        self.editing_schedule_id = Some(row.id);
                                        self.editing_active = row.is_active;
                                        self.form_name = row.name.clone();
                                        self.form_time = row.time.clone();
                                        self.form_duration = row.duration_minutes.to_string();
                                        self.form_days = [false; 7];
                                        for d in &row.days {
                                            if (*d as usize) < 7 {
                                                self.form_days[*d as usize] = true;
                                            }
                                        }
                                        self.form_audio =
                                            row.audio_file.clone().unwrap_or_default();
                                        self.show_add_form = true;
                                    }
                                    if delete_clicked {
                                        if self.pending_delete_schedule == Some(row.id) {
                                            if self.state.db.delete_schedule(row.id).is_ok() {
                                                self.pending_delete_schedule = None;
                                                self.selected_schedule_id = None;
                                                reload_after = true;
                                                self.say(
                                                    format!("Jadwal '{}' dihapus.", row.name),
                                                    false,
                                                );
                                            } else {
                                                self.say(
                                                    format!("Gagal menghapus '{}'.", row.name),
                                                    true,
                                                );
                                            }
                                            break;
                                        }
                                        self.pending_delete_schedule = Some(row.id);
                                        self.say(
                                            "Klik Hapus lagi di menu klik-kanan baris ini untuk yakin menghapus.",
                                            true,
                                        );
                                    }
                                }
                            });
                    });
            }
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if icon_toolbar_button(
                    ui,
                    ToolbarIcon::Add,
                    p.surface_high,
                    p.on_surface,
                    "Tambah jam baru",
                    true,
                )
                .clicked()
                {
                    self.editing_schedule_id = None;
                    self.clear_add_form();
                    self.show_add_form = true;
                }
                // Play/Uji Bel hanya berarti bila ada baris terpilih
                // di daftar ini; tanpa itu tombol tampil nonaktif
                // (abu-abu, tidak bisa diklik) alih-alih hanya
                // menampilkan pesan kesalahan sesudah diklik.
                let play_enabled = self
                    .selected_schedule_id
                    .is_some_and(|id| self.schedules.iter().any(|s| s.id == id));
                let (play_fill, play_fg, play_tip) = if play_enabled {
                    (p.ok, p.bg, "Putar bel jadwal terpilih (uji bel)")
                } else {
                    (
                        p.surface_high,
                        p.on_variant,
                        "Pilih baris jadwal dulu untuk menguji bel",
                    )
                };
                if icon_toolbar_button(
                    ui,
                    ToolbarIcon::Play,
                    play_fill,
                    play_fg,
                    play_tip,
                    play_enabled,
                )
                .clicked()
                {
                    let target = self
                        .selected_schedule_id
                        .and_then(|id| self.schedules.iter().find(|s| s.id == id))
                        .cloned();
                    if let Some(row) = target {
                        self.state.ring_manual(&row.name, row.audio_file.as_deref());
                        self.say(format!("Bel '{}' dibunyikan.", row.name), false);
                    } else {
                        self.say("Pilih dulu jadwal yang akan diuji.", true);
                    }
                }
                if icon_text_toolbar_button(
                    ui,
                    ToolbarIcon::StopSound,
                    p.error_container,
                    p.on_error_container,
                    "Hentikan Bel",
                    "Hentikan bunyi bel yang sedang berbunyi (Esc)",
                )
                .clicked()
                {
                    self.state.audio.stop();
                    self.say("Bunyi dihentikan.", false);
                }
                // Sisi kanan: bel pulang manual (nada diatur di
                // Pengaturan → Suara).
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if primary_button(ui, "Bel Pulang", &p).clicked() {
                        bel_pulang_clicked = true;
                    }
                });
            });
            ui.add_space(4.0);
            variant_label(ui, "Klik kanan baris untuk Putar, Ubah, atau Hapus.", &p);
            // Kalibrasi tinggi chrome (header + toolbar di luar area
            // baris) dari frame ini agar frame berikutnya tabelnya
            // memenuhi sisa tinggi panel secara persis.
            if rows_h_used > 0.0 {
                self.jadwal_chrome_height =
                    (ui.cursor().top() - chrome_top - rows_h_used).clamp(100.0, 320.0);
            }
        });
        if bel_pulang_clicked {
            // Nada: `pulang_audio` → nada bawaan → bel default
            // (`ring_manual` sudah mener rantai fallback itu).
            let audio = self.state.config().pulang_audio.clone();
            self.state
                .ring_manual("Bel Pulang", none_if_empty(audio).as_deref());
            self.say("Bel pulang dibunyikan.", false);
        }
        if let Some(pid) = select_sched {
            self.selected_schedule_id = Some(pid);
            if self.pending_delete_schedule != Some(pid) {
                self.pending_delete_schedule = None;
            }
        }
        if reload_after {
            self.reload_schedules();
        }
    }

    /// Kosongkan form tambah jam ke nilai awal (untuk Batal/Esc/tutup window).
    fn clear_add_form(&mut self) {
        self.form_name.clear();
        self.form_time = "07:00".to_string();
        self.form_duration = "40".to_string();
        self.form_days = [true, true, true, true, true, true, false];
        self.form_audio.clear();
        self.editing_schedule_id = None;
        self.editing_active = true;
    }

    /// Simpan window form: tambah baru bila `editing_schedule_id`
    /// kosong, perbarui jadwal bila terisi (status aktif dipertahankan
    /// dari jadwal asal — checkbox Aktif dihapus dari form).
    fn save_form_window(&mut self) {
        let Some(pid) = self.selected_profile else {
            self.say("Pilih profil dulu di halaman Jadwal.", true);
            return;
        };
        let name = self.form_name.trim().to_string();
        if name.is_empty() {
            self.say("Nama jadwal tidak boleh kosong.", true);
            return;
        }
        if BellSchedule::parse_time(&self.form_time).is_none() {
            self.say(
                format!(
                    "Jam '{}' tidak valid — pakai format 24 jam, contoh 07:00.",
                    self.form_time
                ),
                true,
            );
            return;
        }
        let days: Vec<u8> = self
            .form_days
            .iter()
            .enumerate()
            .filter(|(_, on)| **on)
            .map(|(i, _)| i as u8)
            .collect();
        if days.is_empty() {
            self.say("Pilih minimal satu hari.", true);
            return;
        }
        let duration_minutes: i32 = match self.form_duration.trim().parse() {
            Ok(v) if (1..=600).contains(&v) => v,
            _ => {
                self.say("Menit tidak valid — isi angka durasi, contoh 40.", true);
                return;
            }
        };
        let time = self.form_time.trim().to_string();
        let audio = none_if_empty(self.form_audio.clone());
        let result = match self.editing_schedule_id {
            None => self
                .state
                .db
                .create_schedule(&NewSchedule {
                    profile_id: pid,
                    name,
                    time,
                    duration_minutes,
                    days,
                    audio_file: audio,
                    is_active: true,
                })
                .map(|_| ()),
            Some(id) => {
                let sched = BellSchedule {
                    id,
                    profile_id: pid,
                    name,
                    time,
                    duration_minutes,
                    days,
                    audio_file: audio,
                    is_active: self.editing_active,
                };
                self.state.db.update_schedule(&sched).map(|_| ())
            }
        };
        match result {
            Ok(()) => {
                let editing = self.editing_schedule_id.is_some();
                self.clear_add_form();
                self.show_add_form = false;
                self.reload_schedules();
                self.say(
                    if editing {
                        "Jadwal diperbarui."
                    } else {
                        "Jadwal ditambahkan."
                    },
                    false,
                );
            }
            Err(e) => self.say(format!("Gagal menyimpan jadwal: {e:#}"), true),
        }
    }

    // -- Profil -------------------------------------------------------------

    /// Simpan rentang tanggal profil ke config dan aktifkan sekarang
    /// bila hari ini termasuk rentang (scheduler mengembalikan
    /// otomatis setelah rentang berakhir).
    fn apply_profile_range_gui(&mut self, pid: i64, from: NaiveDate, until: NaiveDate) {
        let today = self.now_in_config_tz().date_naive();
        let fallback = self
            .active_profile()
            .map(|pr| pr.id)
            .filter(|id| *id != pid)
            .unwrap_or(0);
        self.state.config.update(|c| {
            c.profile_range_from = from.format("%Y-%m-%d").to_string();
            c.profile_range_until = until.format("%Y-%m-%d").to_string();
            c.profile_range_profile_id = pid;
            c.profile_range_fallback_id = fallback;
        });
        let prof_name = self
            .profiles
            .iter()
            .find(|pr| pr.id == pid)
            .map(|pr| pr.name.clone())
            .unwrap_or_else(|| pid.to_string());
        if today >= from && today <= until {
            match self.state.db.set_active_profile(pid) {
                Ok(_) => {
                    self.reload_profiles();
                    self.say(
                        format!(
                            "Profil '{prof_name}' aktif {from} s.d. {until} — setelah itu kembali otomatis."
                        ),
                        false,
                    );
                }
                Err(e) => self.say(format!("Gagal mengaktifkan: {e:#}"), true),
            }
        } else {
            self.say(
                format!(
                    "Profil '{prof_name}' dijadwalkan aktif {from} s.d. {until} (belum mulai)."
                ),
                false,
            );
        }
    }

    // -- Riwayat ------------------------------------------------------------

    fn ui_riwayat(&mut self, ui: &mut egui::Ui) {
        let p = self.palette;
        let mut export_clicked = false;
        ui.horizontal_wrapped(|ui| {
            let (fill_s, fg_s) = if self.history_failed_only {
                (p.surface_high, p.on_surface)
            } else {
                (p.primary, p.on_primary)
            };
            if filled_button(ui, "Semua", fill_s, fg_s).clicked() {
                self.history_failed_only = false;
            }
            let (fill_g, fg_g) = if self.history_failed_only {
                (p.primary, p.on_primary)
            } else {
                (p.surface_high, p.on_surface)
            };
            if filled_button(ui, "Gagal saja", fill_g, fg_g).clicked() {
                self.history_failed_only = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if tonal_button(ui, "Muat Ulang", &p).clicked() {
                    self.reload_history();
                }
                if tonal_button(ui, "Ekspor CSV", &p).clicked() {
                    export_clicked = true;
                }
                let text = if self.pending_clear_history {
                    "Yakin bersihkan semua riwayat?"
                } else {
                    "Bersihkan Riwayat"
                };
                if danger_button(ui, text, &p).clicked() {
                    if self.pending_clear_history {
                        let _ = self.state.db.clear_history();
                        self.pending_clear_history = false;
                        self.reload_history();
                    } else {
                        self.pending_clear_history = true;
                    }
                }
            });
        });
        if export_clicked {
            self.export_history_csv();
        }
        ui.add_space(12.0);

        card(ui, &p, p.surface, |ui| {
            ui.set_width(ui.available_width());
            let rows: Vec<&BellHistory> = self
                .history
                .iter()
                .filter(|h| !self.history_failed_only || h.status == "FAILED")
                .collect();
            if rows.is_empty() {
                variant_label(
                    ui,
                    "Belum ada riwayat yang cocok. Bel akan tercatat di sini setiap berbunyi (termasuk manual & test).",
                    &p,
                );
                return;
            }
            // Tabel selebar kartu: lebar kolom proporsional dari lebar
            // kartu saat ini, jadi tetap penuh dan lurus di window
            // besar maupun kecil (tanpa scroll kanan-kiri).
            let card_w = ui.available_width();
            let avail = (card_w - 32.0).max(280.0);
            let tgl_w = avail * 0.26;
            let jam_w = avail * 0.11;
            let bel_w = avail * 0.33;
            let pemicu_w = avail * 0.13;
            let status_w = avail * 0.17;
            // Baris rapat tanpa jeda, sama persis dengan tabel
            // Schedules (`item_spacing.y = 0` + margin dalam baris 0):
            // padding tinggal dari tinggi sel 38px yang kontennya
            // di tengah.
            let old_spacing_y = ui.spacing().item_spacing.y;
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::Frame::none()
                .fill(p.soft)
                .rounding(egui::Rounding::same(8.0))
                .inner_margin(egui::Margin::symmetric(0.0, 4.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        table_header(ui, "Tanggal", tgl_w, &p);
                        table_header(ui, "Jam", jam_w, &p);
                        table_header(ui, "Bel", bel_w, &p);
                        table_header(ui, "Pemicu", pemicu_w, &p);
                        table_header(ui, "Status", status_w, &p);
                    });
                    draw_column_separators(
                        ui.painter(),
                        ui.min_rect(),
                        &[tgl_w, jam_w, bel_w, pemicu_w],
                        p.outline_variant,
                    );
                });
            let tz = tz_config(&self.state);
            let n_rows = rows.len();
            for (pos, h) in rows.iter().enumerate() {
                let p_r = p;
                // Sudut membulat hanya baris pertama/terakhir,
                // sama seperti baris tabel Schedules.
                let rounding = if n_rows == 1 {
                    egui::Rounding::same(8.0)
                } else if pos == 0 {
                    egui::Rounding {
                        nw: 8.0,
                        ne: 8.0,
                        sw: 0.0,
                        se: 0.0,
                    }
                } else if pos + 1 == n_rows {
                    egui::Rounding {
                        nw: 0.0,
                        ne: 0.0,
                        sw: 8.0,
                        se: 8.0,
                    }
                } else {
                    egui::Rounding::ZERO
                };
                egui::Frame::none()
                    .fill(if pos % 2 == 0 {
                        p_r.surface
                    } else {
                        p_r.surface_low
                    })
                    .rounding(rounding)
                    .inner_margin(egui::Margin::same(0.0))
                    .show(ui, |ui| {
                        let mut row_rect = egui::Rect::NOTHING;
                        ui.horizontal(|ui| {
                            let (tgl, jam) = tanggal_jam_id(&h.rang_at, tz);
                            table_cell(ui, tgl_w, |ui| {
                                ui.add_space(10.0);
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(tgl).color(p_r.on_surface),
                                    )
                                    .truncate(),
                                );
                            });
                            table_cell(ui, jam_w, |ui| {
                                ui.label(egui::RichText::new(jam).strong().color(p_r.on_surface));
                            });
                            table_cell(ui, bel_w, |ui| {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(
                                            h.schedule_name.clone().unwrap_or_default(),
                                        )
                                        .color(p_r.on_surface),
                                    )
                                    .truncate(),
                                );
                            });
                            table_cell(ui, pemicu_w, |ui| {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(if h.status.starts_with("MANUAL") {
                                            "Manual"
                                        } else {
                                            "Otomatis"
                                        })
                                        .color(p_r.on_variant),
                                    )
                                    .truncate(),
                                );
                            });
                            table_cell(ui, status_w, |ui| match h.status.as_str() {
                                "SUCCESS" => {
                                    pill(ui, "Berbunyi", p_r.success_container, p_r.ok);
                                }
                                "FAILED" => {
                                    pill(ui, "Gagal", p_r.error_container, p_r.on_error_container);
                                }
                                "MANUAL" | "MANUAL_TEST" => {
                                    pill(ui, "Manual", p_r.primary_container, p_r.accent);
                                }
                                other => {
                                    pill(ui, other, p_r.surface_highest, p_r.on_variant);
                                }
                            });
                            row_rect = ui.min_rect();
                        });
                        draw_column_separators(
                            ui.painter(),
                            row_rect,
                            &[tgl_w, jam_w, bel_w, pemicu_w],
                            p_r.outline_variant,
                        );
                    });
                if let Some(err) = &h.error_message {
                    ui.label(
                        egui::RichText::new(format!("Penyebab: {err}"))
                            .size(14.0)
                            .color(p.danger),
                    );
                    ui.add_space(2.0);
                }
            }
            ui.spacing_mut().item_spacing.y = old_spacing_y;
        });
    }

    // -- Pengaturan ---------------------------------------------------------

    /// Tab Log ala v1: konsol log aplikasi (tracing) dengan saring teks.
    fn ui_log(&mut self, ui: &mut egui::Ui) {
        let p = self.palette;
        ui.spacing_mut().item_spacing = egui::vec2(10.0, 8.0);
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(10.0, 8.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.log_filter_draft)
                    .hint_text("Saring log…")
                    .text_color(p.on_surface)
                    .margin(egui::Margin::symmetric(12.0, 10.0))
                    .desired_width(360.0),
            );
            if tonal_button(ui, "Bersihkan", &p).clicked() {
                crate::state::clear_log_lines();
            }
        });
        ui.add_space(12.0);
        card(ui, &p, p.surface, |ui| {
            ui.set_width(ui.available_width());
            ui.add_space(8.0);
            let lines = crate::state::log_lines_snapshot();
            let needle = self.log_filter_draft.trim().to_lowercase();
            let shown: Vec<&String> = lines
                .iter()
                .filter(|l| needle.is_empty() || l.to_lowercase().contains(&needle))
                .collect();
            if shown.is_empty() {
                variant_label(ui, "Belum ada log yang cocok.", &p);
                ui.add_space(8.0);
                return;
            }
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height((ui.available_height() - 8.0).max(180.0))
                .show(ui, |ui| {
                    for line in shown {
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(line.clone())
                                .font(egui::FontId::new(13.0, egui::FontFamily::Monospace))
                                .color(p.on_surface),
                        );
                    }
                    ui.add_space(8.0);
                });
        });
    }

    fn ui_pengaturan(&mut self, ui: &mut egui::Ui) {
        let p = self.palette;
        self.kota_poll();
        let cfg = self.state.config();
        ui.spacing_mut().item_spacing = egui::vec2(10.0, 8.0);
        let mut theme_choice: Option<String> = None;
        let mut save_tz_clicked = false;
        let mut test_speaker_clicked = false;
        let mut save_tone_clicked = false;
        let mut pick_tone = false;
        let mut pick_pulang = false;
        let mut test_pulang = false;
        let mut save_pulang = false;
        let mut holiday_sync_clicked = false;
        let mut holiday_clear_clicked = false;
        let mut holiday_example_clicked = false;
        let mut autostart_changed = false;
        let mut perilaku_changed: Option<u8> = None;
        let mut scheduler_changed: Option<bool> = None;
        let mut backup_clicked = false;
        let mut schedule_clicked = false;
        let mut icon_clicked = false;
        let sel_name = self
            .selected_profile
            .and_then(|pid| self.profiles.iter().find(|x| x.id == pid))
            .map(|x| x.name.clone())
            .unwrap_or_else(|| "—".to_string());
        card(ui, &p, p.surface, |ui| {
            ui.set_width(ui.available_width());
            ui.add_space(12.0);
            section_title(ui, "Profil & Durasi", &p);
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(format!("Pakai profil {sel_name} untuk berapa lama?"))
                    .strong()
                    .color(p.on_surface),
            );
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.radio_value(
                    &mut self.profil_duration,
                    0u8,
                    "Hari ini saja, besok kembali otomatis",
                );
                ui.radio_value(
                    &mut self.profil_duration,
                    1u8,
                    "Rentang tanggal, lalu kembali otomatis",
                );
                ui.radio_value(
                    &mut self.profil_duration,
                    2u8,
                    "Seterusnya, sampai saya ganti lagi",
                );
            });
            if self.profil_duration == 1 {
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    variant_label(ui, "Dari", &p);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.range_from_draft)
                            .hint_text("2026-01-05")
                            .text_color(p.on_surface)
                            .margin(egui::Margin::symmetric(10.0, 8.0))
                            .desired_width(140.0),
                    );
                    let resp = calendar_icon_button(ui, &p).on_hover_text("Pilih tanggal mulai");
                    if resp.clicked() {
                        icon_clicked = true;
                        if self.calendar_for == Some(0) {
                            self.calendar_for = None;
                        } else {
                            self.calendar_for = Some(0);
                            self.calendar_anchor =
                                egui::pos2(resp.rect.left(), resp.rect.bottom() + 6.0);
                            self.calendar_month =
                                NaiveDate::parse_from_str(self.range_from_draft.trim(), "%Y-%m-%d")
                                    .ok()
                                    .and_then(|d| d.with_day(1))
                                    .unwrap_or(self.calendar_month);
                        }
                    }
                    variant_label(ui, "Sampai", &p);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.range_until_draft)
                            .hint_text("2026-01-09")
                            .text_color(p.on_surface)
                            .margin(egui::Margin::symmetric(10.0, 8.0))
                            .desired_width(140.0),
                    );
                    let resp = calendar_icon_button(ui, &p).on_hover_text("Pilih tanggal akhir");
                    if resp.clicked() {
                        icon_clicked = true;
                        if self.calendar_for == Some(1) {
                            self.calendar_for = None;
                        } else {
                            self.calendar_for = Some(1);
                            self.calendar_anchor =
                                egui::pos2(resp.rect.left(), resp.rect.bottom() + 6.0);
                            self.calendar_month = NaiveDate::parse_from_str(
                                self.range_until_draft.trim(),
                                "%Y-%m-%d",
                            )
                            .ok()
                            .and_then(|d| d.with_day(1))
                            .unwrap_or(self.calendar_month);
                        }
                    }
                });
            }
            ui.add_space(10.0);
            if primary_button(ui, "Jadwalkan", &p).clicked() {
                schedule_clicked = true;
            }
        });
        // Popup kalender pemilih tanggal menempel tepat di bawah ikon
        // yang diklik (Area fixed_pos), bukan di tengah layar.
        if self.calendar_for.is_some() {
            let mut chosen: Option<NaiveDate> = None;
            let mut area_rect = egui::Rect::NOTHING;
            egui::Area::new(egui::Id::new("date-picker-area"))
                .fixed_pos(self.calendar_anchor)
                .order(egui::Order::Foreground)
                .movable(false)
                .show(ui.ctx(), |ui| {
                    let inner = egui::Frame::none()
                        .fill(p.surface)
                        .rounding(egui::Rounding::same(12.0))
                        .stroke(egui::Stroke::new(1.0_f32, p.outline))
                        .inner_margin(egui::Margin::same(14.0))
                        .show(ui, |ui| {
                            ui.set_width(252.0);
                            ui.set_max_width(252.0);
                            ui.horizontal(|ui| {
                                if tonal_button(ui, "<", &p).clicked() {
                                    self.calendar_month = shift_month(self.calendar_month, -1);
                                }
                                ui.label(bold_text(
                                    format!(
                                        "{} {}",
                                        MONTHS_ID[(self.calendar_month.month() - 1) as usize],
                                        self.calendar_month.year()
                                    ),
                                    16.0,
                                    p.on_surface,
                                ));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if tonal_button(ui, ">", &p).clicked() {
                                            self.calendar_month =
                                                shift_month(self.calendar_month, 1);
                                        }
                                    },
                                );
                            });
                            ui.add_space(8.0);
                            // Tabel kalender ala HTML: sel persegi 36px
                            // bersempadan rapat tanpa celah (7×36=252px),
                            // bergaris tepi di setiap sel agar batas
                            // kolom/baris lurus dan rapi.
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                                for h in ["Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"] {
                                    let (rect, _) = ui.allocate_exact_size(
                                        egui::vec2(36.0, 28.0),
                                        egui::Sense::hover(),
                                    );
                                    let painter = ui.painter();
                                    painter.rect_filled(rect, egui::Rounding::same(0.0), p.soft);
                                    painter.rect_stroke(
                                        rect,
                                        egui::Rounding::same(0.0),
                                        egui::Stroke::new(1.0_f32, p.outline_variant),
                                    );
                                    painter.text(
                                        rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        h,
                                        egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                        p.on_variant,
                                    );
                                }
                            });
                            let first = self.calendar_month;
                            let offset = crate::scheduler::weekday_mon0(first.weekday()) as usize;
                            let today = self.now_in_config_tz().date_naive();
                            let draft = match self.calendar_for {
                                Some(0) => self.range_from_draft.trim().to_string(),
                                Some(1) => self.range_until_draft.trim().to_string(),
                                _ => String::new(),
                            };
                            let mut cells: Vec<Option<NaiveDate>> = vec![None; offset];
                            for d in 1..=days_in_month(first.year(), first.month()) {
                                cells.push(NaiveDate::from_ymd_opt(first.year(), first.month(), d));
                            }
                            for week in cells.chunks(7) {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                                    for cell in week {
                                        let (rect, resp) = ui.allocate_exact_size(
                                            egui::vec2(36.0, 36.0),
                                            egui::Sense::click(),
                                        );
                                        let painter = ui.painter();
                                        match cell {
                                            None => {
                                                painter.rect_stroke(
                                                    rect,
                                                    egui::Rounding::same(0.0),
                                                    egui::Stroke::new(1.0_f32, p.outline_variant),
                                                );
                                            }
                                            Some(date) => {
                                                let is_selected =
                                                    draft == date.format("%Y-%m-%d").to_string();
                                                let fill = if is_selected {
                                                    p.primary
                                                } else if resp.hovered() {
                                                    p.surface_high
                                                } else {
                                                    egui::Color32::TRANSPARENT
                                                };
                                                painter.rect_filled(
                                                    rect,
                                                    egui::Rounding::same(0.0),
                                                    fill,
                                                );
                                                painter.rect_stroke(
                                                    rect,
                                                    egui::Rounding::same(0.0),
                                                    egui::Stroke::new(1.0_f32, p.outline_variant),
                                                );
                                                let fg = if is_selected {
                                                    p.on_primary
                                                } else if *date == today {
                                                    p.accent
                                                } else {
                                                    p.on_surface
                                                };
                                                let font = if is_selected || *date == today {
                                                    egui::FontId::new(
                                                        14.0,
                                                        egui::FontFamily::Name(
                                                            "OpenSans-Bold".into(),
                                                        ),
                                                    )
                                                } else {
                                                    egui::FontId::new(
                                                        14.0,
                                                        egui::FontFamily::Proportional,
                                                    )
                                                };
                                                painter.text(
                                                    rect.center(),
                                                    egui::Align2::CENTER_CENTER,
                                                    date.day().to_string(),
                                                    font,
                                                    fg,
                                                );
                                                if resp.clicked() {
                                                    chosen = Some(*date);
                                                }
                                            }
                                        }
                                    }
                                });
                            }
                            ui.add_space(4.0);
                            variant_label(ui, "Klik tanggal untuk memilih.", &p);
                        });
                    area_rect = inner.response.rect;
                });
            let clicked_outside = !icon_clicked
                && ui.ctx().input(|i| {
                    i.pointer.any_click()
                        && i.pointer
                            .interact_pos()
                            .map(|pos| !area_rect.contains(pos))
                            .unwrap_or(false)
                });
            if let Some(date) = chosen {
                let s = date.format("%Y-%m-%d").to_string();
                match self.calendar_for {
                    Some(0) => self.range_from_draft = s,
                    Some(1) => self.range_until_draft = s,
                    _ => {}
                }
                self.calendar_for = None;
            } else if clicked_outside {
                self.calendar_for = None;
            }
        }
        if schedule_clicked {
            let Some(pid) = self.selected_profile else {
                self.say("Pilih profil dulu.", true);
                return;
            };
            match self.profil_duration {
                2 => {
                    self.state.config.update(|c| c.clear_profile_range());
                    match self.state.db.set_active_profile(pid) {
                        Ok(_) => {
                            self.reload_profiles();
                            self.say("Profil diaktifkan seterusnya.", false);
                        }
                        Err(e) => self.say(format!("Gagal mengaktifkan: {e:#}"), true),
                    }
                }
                0 => {
                    let today = self.now_in_config_tz().date_naive();
                    self.apply_profile_range_gui(pid, today, today);
                }
                _ => {
                    let from = NaiveDate::parse_from_str(self.range_from_draft.trim(), "%Y-%m-%d");
                    let until =
                        NaiveDate::parse_from_str(self.range_until_draft.trim(), "%Y-%m-%d");
                    match (from, until) {
                        (Ok(f), Ok(u)) if f <= u => {
                            self.apply_profile_range_gui(pid, f, u);
                        }
                        _ => {
                            self.say(
                                "Tanggal tidak valid — format YYYY-MM-DD, contoh Dari 2026-01-05 Sampai 2026-01-09.",
                                true,
                            );
                        }
                    }
                }
            }
        }

        // Kartu-kartu Pengaturan dalam dua kolom sejajar yang **mengikuti
        // lebar window** (kolom = setengah lebar konten); di jendela
        // sempit kartu menumpuk selebar penuh. Data tetap selebar penuh.
        let avail = ui.available_width();
        // Dua kolom hanya bila muat. Jendela sempit → kartu menumpuk
        // satu kolom. Pindah baris dilakukan eksplisit dengan `end_row`:
        // wrap otomatis egui tidak memicu untuk `ui.vertical` (lebar
        // anak = lebar tersedia), sehingga tanpa ini kolom kedua tetap
        // disusun sejajar dan meluber ke luar jendela.
        let dua_kolom = avail >= 740.0;
        let col_w = if dua_kolom {
            (avail - 12.0) / 2.0
        } else {
            avail
        };
        ui.horizontal_wrapped(|ui| {
            // Selisih antar kolom 12px (bukan item_spacing baku 10)
            // agar col_w di atas pas dengan lebar konten.
            ui.spacing_mut().item_spacing.x = 12.0;
            ui.vertical(|ui| {
                ui.set_width(col_w);
                // --- Tampilan ---
                card(ui, &p, p.surface, |ui| {
                    ui.set_width(ui.available_width());
                    section_title(ui, "Tampilan", &p);
                    ui.add_space(10.0);
                    variant_label(ui, "Tema", &p);
                    ui.horizontal_wrapped(|ui| {
                        let cur = if cfg.theme == "dark-v1" {
                            "dark-v1"
                        } else if cfg.theme == "light" {
                            "light"
                        } else {
                            "dark"
                        };
                        for (label, value) in
                            [("Dark", "dark"), ("Dark v1", "dark-v1"), ("Terang", "light")]
                        {
                            let (fill, fg) = if cur == value {
                                (p.primary, p.on_primary)
                            } else {
                                (p.surface_high, p.on_surface)
                            };
                            if filled_button(ui, label, fill, fg).clicked() && cur != value {
                                theme_choice = Some(value.to_string());
                            }
                        }
                    });
                    variant_label(
                        ui,
                        "Dark = abu netral VS Code 2026; Dark v1 = palet biru versi 1; Terang = palet terang versi 1.",
                        &p,
                    );
                    ui.add_space(10.0);
                    variant_label(ui, "Skala tampilan", &p);
                    ui.horizontal(|ui| {
                        let avail = ui.available_width();
                        let old_width = ui.spacing().slider_width;
                        ui.style_mut().spacing.slider_width = (avail - 70.0).max(120.0);
                        let resp = add_slider(ui, |ui| {
                            ui.add(
                                egui::Slider::new(&mut self.ui_scale_draft, 0.70..=1.10)
                                    .show_value(false),
                            )
                        });
                        ui.style_mut().spacing.slider_width = old_width;
                        ui.label(
                            egui::RichText::new(format!("{:.0}%", self.ui_scale_draft * 100.0))
                                .strong()
                                .color(p.on_surface),
                        );
                        if resp.changed() {
                            let v = (self.ui_scale_draft * 100.0).round() / 100.0;
                            self.ui_scale_draft = v;
                            self.state.config.update(|c| c.ui_scale = v);
                            let th = self.state.config().theme;
                            self.palette = theme::apply(ui.ctx(), &th, v);
                        }
                    });
                    variant_label(
                        ui,
                        "Perkecil bila kartu terasa terlalu besar di monitor kecil (bawaan 85%). Langsung berlaku.",
                        &p,
                    );
                    ui.add_space(10.0);
                    ui.horizontal_wrapped(|ui| {
                        variant_label(ui, "Zona waktu", &p);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.timezone_draft)
                                .text_color(p.on_surface)
                                .margin(egui::Margin::symmetric(12.0, 10.0))
                                .desired_width(200.0),
                        );
                        if primary_button(ui, "Simpan Zona Waktu", &p).clicked() {
                            save_tz_clicked = true;
                        }
                    });
                    variant_label(ui, "Contoh: Asia/Jakarta, Asia/Makassar, Asia/Jayapura. Pastikan jam PC juga sudah benar.", &p);
                });
                ui.add_space(12.0);
                // --- Saat komputer menyala ---
                card(ui, &p, p.surface, |ui| {
                    ui.set_width(ui.available_width());
                    section_title(ui, "Saat komputer menyala", &p);
                    ui.add_space(8.0);
                    if prominent_checkbox(
                        ui,
                        &mut self.autostart_draft,
                        "Jalankan otomatis saat PC dinyalakan",
                        &p,
                    )
                    .changed()
                    {
                        autostart_changed = true;
                    }
                    variant_label(
                        ui,
                        format!(
                            "Bila aktif, aplikasi terbuka setelah login ke desktop lalu siap membunyikan bel. File: {}",
                            crate::autostart::desktop_file(&crate::autostart::autostart_dir()).display()
                        ),
                        &p,
                    );
                    ui.add_space(10.0);
                    let mut sched_running = cfg.scheduler_running;
                    if prominent_checkbox(
                        ui,
                        &mut sched_running,
                        "Sistem bel berbunyi sesuai jadwal",
                        &p,
                    )
                    .changed()
                    {
                        scheduler_changed = Some(sched_running);
                    }
                    variant_label(
                        ui,
                        "Beda dengan autostart: ini hanya mengatur bel berbunyi atau tidak selama aplikasi jalan.",
                        &p,
                    );
                    if crate::autostart::status_is_enabled() {
                        ui.add_space(6.0);
                        pill(ui, "Autostart aktif", p.success_container, p.ok);
                    }
                });
                ui.add_space(12.0);
                // --- Perilaku Window ---
                card(ui, &p, p.surface, |ui| {
                    ui.set_width(ui.available_width());
                    section_title(ui, "Perilaku Window", &p);
                    ui.add_space(8.0);
                    let sebelum = self.perilaku_tutup_draft;
                    ui.radio_value(
                        &mut self.perilaku_tutup_draft,
                        0u8,
                        "Selalu tanya saat tombol tutup ditekan (bawaan)",
                    );
                    ui.radio_value(
                        &mut self.perilaku_tutup_draft,
                        1u8,
                        "Sembunyikan ke tray — aplikasi tetap jalan, bel tetap berbunyi",
                    );
                    ui.radio_value(
                        &mut self.perilaku_tutup_draft,
                        2u8,
                        "Tanya konfirmasi lalu keluar aplikasi",
                    );
                    if self.perilaku_tutup_draft != sebelum {
                        perilaku_changed = Some(self.perilaku_tutup_draft);
                    }
                    ui.add_space(6.0);
                    variant_label(
                        ui,
                        "Berlaku untuk tombol X window. Keluar dari menu tray selalu memakai dialog konfirmasi tersendiri.",
                        &p,
                    );
                });
            });
            if !dua_kolom {
                // Jendela sempit: paksa kolom kedua turun ke baris baru.
                ui.end_row();
            }
            ui.vertical(|ui| {
                ui.set_width(col_w);
                // --- Suara ---
                card(ui, &p, p.surface, |ui| {
                    ui.set_width(ui.available_width());
                    section_title(ui, "Suara", &p);
                    ui.add_space(10.0);
                    variant_label(ui, "Perangkat keluaran", &p);
                    ui.label(
                        egui::RichText::new("Speaker bawaan komputer (default sistem)").color(p.on_surface),
                    );
                    variant_label(
                        ui,
                        "Pemilihan perangkat belum tersedia — suara mengikuti perangkat default sistem.",
                        &p,
                    );
                    ui.add_space(10.0);
                    variant_label(ui, "Nada bawaan", &p);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.manual_audio_draft)
                            .hint_text(" kosong = bel default")
                            .text_color(p.on_surface)
                            .margin(egui::Margin::symmetric(12.0, 10.0))
                            .desired_width(ui.available_width()),
                    );
                    ui.add_space(8.0);
                    self.volume_slider(ui);
                    ui.add_space(10.0);
                    // Wrapped: tiga tombol muat turun baris di kolom sempit.
                    ui.horizontal_wrapped(|ui| {
                        if tonal_button(ui, "Pilih…", &p).clicked() {
                            pick_tone = true;
                        }
                        if tonal_button(ui, "Tes speaker", &p).clicked() {
                            test_speaker_clicked = true;
                        }
                        if primary_button(ui, "Simpan Nada Bawaan", &p).clicked() {
                            save_tone_clicked = true;
                        }
                    });
                    ui.add_space(6.0);
                    variant_label(
                        ui,
                        format!(
                            "Bel default: {}",
                            self.state
                                .paths
                                .find_default_bell()
                                .map(|x| x.display().to_string())
                                .unwrap_or_else(|| "tidak ditemukan".into())
                        ),
                        &p,
                    );
                    ui.add_space(10.0);
                    // --- Nada bel pulang (dipakai tombol Bel Pulang) ---
                    variant_label(ui, "Nada Bel Pulang", &p);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.pulang_audio_draft)
                            .hint_text(" kosong = ikut nada bawaan")
                            .text_color(p.on_surface)
                            .margin(egui::Margin::symmetric(12.0, 10.0))
                            .desired_width(ui.available_width()),
                    );
                    ui.add_space(8.0);
                    // Wrapped: tiga tombol berlabel panjang tidak boleh
                    // melebar melewati batas kartu.
                    ui.horizontal_wrapped(|ui| {
                        if tonal_button(ui, "Pilih…", &p).clicked() {
                            pick_pulang = true;
                        }
                        if tonal_button(ui, "Tes", &p).clicked() {
                            test_pulang = true;
                        }
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if primary_button(ui, "Simpan Nada Bel Pulang", &p).clicked() {
                                    save_pulang = true;
                                }
                            },
                        );
                    });
                    variant_label(
                        ui,
                        "Dipakai tombol Bel Pulang di halaman Schedules.",
                        &p,
                    );
                });
                ui.add_space(12.0);
                // --- Web dashboard ---
                card(ui, &p, p.surface, |ui| {
                    ui.set_width(ui.available_width());
                    section_title(ui, "Dashboard web", &p);
                    ui.add_space(6.0);
                    if prominent_checkbox(
                        ui,
                        &mut self.web_draft,
                        egui::RichText::new(format!(
                            "Aktifkan web dashboard (port {})",
                            self.state.config().web_port
                        )),
                        &p,
                    )
                    .changed()
                    {
                        let v = self.web_draft;
                        self.state.config.update(|c| c.web_enabled = v);
                        #[cfg(feature = "web")]
                        {
                            if v {
                                crate::web::spawn_web_server(self.state.clone());
                                self.say("Web dashboard diaktifkan — lihat status di bawah.", false);
                            } else {
                                crate::web::stop_web_server(&self.state);
                                self.say("Web dashboard dimatikan.", false);
                            }
                        }
                        #[cfg(not(feature = "web"))]
                        self.say("Build ini tidak menyertakan fitur web.", true);
                    }
                    // Status nyata server (bukan hanya config): URL bila
                    // jalan, pesan bind bila gagal — jadi kesalahan port
                    // terlihat langsung, bukan hanya di log terminal.
                    match self.state.web.status() {
                        WebStatus::Running => {
                            // Wajib wrapped: baris berisi dua URL lengkap
                            // (localhost + IP lokal) yang gabungannya jauh
                            // lebih lebar dari kolom — `ui.horizontal` biasa
                            // melar min_rect anak dan melebarkan max_rect
                            // halaman, sehingga semua kartu setelahnya
                            // ikut meluber ke luar jendela.
                            ui.horizontal_wrapped(|ui| {
                                variant_label(ui, "Berjalan — alamat:", &p);
                                ui.hyperlink(format!(
                                    "http://localhost:{}",
                                    self.state.config().web_port
                                ));
                                variant_label(ui, "· dari perangkat lain:", &p);
                                ui.hyperlink(format!(
                                    "http://{}:{}",
                                    self.state.local_ip(),
                                    self.state.config().web_port
                                ));
                            });
                        }
                        WebStatus::Error(e) => {
                            variant_label(ui, format!("Gagal menjalankan: {e}"), &p);
                        }
                        WebStatus::Stopped => {
                            if cfg.web_enabled {
                                variant_label(ui, "Menyalakan server…", &p);
                            } else {
                                variant_label(
                                    ui,
                                    "Server mati — aktifkan centang di atas (tanpa restart).",
                                    &p,
                                );
                            }
                        }
                    }
                });
            });
        });
        if let Some(new_theme) = theme_choice {
            self.state.config.update(|c| c.theme = new_theme.clone());
            let scale = self.state.config().ui_scale;
            self.palette = theme::apply(ui.ctx(), &new_theme, scale);
        }
        if save_tz_clicked {
            if self.timezone_draft.trim().parse::<chrono_tz::Tz>().is_ok() {
                let tz = self.timezone_draft.trim().to_string();
                self.state.config.update(|c| c.timezone = tz);
                self.say("Zona waktu disimpan.", false);
            } else {
                self.say(format!("Zona waktu '{}' tidak dikenal. Contoh valid: Asia/Jakarta, Asia/Makassar, Asia/Jayapura.", self.timezone_draft), true);
            }
        }
        if test_speaker_clicked {
            self.state.ring_manual("Test Audio (Pengaturan)", None);
            self.say(
                "Tes speaker dibunyikan — cek volume & perangkat keluaran.",
                false,
            );
        }
        if pick_tone {
            if let Some(path) = rfd::FileDialog::new()
                .set_title("Pilih Nada Bawaan")
                .set_directory(self.state.paths.user_audio_dir())
                .add_filter("Audio", &["mp3", "wav", "ogg"])
                .pick_file()
            {
                // Pilihan langsung disimpan (bukan cuma draf) supaya
                // tidak ada langkah tersembunyi: begitu file dipilih,
                // Tes speaker sudah memakainya.
                let path = path.to_string_lossy().into_owned();
                self.manual_audio_draft = path.clone();
                self.state.config.update(|c| c.manual_bell_audio = path);
                self.say(
                    "Nada bawaan disimpan — tekan Tes speaker untuk mendengarkannya.",
                    false,
                );
            }
        }
        if save_tone_clicked {
            let v = self.manual_audio_draft.clone();
            self.state.config.update(|c| c.manual_bell_audio = v);
            self.say("Nada bawaan disimpan.", false);
        }
        if pick_pulang {
            if let Some(path) = rfd::FileDialog::new()
                .set_title("Pilih Nada Bel Pulang")
                .set_directory(self.state.paths.user_audio_dir())
                .add_filter("Audio", &["mp3", "wav", "ogg"])
                .pick_file()
            {
                self.pulang_audio_draft = path.to_string_lossy().into_owned();
            }
        }
        if test_pulang {
            let audio = none_if_empty(self.pulang_audio_draft.clone());
            self.state
                .ring_manual("Tes Nada Bel Pulang", audio.as_deref());
            self.say("Nada bel pulang diputar.", false);
        }
        if save_pulang {
            let v = self.pulang_audio_draft.trim().to_string();
            self.state.config.update(|c| c.pulang_audio = v);
            self.say("Nada Bel Pulang disimpan.", false);
        }
        if autostart_changed {
            let v = self.autostart_draft;
            self.apply_autostart(v);
        }
        if let Some(idx) = perilaku_changed {
            self.set_perilaku_tutup(perilaku_dari_index(idx));
            self.say(
                match idx {
                    1 => "Tombol tutup sekarang menyembunyikan ke tray.",
                    2 => "Tombol tutup sekarang menanyakan konfirmasi keluar.",
                    _ => "Tombol tutup sekarang selalu menanyakan pilihan.",
                },
                false,
            );
        }
        if let Some(v) = scheduler_changed {
            self.state.config.update(|c| c.scheduler_running = v);
            self.say(
                if v {
                    "Sistem bel dimulai — bel akan berbunyi sesuai jadwal."
                } else {
                    "Sistem bel diberhentikan — bel tidak akan berbunyi."
                },
                false,
            );
        }
        ui.add_space(12.0);

        // --- Data dan hari libur (selebar penuh di bawah kolom) ---
        card(ui, &p, p.surface, |ui| {
            ui.set_width(ui.available_width());
            section_title(ui, "Data dan hari libur", &p);
            ui.add_space(6.0);
            variant_label(
                ui,
                "Sinkron kalender libur (.ics): tanggal libur/merah otomatis dilewati — bel jadwal tidak berbunyi.",
                &p,
            );
            ui.add_space(6.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.holiday_ics_draft)
                    .hint_text(" https://… alamat kalender .ics")
                    .text_color(p.on_surface)
                    .margin(egui::Margin::symmetric(12.0, 10.0))
                    .desired_width(ui.available_width()),
            );
            ui.add_space(8.0);
            // Wrapped: tiga tombol berlabel panjang muat di kolom sempit.
            ui.horizontal_wrapped(|ui| {
                if primary_button(ui, "Sinkron Sekarang", &p).clicked() {
                    holiday_sync_clicked = true;
                }
                if tonal_button(ui, "Isi Contoh Libur Indonesia", &p).clicked() {
                    holiday_example_clicked = true;
                }
                let clear_label = if self.holiday_clear_armed {
                    "Yakin hapus?"
                } else {
                    "Hapus Data Libur"
                };
                if tonal_button(ui, clear_label, &p).clicked() {
                    holiday_clear_clicked = true;
                }
            });
            ui.add_space(6.0);
            variant_label(ui, self.holiday_summary.clone(), &p);
            variant_label(
                ui,
                "Klik 'Isi Contoh' untuk memakai kalender libur Indonesia bawaan, atau tempel alamat ICS dari kalender berbagi (Google Calendar → Pengaturan kalender → Integrasikan kalender).",
                &p,
            );
            ui.add_space(8.0);
            if primary_button(ui, "Cadangkan jadwal", &p).clicked() {
                backup_clicked = true;
            }
            variant_label(ui, "Pulihkan cadangan dari aplikasi belum tersedia.", &p);
            ui.add_space(8.0);
            variant_label(
                ui,
                format!("Database: {}", self.state.db.file().display()),
                &p,
            );
            variant_label(
                ui,
                format!("Config: {}", self.state.config.file().display()),
                &p,
            );
        });
        if backup_clicked {
            match self.state.db.backup_to(&self.state.paths.backup_dir()) {
                Ok(path) => self.say(format!("Backup dibuat: {}", path.display()), false),
                Err(e) => self.say(format!("Backup gagal: {e:#}"), true),
            }
        }
        if holiday_sync_clicked {
            let url = self.holiday_ics_draft.trim().to_string();
            if url.is_empty() {
                self.say("Isi dulu alamat kalender .ics.", true);
            } else if !url.starts_with("http://") && !url.starts_with("https://") {
                self.say("Alamat harus diawali http:// atau https://.", true);
            } else if self.holiday_sync_rx.is_some() {
                self.say("Sinkron masih berjalan — tunggu sebentar.", true);
            } else {
                self.state
                    .config
                    .update(|c| c.holiday_ics_url = url.clone());
                let (tx, rx) = std::sync::mpsc::channel();
                self.holiday_sync_rx = Some(rx);
                std::thread::spawn(move || {
                    let result = crate::holiday::fetch(&url).map(|rows| {
                        rows.into_iter()
                            .map(|h| (h.date, h.name))
                            .collect::<Vec<_>>()
                    });
                    let _ = tx.send(result);
                });
                self.say("Mengunduh kalender libur…", false);
            }
        }
        if holiday_example_clicked {
            self.holiday_ics_draft = crate::holiday::EXAMPLE_ICS_URL.to_string();
            self.say(
                "Contoh alamat libur Indonesia diisi — klik Sinkron Sekarang.",
                false,
            );
        }
        if holiday_clear_clicked {
            if self.holiday_clear_armed {
                match self.state.db.clear_holidays() {
                    Ok(_) => {
                        self.holiday_clear_armed = false;
                        self.reload_holiday_summary();
                        self.say("Data libur dihapus.", false);
                    }
                    Err(e) => self.say(format!("Gagal menghapus data libur: {e:#}"), true),
                }
            } else {
                self.holiday_clear_armed = true;
                self.say(
                    "Klik 'Yakin hapus?' lagi untuk menghapus semua data libur.",
                    true,
                );
            }
        }
        ui.add_space(12.0);

        // --- Waktu Adzan & Qiroah ---
        // Status hari ini dihitung dulu (butuh config + db, di luar
        // closure kartu agar tidak meminjam self dua kali).
        let cfg_ad = self.state.config();
        let today_ad = chrono::Local::now()
            .with_timezone(&cfg_ad.tz_or_utc())
            .date_naive();
        let mut status_text = if !cfg_ad.adzan_enabled && !cfg_ad.adzan_qiroah_enabled {
            "Fitur nonaktif — nyalakan centang bel qiroah dan/atau bel adzan.".to_string()
        } else {
            let jenis = match (cfg_ad.adzan_qiroah_enabled, cfg_ad.adzan_enabled) {
                (true, true) => "qiroah + adzan",
                (true, false) => "qiroah saja",
                (false, true) => "adzan saja",
                (false, false) => "",
            };
            match self.state.db.adzan_day(&cfg_ad.adzan_city, today_ad) {
                Ok(Some(d)) => {
                    let qiroah_part = if cfg_ad.adzan_qiroah_enabled {
                        format!(" — qiroah {} menit sebelumnya", cfg_ad.adzan_qiroah_minutes)
                    } else {
                        String::new()
                    };
                    format!(
                        "Hari ini {today_ad} ({}, {jenis}): Subuh {} · Dzuhur {} · Ashar {} · Maghrib {} · Isya {}{qiroah_part}",
                        cfg_ad.adzan_city, d.subuh, d.dzuhur, d.ashar, d.maghrib, d.isya
                    )
                }
                Ok(None) => format!(
                    "Jadwal sholat {} hari ini belum ada — klik Sinkron Sekarang (butuh internet).",
                    cfg_ad.adzan_city
                ),
                Err(e) => format!("Gagal membaca jadwal sholat: {e:#}"),
            }
        };
        if let Some(e) = self.state.adzan_error() {
            status_text.push_str(&format!(" · Sinkron terakhir gagal: {e}"));
        }
        self.adzan_status = status_text;

        let mut adzan_sync_now = false;
        card(ui, &p, p.surface, |ui| {
            ui.set_width(ui.available_width());
            section_title(ui, "Waktu Adzan & Qiroah", &p);
            ui.add_space(6.0);
            variant_label(
                ui,
                "Bel qiroah (mengaji sebelum adzan) + bel tepat saat adzan, otomatis mengikuti jadwal sholat kota pilihan. Butuh internet untuk sinkron; sesudahnya jadwal tersimpan lokal dan diperbarui tiap hari.",
                &p,
            );
            ui.add_space(8.0);
            // Dua centang terpisah: bel adzan dan bel qiroah bisa
            // dinyalakan sendiri-sendiri.
            if prominent_checkbox(
                ui,
                &mut self.adzan_draft,
                "Bel adzan — bunyi tepat saat masuk waktu sholat",
                &p,
            )
            .changed()
            {
                let v = self.adzan_draft;
                self.state.config.update(|c| c.adzan_enabled = v);
                if v {
                    adzan_sync_now = true;
                    self.say("Bel adzan aktif — menyinkronkan jadwal sholat…", false);
                } else {
                    self.adzan_remove_rows("adzan", "adzan");
                }
            }
            if prominent_checkbox(
                ui,
                &mut self.qiroah_draft,
                "Bel qiroah — mengaji beberapa menit sebelum adzan",
                &p,
            )
            .changed()
            {
                let v = self.qiroah_draft;
                self.state.config.update(|c| c.adzan_qiroah_enabled = v);
                if v {
                    adzan_sync_now = true;
                    self.say("Bel qiroah aktif — menyinkronkan jadwal sholat…", false);
                } else {
                    self.adzan_remove_rows("qiroah", "qiroah");
                }
            }
            if self.adzan_draft || self.qiroah_draft {
                ui.add_space(6.0);
                // Pilih kota: daftar `adzan::CITIES` — kota bebas tidak
                // ada di daftar, jadi sediakan form isian di bawahnya.
                // Bentuk form mengikuti "Data dan hari libur": label di
                // baris sendiri, lalu **field selebar penuh kartu**,
                // lalu tombol di baris berikutnya.
                let kota_now = self.state.config().adzan_city;
                let mut city = kota_now.clone();
                variant_label(ui, "Kota jadwal sholat:", &p);
                egui::ComboBox::from_id_salt("adzan_city")
                    .selected_text(kota_now.clone())
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        // Kota bebas tetap tercantum (bercentang)
                        // supaya pilihan yang terpakai jelas.
                        if !crate::adzan::CITIES.contains(&kota_now.as_str()) {
                            ui.selectable_value(&mut city, kota_now.clone(), kota_now.clone());
                        }
                        for c in crate::adzan::CITIES {
                            ui.selectable_value(&mut city, c.to_string(), *c);
                        }
                    });
                if city != kota_now {
                    self.terapkan_kota(city.clone(), city);
                    adzan_sync_now = true;
                    self.say("Kota diganti — menyinkronkan jadwal sholat…", false);
                }

                // --- Form kota bebas (di luar daftar) ---
                ui.add_space(8.0);
                variant_label(
                    ui,
                    "Kota tidak ada di daftar? Ketik namanya, lalu pilih saran lokasi yang muncul di bawah.",
                    &p,
                );
                ui.add_space(4.0);
                // Selebar penuh + margin teks sama seperti field alamat
                // kalender .ics di kartu Data dan hari libur.
                ui.add(
                    egui::TextEdit::singleline(&mut self.kota.draft)
                        .hint_text(" contoh: Nganjuk")
                        .text_color(p.on_surface)
                        .margin(egui::Margin::symmetric(12.0, 10.0))
                        .desired_width(ui.available_width()),
                );
                ui.add_space(8.0);
                let mut pakai_ketik = false;
                ui.horizontal_wrapped(|ui| {
                    if primary_button(ui, "Gunakan kota ini", &p).clicked() {
                        pakai_ketik = true;
                    }
                });
                if pakai_ketik {
                    let t = self.kota.draft.trim().to_string();
                    if t.chars().count() < 3 {
                        self.say("Nama kota minimal 3 huruf.", true);
                    } else if t == kota_now {
                        self.say("Kota itu sudah dipakai.", false);
                    } else {
                        self.terapkan_kota(t.clone(), t);
                        adzan_sync_now = true;
                        self.say("Kota diterapkan — menyinkronkan jadwal sholat…", false);
                    }
                }
                let draft = self.kota.draft.trim().to_string();
                if !self.kota.hasil.is_empty() {
                    ui.add_space(4.0);
                    variant_label(ui, "Pilih lokasi yang benar:", &p);
                    let mut pilih: Option<crate::adzan::CitySuggest> = None;
                    for s in self.kota.hasil.clone() {
                        if ui.selectable_label(false, &s.display).clicked() {
                            pilih = Some(s);
                        }
                    }
                    if let Some(s) = pilih {
                        self.terapkan_kota(s.name.clone(), s.display.clone());
                        adzan_sync_now = true;
                        self.say(
                            format!("Kota {} dipakai — menyinkronkan jadwal sholat…", s.name),
                            false,
                        );
                    }
                } else if let Some(e) = self.kota.error.clone() {
                    ui.add_space(4.0);
                    variant_label(
                        ui,
                        format!(
                            "Saran lokasi tidak tersedia ({e}) — kota tetap bisa dipakai asal ejaannya benar."
                        ),
                        &p,
                    );
                } else if draft.chars().count() >= 3 {
                    ui.add_space(4.0);
                    let pesan = if self.kota.rx.is_some() || self.kota.due.is_some() {
                        "Mencari saran lokasi…"
                    } else {
                        "Tidak ada saran — kota tetap bisa dipakai, pastikan ejaan sama seperti di peta."
                    };
                    variant_label(ui, pesan, &p);
                }
                // Alamat lengkap hasil pilihan Nominatim (bila berbeda
                // dari nama kota yang dikirim ke API).
                let kota_akhir = self.state.config().adzan_city;
                let label_akhir = self.state.config().adzan_city_label;
                if label_akhir != kota_akhir {
                    ui.add_space(4.0);
                    variant_label(ui, format!("Kota terpakai: {label_akhir}"), &p);
                }
                ui.add_space(6.0);
                // Jeda qiroah hanya relevan bila bel qiroah menyala.
                if self.qiroah_draft {
                    // Wrapped: label panjang + slider turun baris bila
                    // kolomnya sempit (dua kolom Pengaturan).
                    ui.horizontal_wrapped(|ui| {
                        variant_label(ui, "Jeda qiroah sebelum adzan:", &p);
                        let r = add_slider(ui, |ui| {
                            ui.add(
                                egui::Slider::new(&mut self.adzan_qiroah_draft, 1..=60)
                                    .suffix(" menit"),
                            )
                        });
                        if r.changed() {
                            let v = self.adzan_qiroah_draft;
                            self.state.config.update(|c| c.adzan_qiroah_minutes = v);
                        }
                    });
                }
                ui.add_space(6.0);
                variant_label(ui, self.adzan_status.clone(), &p);
                ui.add_space(6.0);
                // Wrapped: catatan panjang + tombol tidak boleh melebar
                // melewati batas kartu (akan melebarkan max_rect halaman).
                ui.horizontal_wrapped(|ui| {
                    if primary_button(ui, "Sinkron Sekarang", &p).clicked() {
                        adzan_sync_now = true;
                    }
                    variant_label(
                        ui,
                        "Baris Qiroah/Adzan muncul di halaman Schedules — pilih audionya per baris seperti jadwal biasa.",
                        &p,
                    );
                });
            }
        });
        if adzan_sync_now {
            if self
                .state
                .adzan_sync_running
                .load(std::sync::atomic::Ordering::SeqCst)
            {
                self.say(
                    "Sinkron jadwal sholat masih berjalan — tunggu sebentar.",
                    false,
                );
            } else {
                let city = self.state.config().adzan_city.clone();
                crate::adzan::spawn_sync(self.state.clone(), city);
                self.say("Mengunduh jadwal sholat (butuh internet)…", false);
            }
        }
        ui.add_space(12.0);

        // Semua pengaturan di halaman ini tersimpan otomatis saat
        // diubah — tidak ada tombol simpan (nama sekolah pun sudah
        // dihapus dari config karena tidak terpakai).
        variant_label(
            ui,
            "Semua pengaturan di halaman ini langsung tersimpan saat diubah.",
            &p,
        );
        ui.add_space(6.0);
        variant_label(
            ui,
            "Pintasan keyboard, penyebab bel gagal, dan donasi ada di tab Help.",
            &p,
        );
        ui.add_space(12.0);
    }

    /// Hapus baris jadwal setelah salah satu centang adzan/qiroah
    /// dimatikan: hanya jenis itu, atau semua bila kedua centang mati.
    fn adzan_remove_rows(&mut self, prefix: &str, label: &str) {
        let both_off = {
            let c = self.state.config();
            !c.adzan_enabled && !c.adzan_qiroah_enabled
        };
        let res = if both_off {
            self.state.db.delete_adzan_schedules()
        } else {
            self.state.db.delete_adzan_schedules_kind(prefix)
        };
        match res {
            Ok(n) => {
                self.state
                    .schedules_rev
                    .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if both_off {
                    self.say(
                        format!("Fitur adzan dimatikan — {n} baris qiroah/adzan dihapus."),
                        false,
                    );
                } else {
                    self.say(format!("Bel {label} dimatikan — {n} baris dihapus."), false);
                }
            }
            Err(e) => self.say(format!("Gagal menghapus baris adzan: {e:#}"), true),
        }
    }

    /// Isi kolom kiri Bantuan: kartu Bantuan, Pembaruan, dan Dukung
    /// Pengembangan. Pada layout lebar method ini digambar di dalam
    /// ScrollArea tersendiri; pada layar sempit ikut halaman penuh.
    fn ui_bantuan_kiri(&mut self, ui: &mut egui::Ui, p: &Palette) {
        card(ui, p, p.surface, |ui| {
            ui.set_width(ui.available_width());
            section_title(ui, "Bantuan", p);
            ui.add_space(10.0);
            shortcut_row(ui, "Esc", "Hentikan bunyi", p);
            ui.add_space(8.0);
            shortcut_row(ui, "Ctrl+S", "Simpan jam (di window form)", p);
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new("Bel tidak berbunyi?")
                    .strong()
                    .color(p.on_surface),
            );
            ui.label(
                egui::RichText::new(
                    "• Periksa volume dan pilihan speaker di seksi Suara, lalu tekan Tes speaker.",
                )
                .color(p.on_surface),
            );
            ui.label(
                egui::RichText::new(
                    "• Pastikan hari ini bukan hari libur dan profil yang aktif sudah benar.",
                )
                .color(p.on_surface),
            );
            ui.label(
                egui::RichText::new("• Pastikan komputer menyala dan tidak dalam mode tidur.")
                    .color(p.on_surface),
            );
            ui.label(
                egui::RichText::new("• Tab History menunjukkan penyebab bel gagal.")
                    .color(p.on_surface),
            );
            if tonal_button(ui, "Buka History", p).clicked() {
                self.tab = Tab::Riwayat;
                self.reload_history();
            }
            ui.add_space(10.0);
            ui.separator();
            ui.label(egui::RichText::new("Ravaa Bell, oleh Ravaa Creative").color(p.on_surface));
            variant_label(
                ui,
                format!(
                    "Aplikasi bel sekolah otomatis · versi {}",
                    env!("CARGO_PKG_VERSION")
                ),
                p,
            );
        });
        ui.add_space(12.0);

        // --- Pembaruan dari GitHub Releases ---
        card(ui, p, p.surface, |ui| {
            ui.set_width(ui.available_width());
            section_title(ui, "Pembaruan", p);
            ui.add_space(6.0);
            // Info versi baru selalu tampil di atas tombol bila
            // rilis terbaru lebih baru dari binary yang jalan.
            if let Some(rilis) = &self.update_rilis {
                if crate::update::versi_lebih_baru(&rilis.version, env!("CARGO_PKG_VERSION")) {
                    ui.label(
                        egui::RichText::new(format!("Versi baru v{} tersedia.", rilis.version))
                            .strong()
                            .color(p.accent),
                    );
                    ui.add_space(4.0);
                }
            }
            ui.horizontal_wrapped(|ui| {
                let sedang = self.update_sedang_cek || self.update_sedang_pasang;
                let ada_baru = self.update_rilis.as_ref().is_some_and(|r| {
                    crate::update::versi_lebih_baru(&r.version, env!("CARGO_PKG_VERSION"))
                });
                let label_tombol = if self.update_sedang_cek {
                    "Memeriksa…"
                } else if self.update_sedang_pasang {
                    "Mengunduh…"
                } else if ada_baru {
                    "Pasang Pembaruan"
                } else {
                    "Periksa Pembaruan"
                };
                // Satu tombol nyata saja. Status selalu tepat
                // di sampingnya, sesuai permintaan UI.
                let pressed = if sedang {
                    let _ = ui.add_enabled(
                        false,
                        egui::Button::new(label_tombol)
                            .fill(p.surface_high)
                            .rounding(egui::Rounding::same(10.0))
                            .min_size(egui::vec2(0.0, 40.0)),
                    );
                    false
                } else if ada_baru {
                    primary_button(ui, label_tombol, p).clicked()
                } else {
                    tonal_button(ui, label_tombol, p).clicked()
                };
                if self.update_pesan.is_empty() {
                    variant_label(ui, "Belum diperiksa.", p);
                } else {
                    variant_label(ui, self.update_pesan.clone(), p);
                }
                if pressed {
                    if ada_baru {
                        self.mulai_pasang_update();
                    } else {
                        self.mulai_cek_update();
                    }
                }
            });
            if let Some(rilis) = &self.update_rilis {
                ui.add_space(4.0);
                variant_label(
                    ui,
                    format!(
                        "Versi berjalan v{} · rilis terbaru v{}",
                        env!("CARGO_PKG_VERSION"),
                        rilis.version
                    ),
                    p,
                );
            }
        });
        ui.add_space(12.0);

        // --- Dukung pengembangan (donasi) — QRIS ada di kolom
        //     kanan, jadi tanpa tombol/jendela.
        card(ui, p, p.surface, |ui| {
            ui.set_width(ui.available_width());
            section_title(ui, "Dukung Pengembangan", p);
            ui.add_space(6.0);
            variant_label(
                        ui,
                        "Ravaa Bell gratis selamanya. Kalau aplikasi ini membantu sekolah Anda, traktir kopi untuk tim Ravaa Creative — scan QRIS di sebelah kanan.",
                        p,
                    );
            ui.add_space(6.0);
            variant_label(
                ui,
                "Donasi dipakai untuk pemeliharaan, perbaikan bug, dan fitur baru.",
                p,
            );
        });
    }

    // -- Bantuan ------------------------------------------------------------
    /// Halaman Help — pada layout lebar, dua kolom: kiri (± 2/3 lebar)
    /// menggulir sendiri dan berisi kartu Bantuan, Pembaruan, lalu
    /// Dukung Pengembangan; kanan (1/3) adalah panel QRIS sticky di
    /// luar area gulir sehingga tetap terlihat saat kolom kiri
    /// digulir. Di layar sempit kolom kanan turun ke bawah dan
    /// seluruh halaman menggulir bersama (masing-masing selebar penuh).
    fn ui_bantuan(&mut self, ui: &mut egui::Ui) {
        if !self.update_cek_pernah {
            self.mulai_cek_update();
        }
        let p = self.palette;
        let avail = ui.available_width();
        let (left_w, right_w) = if avail >= 760.0 {
            let right = (avail / 3.0).max(240.0);
            (avail - right - 12.0, right)
        } else {
            (avail, avail)
        };

        let lebar_dua_kolom = avail >= 760.0;
        if lebar_dua_kolom {
            // Dua sel eksplisit setinggi area konten. Kolom kiri
            // adalah satu-satunya ScrollArea; QRIS berada di luar
            // area gulir sehingga tetap pada posisinya (sticky).
            // `horizontal_wrapped` tidak dipakai di sini karena tinggi
            // selnya tidak stabil pada frame pertama.
            let tinggi = ui.available_height();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.allocate_ui_with_layout(
                    egui::vec2(left_w, tinggi),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_min_width(left_w);
                        ui.set_max_width(left_w);
                        ui.set_min_height(tinggi);
                        ui.set_max_height(tinggi);
                        egui::ScrollArea::vertical()
                            .id_salt("bantuan-kiri")
                            .auto_shrink([false, false])
                            .max_height(tinggi)
                            .show(ui, |ui| {
                                ui.set_width(left_w);
                                self.ui_bantuan_kiri(ui, &p);
                            });
                    },
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(right_w, tinggi),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_min_width(right_w);
                        ui.set_max_width(right_w);
                        ui.set_min_height(tinggi);
                        ui.set_max_height(tinggi);
                        self.ui_qris(ui, &p);
                    },
                );
            });
        } else {
            // Layar sempit: satu guliran halaman penuh; QRIS turun
            // ke bawah dan ikut tergulir secara wajar.
            egui::ScrollArea::vertical()
                .id_salt("bantuan-penuh")
                .auto_shrink([false, false])
                .max_height(ui.available_height())
                .show(ui, |ui| {
                    ui.set_width(left_w);
                    self.ui_bantuan_kiri(ui, &p);
                    ui.add_space(12.0);
                    ui.set_width(right_w);
                    self.ui_qris(ui, &p);
                });
        }
        ui.add_space(12.0);
    }

    /// Kartu QRIS. Pada layout lebar kartu ini berada di luar
    /// ScrollArea kolom kiri, jadi posisinya sticky; pada layar
    /// sempit kartu ini ikut tergulir setelah kolom kiri.
    fn ui_qris(&mut self, ui: &mut egui::Ui, p: &Palette) {
        card(ui, p, p.surface, |ui| {
            ui.set_width(ui.available_width());
            section_title(ui, "Traktir Kopi — QRIS", p);
            ui.add_space(6.0);
            // Gambar didekode sekali ke tekstur (egui 0.29 tidak
            // punya decoder bawaan), lalu disimpan di cache.
            if self.qris_texture.is_none() {
                let ctx = ui.ctx().clone();
                self.qris_texture = Some(load_qris_texture(&ctx));
            }
            if let Some(tex) = &self.qris_texture {
                let size = tex.size_vec2();
                let scale = (ui.available_width() / size.x).min(480.0 / size.y);
                let dim = size * scale;
                ui.horizontal(|ui| {
                    ui.add_space(((ui.available_width() - dim.x) / 2.0).max(0.0));
                    ui.add(egui::Image::new(egui::load::SizedTexture::new(
                        tex.id(),
                        dim,
                    )));
                });
            }
            ui.add_space(6.0);
            variant_label(ui, "Scan untuk donasi ke Ravaa Creative — terima kasih!", p);
        });
    }
}

/// Potong teks melebihi `max_chars` dengan elipsis agar sel tabel
/// tidak melebar melewati lebar kolomnya (nama profil panjang).
fn ellipsize(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        s.chars()
            .take(max_chars.saturating_sub(1))
            .collect::<String>()
            + "…"
    }
}

/// Sel teks rata tengah horizontal (nomor/mulai/menit/selesai jadwal,
/// nomor profil) selebar tetap, teks digambar di tengah rect-nya.
fn centered_text_cell(ui: &mut egui::Ui, w: f32, text: &str, color: egui::Color32, bold: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 38.0), egui::Sense::hover());
    let font = if bold {
        egui::FontId::new(16.0, egui::FontFamily::Name("OpenSans-Bold".into()))
    } else {
        egui::FontId::new(16.0, egui::FontFamily::Proportional)
    };
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        font,
        color,
    );
}

/// Header tabel yang bisa diklik untuk sorting (Nama/Mulai),
/// teks rata tengah dengan penanda arah aktif.
fn table_header_sort(ui: &mut egui::Ui, text: &str, w: f32, p: &Palette) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 24.0), egui::Sense::click());
    let painter = ui.painter();
    if resp.hovered() {
        painter.rect_filled(rect, egui::Rounding::same(6.0), p.surface_high);
    }
    let fg = if resp.hovered() {
        p.accent
    } else {
        p.on_variant
    };
    let (label, dir) = if let Some(s) = text.strip_suffix(" (^)") {
        (s, Some(false))
    } else if let Some(s) = text.strip_suffix(" (v)") {
        (s, Some(true))
    } else if let Some(s) = text.strip_suffix(" (A-Z)") {
        (s, Some(false))
    } else if let Some(s) = text.strip_suffix(" (Z-A)") {
        (s, Some(true))
    } else {
        (text, None)
    };
    let font = egui::FontId::new(14.0, egui::FontFamily::Proportional);
    if let Some(desc) = dir {
        let galley = ui.fonts(|f| f.layout_no_wrap(label.to_owned(), font.clone(), fg));
        let gap = 6.0;
        let tri_w = 8.0;
        let total_w = galley.size().x + gap + tri_w;
        let start_x = rect.center().x - total_w * 0.5;
        painter.galley(
            egui::pos2(start_x, rect.center().y - galley.size().y * 0.5),
            galley,
            fg,
        );
        let cx = start_x + total_w - tri_w * 0.5;
        let cy = rect.center().y;
        let pts = if desc {
            vec![
                egui::pos2(cx - 4.0, cy - 2.5),
                egui::pos2(cx + 4.0, cy - 2.5),
                egui::pos2(cx, cy + 3.0),
            ]
        } else {
            vec![
                egui::pos2(cx - 4.0, cy + 2.5),
                egui::pos2(cx + 4.0, cy + 2.5),
                egui::pos2(cx, cy - 3.0),
            ]
        };
        painter.add(egui::Shape::convex_polygon(pts, fg, egui::Stroke::NONE));
    } else {
        painter.text(rect.center(), egui::Align2::CENTER_CENTER, label, font, fg);
    }
    resp
}

/// Sel tabel selebar tetap (header Jadwal).
fn table_header(ui: &mut egui::Ui, text: &str, w: f32, p: &Palette) {
    ui.allocate_ui_with_layout(
        egui::vec2(w, 24.0),
        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
        |ui| {
            ui.set_min_width(w);
            ui.set_min_height(24.0);
            variant_label(ui, text, p);
        },
    );
}

/// Sel tabel selebar tetap tinggi baris (isi label/tombol Jadwal).
fn table_cell(ui: &mut egui::Ui, w: f32, add: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(w, 38.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(w);
            ui.set_min_height(38.0);
            add(ui);
        },
    );
}

/// Garis pemisah vertikal antar-kolom tabel Jadwal pada celah
/// spacing 8px di antara sel (lebar terakhir = kolom Suara/Hapus,
/// tanpa garis sesudahnya).
fn draw_column_separators(
    painter: &egui::Painter,
    row_rect: egui::Rect,
    widths: &[f32],
    col: egui::Color32,
) {
    let stroke = egui::Stroke::new(1.0_f32, col);
    let mut x = row_rect.left();
    for w in widths {
        x += w + 4.0;
        painter.line_segment(
            [
                egui::pos2(x, row_rect.top() + 2.0),
                egui::pos2(x, row_rect.bottom() - 2.0),
            ],
            stroke,
        );
        x += 4.0;
    }
}

/// Warna latar baris jadwal yang akan berbunyi berikutnya: token
/// `amber` dibuat transparan agar menyatu dengan latar kartu — di
/// tema gelap jadi cokelat keemasan, di tema terang jadi peach.
/// Tetap memakai token palet (bukan warna langsung).
fn next_row_fill(p: &Palette) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(p.amber.r(), p.amber.g(), p.amber.b(), 46)
}

/// Satu baris tabel Jadwal ala `QTableView` v1: sel teks biasa
/// (bukan field inline — pengeditan lewat window form tombol Ubah
/// di toolbar bawah tabel), lebar kolom eksplisit tidak sama besar.
/// Satu-satunya draf yang berubah di sini adalah checkbox aktif
/// (`row.is_active`) — pemanggil langsung menyimpannya ke database
/// begitu berubah, jadi tidak ada tombol Simpan tabel.
#[allow(clippy::too_many_arguments)]
fn manual_table_row(
    ui: &mut egui::Ui,
    p: &Palette,
    number: usize,
    row: &mut BellSchedule,
    menit: &str,
    selesai: &str,
    collision: bool,
    selected: bool,
    next: bool,
    name_w: f32,
    audio_w: f32,
) {
    let fg = if selected {
        p.on_primary_container
    } else {
        p.on_surface
    };
    let fg_muted = if selected {
        p.on_primary_container
    } else {
        p.on_variant
    };
    let mut row_rect = egui::Rect::NOTHING;
    ui.horizontal(|ui| {
        centered_text_cell(ui, 44.0, &number.to_string(), fg_muted, false);
        table_cell(ui, 44.0, |ui| {
            ui.add_space(10.0);
            ui.checkbox(&mut row.is_active, "");
        });
        table_cell(ui, name_w, |ui| {
            ui.add(
                egui::Label::new(egui::RichText::new(row.name.clone()).strong().color(fg))
                    .selectable(false)
                    .truncate(),
            );
        });
        // Jam Mulai: pada baris "akan berbunyi" dijadikan penanda
        // utama (amber + tebal) selain warna latar dan strip kiri.
        let (jam_fg, jam_bold) = if next { (p.amber, true) } else { (fg, false) };
        centered_text_cell(ui, 100.0, &dot_time(&row.time), jam_fg, jam_bold);
        if collision {
            centered_text_cell(ui, 88.0, &format!("{menit} tabrakan"), p.danger, true);
        } else {
            centered_text_cell(ui, 88.0, menit, fg, false);
        }
        centered_text_cell(ui, 72.0, selesai, fg_muted, false);
        table_cell(ui, audio_w, |ui| {
            let label = row
                .audio_file
                .as_deref()
                .map(short_path)
                .filter(|x| !x.is_empty())
                .unwrap_or_else(|| "Bel default".to_string());
            ui.add(
                egui::Label::new(egui::RichText::new(label).color(fg_muted))
                    .selectable(false)
                    .truncate(),
            );
        });
        row_rect = ui.min_rect();
    });
    draw_column_separators(
        ui.painter(),
        row_rect,
        &[44.0, 44.0, name_w, 100.0, 88.0, 72.0],
        if selected {
            p.on_primary_container.gamma_multiply(0.35)
        } else {
            p.outline_variant
        },
    );
}

/// Isi window Tambah Jam (field saja; tombol dipasang pemanggil di
/// luar area gulir): nama/mulai/menit/hari/preset/media picker suara
/// mengikuti `ScheduleDialog` + `AudioPicker` v1.
#[allow(clippy::too_many_arguments)]
fn add_form_content(
    ui: &mut egui::Ui,
    p: &Palette,
    form_name: &mut String,
    form_time: &mut String,
    form_duration: &mut String,
    form_days: &mut [bool; 7],
    form_audio: &mut String,
    form_pick: &mut bool,
    form_test: &mut bool,
) {
    variant_label(ui, "Nama bel", p);
    ui.add(
        egui::TextEdit::singleline(form_name)
            .hint_text("cth: Pelajaran 1 dimulai")
            .text_color(p.on_surface)
            .margin(egui::Margin::symmetric(10.0, 8.0))
            .desired_width(ui.available_width()),
    );
    ui.add_space(8.0);
    // Mulai & Menit dua kolom sejajar (kiri-kanan) dalam satu baris.
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            variant_label(ui, "Mulai (24 jam)", p);
            ui.add(
                egui::TextEdit::singleline(form_time)
                    .hint_text("07:00")
                    .text_color(p.on_surface)
                    .margin(egui::Margin::symmetric(10.0, 8.0))
                    .desired_width(150.0),
            );
        });
        ui.add_space(12.0);
        ui.vertical(|ui| {
            variant_label(ui, "Menit (durasi)", p);
            ui.add(
                egui::TextEdit::singleline(form_duration)
                    .hint_text("40")
                    .text_color(p.on_surface)
                    .margin(egui::Margin::symmetric(10.0, 8.0))
                    .desired_width(110.0),
            );
        });
    });
    ui.add_space(8.0);
    variant_label(ui, "Hari", p);
    ui.horizontal_wrapped(|ui| {
        for (i, name) in DAY_NAMES.iter().enumerate() {
            if day_pill(ui, name, form_days[i], p).clicked() {
                form_days[i] = !form_days[i];
            }
        }
    });
    ui.add_space(8.0);
    variant_label(ui, "Preset Hari", p);
    ui.horizontal_wrapped(|ui| {
        if tonal_button(ui, "School", p).clicked() {
            *form_days = [true, true, true, true, true, true, false];
        }
        if tonal_button(ui, "Weekdays", p).clicked() {
            *form_days = [true, true, true, true, true, false, false];
        }
        if tonal_button(ui, "Weekend", p).clicked() {
            *form_days = [false, false, false, false, false, true, true];
        }
        if tonal_button(ui, "All", p).clicked() {
            *form_days = [true; 7];
        }
    });
    ui.add_space(8.0);
    variant_label(ui, "Suara (opsional)", p);
    // Media picker ala AudioPicker v1 (tanpa dialog berkas OS):
    // field jalur (kosong = bel default) + tombol Pilih… yang membuka
    // dialog berkas OS (rfd) di pemanggil, Tes membunyikan pilihan.
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(form_audio)
                .hint_text("Bel default — klik Pilih…")
                .text_color(p.on_surface)
                .margin(egui::Margin::symmetric(10.0, 8.0))
                .desired_width((ui.available_width() - 160.0).max(160.0)),
        );
        if tonal_button(ui, "Pilih…", p).clicked() {
            *form_pick = true;
        }
        if tonal_button(ui, "Tes", p).clicked() {
            *form_test = true;
        }
    });
    if !form_audio.trim().is_empty() {
        variant_label(ui, form_audio.clone(), p);
    }
}

/// Baris tombol bawah window Tambah Jam (di luar area gulir agar
/// selalu terlihat): Batal di kiri, Simpan di kanan (pola
/// QDialogButtonBox v1).
fn add_form_buttons(ui: &mut egui::Ui, p: &Palette, form_save: &mut bool, form_cancel: &mut bool) {
    ui.horizontal(|ui| {
        if tonal_button(ui, "Batal", p).clicked() {
            *form_cancel = true;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if primary_button(ui, "Simpan", p).clicked() {
                *form_save = true;
            }
        });
    });
    ui.add_space(4.0);
    variant_label(ui, "Ctrl+S simpan · Esc batal", p);
}

/// Tombol ikon kalender 36×36 di samping field tanggal (Profil).
fn calendar_icon_button(ui: &mut egui::Ui, p: &Palette) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, egui::Rounding::same(10.0), p.surface_high);
    if resp.hovered() {
        painter.rect_stroke(
            rect,
            egui::Rounding::same(10.0),
            egui::Stroke::new(1.5_f32, p.accent),
        );
    }
    draw_tab_icon(painter, rect.center(), Tab::Jadwal, p.on_surface);
    resp
}

/// Geser bulan untuk kalender pemilih tanggal.
fn shift_month(m: NaiveDate, delta: i32) -> NaiveDate {
    let total = m.year() * 12 + (m.month() as i32 - 1) + delta;
    let y = total.div_euclid(12);
    let mo = (total.rem_euclid(12) + 1) as u32;
    NaiveDate::from_ymd_opt(y, mo, 1).unwrap_or(m)
}

fn days_in_month(y: i32, mo: u32) -> u32 {
    let first = NaiveDate::from_ymd_opt(y, mo, 1).unwrap();
    (shift_month(first, 1) - first).num_days() as u32
}

/// Dekode QRIS donasi (JPEG tertanam di biner lewat `include_bytes!`)
/// menjadi tekstur egui. Dipanggil sekali saat jendela donasi dibuka;
/// hasilnya disimpan di `qris_texture` agar tidak didekode ulang tiap
/// frame (gambarnya besar, 1762×2480).
fn load_qris_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let bytes = include_bytes!("../../assets/icons/qris.jpeg");
    let img = image::load_from_memory(bytes)
        .expect("gambar QRIS bawaan tidak valid")
        .into_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    ctx.load_texture("qris-ravaa-creative", color, egui::TextureOptions::LINEAR)
}

fn shortcut_row(ui: &mut egui::Ui, key: &str, desc: &str, p: &Palette) {
    ui.horizontal(|ui| {
        egui::Frame::none()
            .fill(p.soft)
            .rounding(egui::Rounding::same(10.0))
            .stroke(egui::Stroke::new(1.0_f32, p.outline))
            .inner_margin(egui::Margin::symmetric(14.0, 8.0))
            .show(ui, |ui| {
                ui.label(egui::RichText::new(key).strong().color(p.on_surface));
            });
        ui.add_space(6.0);
        ui.label(egui::RichText::new(desc).color(p.on_surface));
    });
}

fn none_if_empty(s: String) -> Option<String> {
    let t = s.trim().to_string();
    if t.is_empty() {
        None
    } else {
        Some(t)
    }
}

fn short_path(p: &str) -> String {
    std::path::Path::new(p)
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::AudioHandle;
    use crate::db::NewHistory;
    use crate::paths::Paths;

    fn test_app(tag: &str) -> (SchoolBellApp, egui::Context, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("school-bell-ui-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let state = AppState::new(Paths::for_test(dir.clone()), AudioHandle::noop()).unwrap();
        let ctx = egui::Context::default();
        let app = SchoolBellApp::new_with_ctx(state, &ctx);
        (app, ctx, dir)
    }

    fn collect_texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<(egui::Rect, String)> {
        fn walk(shape: &egui::Shape, out: &mut Vec<(egui::Rect, String)>) {
            match shape {
                egui::Shape::Text(t) => {
                    let rect = egui::Rect::from_min_size(t.pos, t.galley.size());
                    out.push((rect, t.galley.text().to_string()));
                }
                egui::Shape::Vec(v) => {
                    for s in v {
                        walk(s, out);
                    }
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        for cs in shapes {
            walk(&cs.shape, &mut out);
        }
        out
    }

    fn collect_rects(shapes: &[egui::epaint::ClippedShape]) -> Vec<(egui::Rect, egui::Color32)> {
        fn walk(shape: &egui::Shape, out: &mut Vec<(egui::Rect, egui::Color32)>) {
            match shape {
                egui::Shape::Rect(r) => out.push((r.rect, r.fill)),
                egui::Shape::Vec(v) => {
                    for s in v {
                        walk(s, out);
                    }
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        for cs in shapes {
            walk(&cs.shape, &mut out);
        }
        out
    }

    fn run_frame(
        app: &mut SchoolBellApp,
        ctx: &egui::Context,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0 / 0.85, 600.0 / 0.85),
            )),
            events,
            ..Default::default()
        };
        ctx.run(raw, |ctx| app.render(ctx))
    }

    fn run_frame_close(app: &mut SchoolBellApp, ctx: &egui::Context) -> egui::FullOutput {
        let mut info = egui::ViewportInfo::default();
        info.events.push(egui::ViewportEvent::Close);
        let mut viewports = egui::ViewportIdMap::default();
        viewports.insert(egui::ViewportId::ROOT, info);
        let raw = egui::RawInput {
            viewport_id: egui::ViewportId::ROOT,
            viewports,
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0 / 0.85, 600.0 / 0.85),
            )),
            ..Default::default()
        };
        ctx.run(raw, |ctx| app.render(ctx))
    }

    #[test]
    fn superbar_profil_inline_tidak_terpotong_di_800x600() {
        let (mut app, ctx, dir) = test_app("superbar");
        let _ = run_frame(&mut app, &ctx, vec![]);
        let out = run_frame(&mut app, &ctx, vec![]);
        let texts = collect_texts(&out.shapes);
        assert!(
            texts
                .iter()
                .any(|(_, t)| t == "Active Profile: Reguler (Senin-Jumat)"),
            "teks profil inline terpotong atau hilang: {texts:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn jadwal_klik_nama_memilih_baris_dan_checkbox_tetap_berfungsi() {
        let (mut app, ctx, dir) = test_app("jadwal-select");
        let _ = run_frame(&mut app, &ctx, vec![]);
        let out = run_frame(&mut app, &ctx, vec![]);
        let texts = collect_texts(&out.shapes);
        // "Istirahat" bisa juga muncul di SuperBar (BEL BERIKUTNYA)
        // — ambil yang paling kiri (kolom Nama tabel), bukan yang pertama.
        let (nama_rect, _) = texts
            .iter()
            .filter(|(_, t)| t == "Istirahat")
            .min_by_key(|(r, _)| r.left() as i32)
            .expect("baris Istirahat harus tampil");
        let nama_pos = nama_rect.center();
        let row2_id = app.schedules[1].id;
        assert_ne!(app.selected_schedule_id, Some(row2_id));

        // Hover di atas teks Nama: kursor tidak boleh berubah jadi Text (I-beam).
        let hover_out = run_frame(&mut app, &ctx, vec![egui::Event::PointerMoved(nama_pos)]);
        assert_ne!(
            hover_out.platform_output.cursor_icon,
            egui::CursorIcon::Text
        );

        // Posisi baris bisa bergeser antar-frame (tabel bergulir
        // sekali ke baris bel berikutnya) — ambil rect segar dari
        // frame hover, jangan pakai posisi frame awal.
        let hover_texts = collect_texts(&hover_out.shapes);
        let (nama_rect, _) = hover_texts
            .iter()
            .filter(|(_, t)| t == "Istirahat")
            .min_by_key(|(r, _)| r.left() as i32)
            .expect("baris Istirahat harus tetap tampil setelah hover");
        let nama_pos = nama_rect.center();

        // Klik kiri tepat di teks Nama: baris ke-2 terpilih.
        let _ = run_frame(
            &mut app,
            &ctx,
            vec![
                egui::Event::PointerMoved(nama_pos),
                egui::Event::PointerButton {
                    pos: nama_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
                egui::Event::PointerButton {
                    pos: nama_pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Default::default(),
                },
            ],
        );
        assert_eq!(app.selected_schedule_id, Some(row2_id));

        // Klik kanan tepat di teks Nama: menu konteks baris terbuka.
        let _ = run_frame(
            &mut app,
            &ctx,
            vec![
                egui::Event::PointerMoved(nama_pos),
                egui::Event::PointerButton {
                    pos: nama_pos,
                    button: egui::PointerButton::Secondary,
                    pressed: true,
                    modifiers: Default::default(),
                },
                egui::Event::PointerButton {
                    pos: nama_pos,
                    button: egui::PointerButton::Secondary,
                    pressed: false,
                    modifiers: Default::default(),
                },
            ],
        );
        let menu_out = run_frame(&mut app, &ctx, vec![]);
        let menu_texts = collect_texts(&menu_out.shapes);
        assert!(
            menu_texts.iter().any(|(_, t)| t == "Putar (uji bel)"),
            "menu konteks tidak terbuka saat klik kanan di kolom Nama"
        );

        // Tutup menu konteks lalu klik checkbox baris ke-2 (kolom Aktif di kiri Nama).
        let esc_out = run_frame(
            &mut app,
            &ctx,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
        );
        // Rect segar lagi dari frame terakhir (lihat catatan di atas).
        let esc_texts = collect_texts(&esc_out.shapes);
        let (nama_rect, _) = esc_texts
            .iter()
            .filter(|(_, t)| t == "Istirahat")
            .min_by_key(|(r, _)| r.left() as i32)
            .expect("baris Istirahat harus tetap tampil setelah menu ditutup");
        let nama_pos = nama_rect.center();
        let cb_pos = egui::pos2(nama_rect.left() - 30.0, nama_pos.y);
        let was_active = app.schedules[1].is_active;
        let _ = run_frame(
            &mut app,
            &ctx,
            vec![
                egui::Event::PointerMoved(cb_pos),
                egui::Event::PointerButton {
                    pos: cb_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
                egui::Event::PointerButton {
                    pos: cb_pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: Default::default(),
                },
            ],
        );
        assert_ne!(
            app.schedules[1].is_active, was_active,
            "klik checkbox harus mengubah status aktif baris"
        );
        // Tanpa tombol Simpan: perubahan centang harus sudah sampai
        // ke database dalam frame yang sama (scheduler membaca DB).
        let tersimpan = app
            .state
            .db
            .list_schedules(app.schedules[1].profile_id)
            .expect("daftar jadwal tersimpan harus terbaca")
            .into_iter()
            .find(|s| s.id == row2_id)
            .expect("jadwal yang dicentang harus tetap ada di database");
        assert_eq!(
            tersimpan.is_active, app.schedules[1].is_active,
            "centang Aktif harus langsung tersimpan ke database tanpa tombol Simpan"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn riwayat_kolom_tanggal_punya_padding_kiri() {
        let (mut app, ctx, dir) = test_app("riwayat-pad");
        app.state
            .db
            .log_history(&NewHistory {
                schedule_id: None,
                profile_name: Some("Reguler".into()),
                schedule_name: "Bel Uji".into(),
                audio_played: None,
                status: "MANUAL_TEST".into(),
                error_message: None,
            })
            .unwrap();
        app.tab = Tab::Riwayat;
        app.reload_history();
        let _ = run_frame(&mut app, &ctx, vec![]);
        let out = run_frame(&mut app, &ctx, vec![]);
        let texts = collect_texts(&out.shapes);
        let rects = collect_rects(&out.shapes);
        let (bel_rect, _) = texts
            .iter()
            .find(|(_, t)| t == "Bel Uji")
            .expect("baris riwayat harus tampil");
        let row_bg = rects
            .iter()
            .find(|(r, fill)| {
                *fill == app.palette.surface
                    && r.height() >= 38.0
                    && r.height() <= 52.0
                    && r.contains(bel_rect.center())
            })
            .map(|(r, _)| *r)
            .expect("latar baris riwayat harus ditemukan");
        let (tgl_rect, _) = texts
            .iter()
            .find(|(r, t)| {
                r.center().y >= row_bg.top()
                    && r.center().y <= row_bg.bottom()
                    && r.left() < bel_rect.left()
                    && t.contains(',')
            })
            .expect("teks tanggal riwayat harus ditemukan");
        assert!(
            tgl_rect.left() >= row_bg.left() + 8.0,
            "tanggal terlalu mepet kiri: tgl_left={} row_left={}",
            tgl_rect.left(),
            row_bg.left()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Baris jadwal yang akan berbunyi berikutnya disorot: latar
    /// amber transparan + strip kiri 4px + jam Mulai tebal. Sorotan
    /// hilang bila jadwalnya bukan milik daftar yang sedang ditampilkan.
    #[test]
    fn jadwal_sorot_bel_berikutnya() {
        use chrono::TimeZone as _;
        let (mut app, ctx, dir) = test_app("jadwal-next");
        let _ = run_frame(&mut app, &ctx, vec![]);
        let _ = run_frame(&mut app, &ctx, vec![]);
        let id = app.schedules[1].id;
        let nama = app.schedules[1].name.clone();
        app.state.set_next_bell(Some(crate::scheduler::NextBell {
            schedule_id: id,
            name: nama.clone(),
            at: chrono_tz::UTC
                .with_ymd_and_hms(2027, 1, 4, 7, 0, 0)
                .unwrap(),
        }));

        let out = run_frame(&mut app, &ctx, vec![]);
        let texts = collect_texts(&out.shapes);
        let rects = collect_rects(&out.shapes);
        // Baris yang disorot: latar amber transparan selebar tabel.
        let row_rect = rects
            .iter()
            .find(|(r, f)| *f == next_row_fill(&app.palette) && r.width() > 40.0)
            .map(|(r, _)| *r)
            .expect("latar baris bel berikutnya tidak ada di tabel");
        // Nama jadwal harus berada DI baris itu — nama yang sama juga
        // tampil di panel NEXT BELL atas, jadi cocokkan lewat rect.
        assert!(
            texts
                .iter()
                .any(|(r, t)| *t == nama && row_rect.contains(r.center())),
            "nama jadwal tidak berada di baris yang disorot"
        );
        assert!(
            rects.iter().any(|(r, f)| {
                *f == app.palette.amber && r.width() <= 4.5 && row_rect.contains(r.center())
            }),
            "strip kiri baris bel berikutnya tidak ada"
        );
        // Tabel diminta bergulir ke baris itu (sekali, agar sorotan
        // tidak tersembunyi di bawah lipatan).
        assert_eq!(
            app.next_scroll_for,
            Some(id),
            "tabel belum digulir ke baris bel berikutnya"
        );

        // Jadwal berikutnya di luar daftar ini (mis. profil lain):
        // tidak ada sorotan sama sekali.
        app.state.set_next_bell(Some(crate::scheduler::NextBell {
            schedule_id: 999_999,
            name: "Tidak Ada".into(),
            at: chrono_tz::UTC
                .with_ymd_and_hms(2027, 1, 4, 8, 0, 0)
                .unwrap(),
        }));
        let out2 = run_frame(&mut app, &ctx, vec![]);
        let rects2 = collect_rects(&out2.shapes);
        assert!(
            !rects2
                .iter()
                .any(|(r, f)| *f == next_row_fill(&app.palette) && r.width() > 40.0),
            "sorotan tidak boleh tampil untuk jadwal di luar daftar"
        );
        assert_eq!(
            app.next_scroll_for, None,
            "penanda gulir harus direset saat tidak ada sorotan"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Frame dengan viewport tinggi: halaman panjang (Pengaturan)
    /// harus tergambar utuh dalam satu frame — di ukuran baku konten
    /// di bawah lipatan tidak digambar sehingga tak bisa dipasserta.
    fn run_frame_tall(app: &mut SchoolBellApp, ctx: &egui::Context) -> egui::FullOutput {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1440.0, 3000.0),
            )),
            // Tanpa renderer, egui memakai batas tekstur baku 2048px —
            // QRIS di halaman Help lebih besar dari itu. Nyata di
            // aplikasi aman karena driver GPU melaporkan batas aslinya.
            max_texture_side: Some(8192),
            ..Default::default()
        };
        ctx.run(raw, |ctx| app.render(ctx))
    }

    /// Halaman Pengaturan: form kota jadwal sholat (bebas + saran
    /// Nominatim) dan tombol Pilih… pada Nada bawaan harus tampil;
    /// "Nama sekolah" dan tombol "Simpan pengaturan" sudah dihapus
    /// (semua pengaturan tersimpan otomatis saat diubah).
    #[test]
    fn pengaturan_form_kota_dan_pilih_nada_tanpa_simpan_manual() {
        let (mut app, ctx, dir) = test_app("pengaturan-form");
        app.tab = Tab::Pengaturan;
        // Form kota hanya digambar bila salah satu centang adzan aktif.
        app.adzan_draft = true;
        let _ = run_frame_tall(&mut app, &ctx);
        let out = run_frame_tall(&mut app, &ctx);
        let texts: Vec<String> = collect_texts(&out.shapes)
            .into_iter()
            .map(|(_, t)| t)
            .collect();
        for dicari in ["Kota jadwal sholat:", "Gunakan kota ini", "Pilih…"] {
            assert!(
                texts.iter().any(|t| t.contains(dicari)),
                "elemen '{dicari}' tidak ada di halaman Pengaturan"
            );
        }
        for dihapus in ["Simpan pengaturan", "Nama sekolah"] {
            assert!(
                !texts.iter().any(|t| t.contains(dihapus)),
                "'{dihapus}' seharusnya sudah dihapus dari Pengaturan"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `add_slider` menurunkan `interact_size` hanya selama slider
    /// digambar (pegangan = tinggi ÷ 2,5) lalu mengembalikannya, jadi
    /// lingkaran pegangan tidak ikut setebal tombol (38px) dan
    /// tombol/checkbox lain tidak ikut mengecil.
    #[test]
    fn add_slider_mengecilkan_interact_size_sementara() {
        let ctx = egui::Context::default();
        ctx.style_mut(|s| s.spacing.interact_size = egui::vec2(38.0, 38.0));
        let mut nilai = 50_i32;
        let mut di_dalam = 0.0_f32;
        let mut tinggi = 0.0_f32;
        let mut sesudah = 0.0_f32;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let resp = add_slider(ui, |ui| {
                    di_dalam = ui.spacing().interact_size.y;
                    ui.add(egui::Slider::new(&mut nilai, 0..=100).show_value(false))
                });
                tinggi = resp.rect.height();
                sesudah = ui.spacing().interact_size.y;
            });
        });
        assert!(
            di_dalam <= 20.0,
            "interact_size harus diturunkan saat slider digambar, dapat {di_dalam}"
        );
        assert_eq!(
            sesudah, 38.0,
            "interact_size harus dikembalikan setelah slider selesai"
        );
        assert!(
            tinggi <= 21.0,
            "ketebalan slider tidak boleh mengikuti interact_size 38, dapat {tinggi}"
        );
    }

    /// Halaman Help: baris versi tidak lagi menyebut "untuk
    /// GNU/Linux" — aplikasi juga akan dipakai di Windows.
    #[test]
    fn bantuan_versi_tanpa_sebutan_gnu_linux() {
        let (mut app, ctx, dir) = test_app("bantuan-versi");
        app.tab = Tab::Bantuan;
        let _ = run_frame_tall(&mut app, &ctx);
        let out = run_frame_tall(&mut app, &ctx);
        let texts: Vec<String> = collect_texts(&out.shapes)
            .into_iter()
            .map(|(_, t)| t)
            .collect();
        assert!(
            texts
                .iter()
                .any(|t| t.contains("Aplikasi bel sekolah otomatis")),
            "baris versi di halaman Help tidak tampil"
        );
        assert!(
            !texts.iter().any(|t| t.contains("GNU/Linux")),
            "halaman Help tidak boleh menyebut GNU/Linux"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Toolbar tabel Schedules: tombol stop kini berteks "Hentikan
    /// Bel" sehingga aksinya terbaca, bukan hanya ikon kotak.
    #[test]
    fn jadwal_tombol_hentikan_bel_berteks() {
        let (mut app, ctx, dir) = test_app("jadwal-hentikan");
        let _ = run_frame(&mut app, &ctx, vec![]);
        let out = run_frame(&mut app, &ctx, vec![]);
        let texts = collect_texts(&out.shapes);
        let tinggi = |dicari: &str| {
            texts
                .iter()
                .find(|(_, t)| t.contains(dicari))
                .map(|(r, _)| r.height())
                .unwrap_or_else(|| panic!("teks '{dicari}' tidak ada di toolbar tabel Schedules"))
        };
        // Ukuran teks Hentikan Bel harus sama dengan Bel Pulang
        // (primary_button) — dulu ia memakai row_height Body (~20px)
        // sebagai ukuran font sehingga terlihat lebih besar.
        let hentikan = tinggi("Hentikan Bel");
        let pulang = tinggi("Bel Pulang");
        assert!(
            (hentikan - pulang).abs() <= 1.0,
            "ukuran teks Hentikan Bel ({hentikan}) harus sama dengan Bel Pulang ({pulang})"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Tombol Play/Uji Bel nonaktif (abu-abu `surface_high`, tanpa
    /// latar hijau `ok`) bila tidak ada baris terpilih; kembali
    /// hijau begitu baris dipilih.
    #[test]
    fn jadwal_tombol_play_nonaktif_tanpa_pilihan() {
        fn tombol_40x(shapes: &[egui::epaint::ClippedShape], fill: egui::Color32) -> usize {
            collect_rects(shapes)
                .into_iter()
                .filter(|(r, f)| {
                    *f == fill && (r.width() - 40.0).abs() < 0.5 && (r.height() - 40.0).abs() < 0.5
                })
                .count()
        }
        let (mut app, ctx, dir) = test_app("jadwal-play-disabled");
        let _ = run_frame(&mut app, &ctx, vec![]);
        let out = run_frame(&mut app, &ctx, vec![]);

        // Baris pertama terpilih otomatis → Play hijau aktif, dan
        // hanya tombol Tambah yang berlatar `surface_high` 40×40.
        assert!(
            tombol_40x(&out.shapes, app.palette.ok) >= 1,
            "tombol Play hijau harus tampil saat ada baris terpilih"
        );
        assert_eq!(
            tombol_40x(&out.shapes, app.palette.surface_high),
            1,
            "hanya tombol Tambah boleh abu-abu saat Play aktif"
        );

        // Tanpa pilihan → Play ikut abu-abu (nonaktif).
        app.selected_schedule_id = None;
        let out2 = run_frame(&mut app, &ctx, vec![]);
        assert_eq!(
            tombol_40x(&out2.shapes, app.palette.ok),
            0,
            "latar hijau Play tidak boleh tampil tanpa baris terpilih"
        );
        assert_eq!(
            tombol_40x(&out2.shapes, app.palette.surface_high),
            2,
            "Play nonaktif harus abu-abu bersama tombol Tambah"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Garis pemisah bawaan egui di tepi panel shell (SuperBar /
    /// sidebar / bilah status) tidak boleh digambar di tema apa
    /// pun — batas antar-panel hanya dari kartu melayang di atas
    /// latar. Garis dalam konten (separator tabel/kartu) tetap ada
    /// dan jauh lebih pendek dari lebar/tinggi layar.
    #[test]
    fn garis_pemisah_antar_panel_tidak_digambar() {
        fn collect_lines(shapes: &[egui::epaint::ClippedShape]) -> Vec<([egui::Pos2; 2], f32)> {
            fn walk(shape: &egui::Shape, out: &mut Vec<([egui::Pos2; 2], f32)>) {
                match shape {
                    egui::Shape::LineSegment { points, stroke } => {
                        out.push((*points, stroke.width));
                    }
                    egui::Shape::Vec(v) => {
                        for s in v {
                            walk(s, out);
                        }
                    }
                    _ => {}
                }
            }
            let mut out = Vec::new();
            for cs in shapes {
                walk(&cs.shape, &mut out);
            }
            out
        }

        let (mut app, ctx, dir) = test_app("panel-separator");
        let _ = run_frame_tall(&mut app, &ctx);
        let out = run_frame_tall(&mut app, &ctx);
        for ([a, b], w) in collect_lines(&out.shapes) {
            if w < 0.9 {
                continue;
            }
            let dx = (a.x - b.x).abs();
            let dy = (a.y - b.y).abs();
            assert!(
                !(dy < 0.5 && dx > 1430.0),
                "garis horizontal selebar layar (pemisah SuperBar/status) digambar: {a:?}-{b:?}"
            );
            assert!(
                !(dx < 0.5 && dy > 2500.0),
                "garis vertikal setinggi layar (pemisah sidebar) digambar: {a:?}-{b:?}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Kartu sidebar dan kartu main sejajar: tepi atas sama persis
    /// (margin luar sidebar 8/4/4/4 mengikuti kartu main, dan
    /// `CentralPanel` tidak lagi menambah margin bawaannya sendiri),
    /// tepi kiri sidebar & kanan main sejajar kartu SuperBar,
    /// dan keempat sudut sidebar membulat 16px seperti main.
    #[test]
    fn kartu_sidebar_sejajar_dan_membulat_dengan_main() {
        fn collect_fracs(
            shapes: &[egui::epaint::ClippedShape],
        ) -> Vec<(egui::Rect, egui::Color32, egui::Rounding)> {
            fn walk(
                shape: &egui::Shape,
                out: &mut Vec<(egui::Rect, egui::Color32, egui::Rounding)>,
            ) {
                match shape {
                    egui::Shape::Rect(r) => out.push((r.rect, r.fill, r.rounding)),
                    egui::Shape::Vec(v) => {
                        for s in v {
                            walk(s, out);
                        }
                    }
                    _ => {}
                }
            }
            let mut out = Vec::new();
            for cs in shapes {
                walk(&cs.shape, &mut out);
            }
            out
        }

        let (mut app, ctx, dir) = test_app("sidebar-sejajar");
        // Panel egui menyelesaikan rect antar-panel dari frame
        // sebelumnya (sidebar digambar sebelum bilah status) —
        // beri beberapa frame agar tingginya konvergen.
        for _ in 0..4 {
            let _ = run_frame_tall(&mut app, &ctx);
        }
        let out = run_frame_tall(&mut app, &ctx);
        let rects = collect_fracs(&out.shapes);
        let surface = app.palette.surface;
        // Kartu sidebar: lebar panel (180–360) dan setinggi layar.
        let sidebar = rects
            .iter()
            .find(|(r, f, _)| {
                *f == surface && (200.0..400.0).contains(&r.width()) && r.height() > 2000.0
            })
            .expect("kartu sidebar tidak ditemukan");
        // Kartu main: yang paling atas di antara rect permukaan
        // selebar layar setinggi layar (kartu tabel di dalamnya
        // mulai lebih bawah).
        let main = rects
            .iter()
            .filter(|(r, f, _)| *f == surface && r.width() > 1000.0 && r.height() > 2000.0)
            .min_by(|a, b| a.0.top().partial_cmp(&b.0.top()).unwrap())
            .expect("kartu main tidak ditemukan");
        assert!(
            (sidebar.0.top() - main.0.top()).abs() < 1.0,
            "tepi atas sidebar ({}) harus sejajar main ({})",
            sidebar.0.top(),
            main.0.top()
        );
        // Tepi bawah tidak diassert di sini: di harness satu-pass
        // rect panel egui belum konvergen seperti aplikasi nyata
        // (sidebar digambar sebelum bilah status). Margin bawah
        // sidebar memakai nilai yang sama dengan atasnya (4px,
        // tertulis di Margin frame), dan keselarasan bawahnya
        // diverifikasi lewat screenshot aplikasi asli.
        // Kiri sidebar dan kanan main harus sejajar dengan kartu
        // SuperBar (inset 8px dari tepi jendela).
        let superbar = rects
            .iter()
            .find(|(r, f, _)| *f == surface && r.width() > 1000.0 && r.height() < 300.0)
            .expect("kartu SuperBar tidak ditemukan");
        assert!(
            (sidebar.0.left() - superbar.0.left()).abs() < 1.0,
            "tepi kiri sidebar ({}) harus sejajar SuperBar ({})",
            sidebar.0.left(),
            superbar.0.left()
        );
        assert!(
            (main.0.right() - superbar.0.right()).abs() < 1.0,
            "tepi kanan main ({}) harus sejajar SuperBar ({})",
            main.0.right(),
            superbar.0.right()
        );
        let rnd = sidebar.2;
        assert_eq!(
            (rnd.nw, rnd.ne, rnd.sw, rnd.se),
            (16.0, 16.0, 16.0, 16.0),
            "keempat sudut kartu sidebar harus membulat 16px sama seperti main"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Polling tray di GUI: Hide menyembunyikan window tanpa dialog
    /// keluar, Show memunculkannya lagi, toggle tray membalik
    /// scheduler, Quit dari tray membuka dialog konfirmasi, dan
    /// riwayat bel SUCCESS baru menggerakkan baseline notifikasi.
    #[test]
    fn tray_poll_show_hide_quit_dan_toggle() {
        fn ada_perintah(
            out: &egui::FullOutput,
            cari: impl Fn(&egui::ViewportCommand) -> bool,
        ) -> bool {
            out.viewport_output
                .get(&egui::ViewportId::ROOT)
                .map(|v| v.commands.iter().any(cari))
                .unwrap_or(false)
        }
        let (mut app, ctx, dir) = test_app("tray-poll");
        let ctrl = Arc::new(crate::tray::TrayControl::new());
        ctrl.set_available(true);
        app.set_tray(ctrl.clone());
        let _ = run_frame(&mut app, &ctx, vec![]);
        let _ = run_frame(&mut app, &ctx, vec![]);

        // Sembunyikan dari tray: window hilang, aplikasi tidak keluar.
        ctrl.request_hide();
        let out = run_frame(&mut app, &ctx, vec![]);
        assert!(app.window_hidden, "window harus tersembunyi ke tray");
        assert!(
            !app.quit_confirm_open && !app.quit_confirmed,
            "sembunyi ke tray tidak boleh membuka dialog keluar"
        );
        assert!(
            ada_perintah(&out, |c| matches!(c, egui::ViewportCommand::Close)),
            "sembunyi ke tray harus menutup loop GUI (perintah Close)"
        );

        // Tampilkan lagi dari tray.
        ctrl.request_show();
        let out = run_frame(&mut app, &ctx, vec![]);
        assert!(!app.window_hidden, "window harus tampil lagi dari tray");
        assert!(
            ada_perintah(&out, |c| matches!(c, egui::ViewportCommand::Visible(true))),
            "perintah Visible(true) tidak dikirim ke viewport"
        );

        // Toggle sistem dari tray membalik scheduler.
        let sebelum = app.state.config().scheduler_running;
        ctrl.request_toggle_system();
        let _ = run_frame(&mut app, &ctx, vec![]);
        assert_eq!(
            app.state.config().scheduler_running,
            !sebelum,
            "toggle dari tray harus membalik scheduler_running"
        );

        // Sinkron config dari induk/juga dikonsumsi poll.
        ctrl.request_sync();
        let _ = run_frame(&mut app, &ctx, vec![]);
        assert!(!ctrl.take_sync(), "flag sinkron harus dikonsumsi poll_tray");

        // Keluar dari tray membuka dialog konfirmasi (bukan langsung mati).
        ctrl.request_quit();
        let _ = run_frame(&mut app, &ctx, vec![]);
        assert!(
            app.quit_confirm_open && !app.quit_confirmed,
            "Quit dari tray harus membuka dialog konfirmasi"
        );

        // Bel terjadwal baru: baseline notifikasi bergerak ke id terbaru.
        fn buat_bel(app: &SchoolBellApp, nama: &str) -> i64 {
            app.state
                .db
                .log_history(&NewHistory {
                    schedule_id: None,
                    profile_name: Some("Reguler".into()),
                    schedule_name: nama.to_string(),
                    audio_played: None,
                    status: "SUCCESS".into(),
                    error_message: None,
                })
                .expect("riwayat bel uji harus tercatat")
        }
        let id1 = buat_bel(&app, "Bel Uji Tray 1");
        let _ = run_frame(&mut app, &ctx, vec![]);
        assert_eq!(ctrl.bell_baseline(), Some(id1));
        let id2 = buat_bel(&app, "Bel Uji Tray 2");
        let _ = run_frame(&mut app, &ctx, vec![]);
        assert_eq!(
            ctrl.bell_baseline(),
            Some(id2),
            "baseline notifikasi harus bergerak ke bel SUCCESS terbaru"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Checkbox Pengaturan memakai gaya tegas: kotak kosongnya
    /// terisi `surface_high` (bukan latar kartu yang samar).
    #[test]
    fn checkbox_pengaturan_kotak_jelas() {
        let (mut app, ctx, dir) = test_app("checkbox-setting");
        app.tab = Tab::Pengaturan;
        let _ = run_frame_tall(&mut app, &ctx);
        let out = run_frame_tall(&mut app, &ctx);
        let ketemu = collect_rects(&out.shapes).iter().any(|(r, f)| {
            *f == app.palette.surface_high
                && (10.0..28.0).contains(&r.width())
                && (10.0..28.0).contains(&r.height())
        });
        assert!(
            ketemu,
            "kotak checkbox Pengaturan (surface_high, ukuran ~20px) tidak ditemukan"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Perubahan eksternal (web dashboard di proses lain menulis DB
    /// langsung) terlihat di GUI tanpa reload manual: jadwal baru
    /// muncul dan nama profil yang diganti ikut berubah.
    #[test]
    fn jadwal_dan_profil_eksternal_terlihat_tanpa_reload_manual() {
        let (mut app, ctx, dir) = test_app("eksternal-web");
        let _ = run_frame(&mut app, &ctx, vec![]);
        let _ = run_frame(&mut app, &ctx, vec![]);
        let pid = app.selected_profile.expect("profil terpilih harus ada");
        assert!(
            !app.schedules
                .iter()
                .any(|s| s.name == "Jadwal Web Eksternal"),
            "jadwal uji belum boleh ada sebelum dibuat"
        );

        app.state
            .db
            .create_schedule(&NewSchedule {
                profile_id: pid,
                name: "Jadwal Web Eksternal".to_string(),
                time: "10:15".to_string(),
                duration_minutes: 15,
                days: vec![0, 1],
                audio_file: None,
                is_active: true,
            })
            .expect("jadwal eksternal harus tercatat");
        app.state
            .db
            .rename_profile(pid, "Profil Web Baru")
            .expect("rename profil eksternal harus berhasil");

        let _ = run_frame(&mut app, &ctx, vec![]);
        assert!(
            app.schedules
                .iter()
                .any(|s| s.name == "Jadwal Web Eksternal"),
            "jadwal dari web harus terlihat di GUI tanpa reload manual"
        );
        assert!(
            app.profiles.iter().any(|p| p.name == "Profil Web Baru"),
            "nama profil dari web harus terlihat di GUI tanpa reload manual"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Baris tabel History rapat tanpa jeda dan setinggi sel
    /// Schedules (38px), sama seperti margin baris Schedules.
    #[test]
    fn riwayat_baris_rapat_tanpa_jeda_seperti_jadwal() {
        let (mut app, ctx, dir) = test_app("riwayat-rapat");
        for nama in ["Bel Satu", "Bel Dua", "Bel Tiga"] {
            app.state
                .db
                .log_history(&NewHistory {
                    schedule_id: None,
                    profile_name: Some("Reguler".into()),
                    schedule_name: nama.to_string(),
                    audio_played: None,
                    status: "SUCCESS".into(),
                    error_message: None,
                })
                .expect("riwayat uji harus tercatat");
        }
        app.tab = Tab::Riwayat;
        app.reload_history();
        let _ = run_frame_tall(&mut app, &ctx);
        let out = run_frame_tall(&mut app, &ctx);
        let mut baris: Vec<egui::Rect> = collect_rects(&out.shapes)
            .into_iter()
            .map(|(r, _)| r)
            .filter(|r| r.width() > 400.0 && (36.0..40.0).contains(&r.height()))
            .collect();
        baris.sort_by(|a, b| a.top().partial_cmp(&b.top()).unwrap());
        assert!(
            baris.len() >= 3,
            "baris riwayat 38px tidak ditemukan (dapat {})",
            baris.len()
        );
        for pasangan in baris.windows(2) {
            let celah = pasangan[1].top() - pasangan[0].bottom();
            assert!(
                celah.abs() < 1.5,
                "baris riwayat harus rapat tanpa jeda (celah {celah}px di y={})",
                pasangan[0].top()
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Popup close: perilaku "tanya" (bawaan) membuka popup pilihan;
    /// klik "Sembunyikan ke Tray" dengan centang Ingat menyimpan
    /// `perilaku_tutup = "tray"` permanen dan menyembunyikan;
    /// sinkron tray membawa perubahan dari web ke radio Pengaturan.
    #[test]
    fn popup_close_ingatsimpan_dan_sinkron_web() {
        // Dialog kini berada di dalam window utama, jadi kliknya
        // bisa disimulasikan langsung dari harness. Test ini juga
        // memastikan ketiga tombol benar-benar satu baris dan sama
        // lebar (regresi screenshot: tombol pertama membungkus dua
        // baris dan kolom-kolomnya tidak rata).
        fn klik_label(app: &mut SchoolBellApp, ctx: &egui::Context, cari: &str) -> egui::Rect {
            let out = run_frame(app, ctx, vec![]);
            let (r, _) = collect_texts(&out.shapes)
                .into_iter()
                .find(|(_, t)| t == cari)
                .unwrap_or_else(|| panic!("label {cari:?} harus tampil di dialog"));
            let pos = r.center();
            let _ = run_frame(
                app,
                ctx,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: Default::default(),
                    },
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: Default::default(),
                    },
                ],
            );
            r
        }

        fn rect_tombol_dialog(out: &egui::FullOutput, teks: &str) -> egui::Rect {
            let (label, _) = collect_texts(&out.shapes)
                .into_iter()
                .find(|(_, t)| t == teks)
                .unwrap_or_else(|| panic!("label tombol {teks:?} harus tampil"));
            collect_rects(&out.shapes)
                .into_iter()
                .map(|(r, _)| r)
                .filter(|r| {
                    label.center().x >= r.left()
                        && label.center().x <= r.right()
                        && label.center().y >= r.top()
                        && label.center().y <= r.bottom()
                        && (36.0..=44.0).contains(&r.height())
                })
                .max_by_key(|r| r.width() as i32)
                .unwrap_or_else(|| panic!("latar tombol {teks:?} tidak ditemukan"))
        }

        let (mut app, ctx, dir) = test_app("popup-close");
        let ctrl = Arc::new(crate::tray::TrayControl::new());
        ctrl.set_available(true);
        app.set_tray(ctrl.clone());
        assert_eq!(app.state.config().perilaku_tutup, "tanya");
        assert_eq!(app.perilaku_tutup_draft, 0);
        let _ = run_frame(&mut app, &ctx, vec![]);
        let _ = run_frame(&mut app, &ctx, vec![]);

        // Handler close "tanya" membuka dialog internal; aplikasi
        // TIDAK keluar dan TIDAK langsung sembunyi.
        app.close_prompt_open = true;
        let _ = run_frame(&mut app, &ctx, vec![]);
        let out = run_frame(&mut app, &ctx, vec![]);
        assert!(app.close_prompt_open, "dialog pemilih close harus terbuka");
        assert!(
            !app.window_hidden && !app.quit_confirmed,
            "tanya tidak boleh langsung sembunyi/keluar"
        );

        // Tiga tombol dialog tersusun satu baris dan sama lebar.
        let tray_rect = rect_tombol_dialog(&out, "Sembunyikan ke Tray");
        let batal_rect = rect_tombol_dialog(&out, "Batal");
        let keluar_rect = rect_tombol_dialog(&out, "Keluar");
        let lebar = [tray_rect.width(), batal_rect.width(), keluar_rect.width()];
        assert!(
            lebar.windows(2).all(|w| (w[0] - w[1]).abs() < 2.0),
            "ketiga tombol dialog harus sama lebar: {lebar:?}"
        );
        assert!(
            (tray_rect.center().y - batal_rect.center().y).abs() < 2.0
                && (batal_rect.center().y - keluar_rect.center().y).abs() < 2.0,
            "ketiga tombol dialog harus sejajar satu baris"
        );
        assert!(
            tray_rect.right() < batal_rect.left() && batal_rect.right() < keluar_rect.left(),
            "urutan kolom dialog harus Tray | Batal | Keluar"
        );

        // Centang Ingat di atas tombol, lalu klik Tray lewat pointer
        // sungguhan pada harness untuk membuktikan jalur UI-nya.
        let ingat_rect = klik_label(&mut app, &ctx, "Ingat pilihan ini (jangan tanya lagi)");
        assert!(
            app.close_remember,
            "centang Ingat harus aktif setelah diklik"
        );
        assert!(
            ingat_rect.bottom() < tray_rect.top(),
            "centang Ingat harus berada di atas baris tombol"
        );
        klik_label(&mut app, &ctx, "Sembunyikan ke Tray");
        assert_eq!(
            app.state.config().perilaku_tutup,
            "tray",
            "centang Ingat harus menyimpan perilaku_tutup=tray permanen"
        );
        assert_eq!(app.perilaku_tutup_draft, 1);
        assert!(
            app.window_hidden,
            "window harus sembunyi ke tray setelah memilih Tray"
        );
        assert!(
            !app.quit_confirmed,
            "sembunyi ke tray bukan keluar aplikasi"
        );
        assert!(
            !app.close_prompt_open,
            "window pemilih harus tertutup setelah memilih"
        );
        assert!(
            app.penutupan_diproses,
            "penutupan ke tray harus ditandai agar event Close internal tidak diproses ulang"
        );

        // egui-winit mengubah ViewportCommand::Close kita menjadi
        // ViewportEvent::Close pada pass berikutnya. Handler tidak
        // boleh menganggapnya klik X baru, membuka dialog lagi, atau
        // mengirim CancelClose yang menggagalkan penutupan.
        let out = run_frame_close(&mut app, &ctx);
        let commands = &out
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .expect("output viewport root harus ada")
            .commands;
        assert!(
            !commands
                .iter()
                .any(|c| matches!(c, egui::ViewportCommand::CancelClose)),
            "event Close internal setelah Tray tidak boleh dibatalkan lagi"
        );
        assert!(
            !app.close_prompt_open && !app.quit_confirm_open,
            "event Close internal setelah Tray tidak boleh membuka dialog"
        );

        // Tampilkan lagi, lalu ubah dari "web" (langsung ke config)
        // + sync: radio Pengaturan ikut berubah.
        app.show_from_tray(&ctx);
        app.state
            .config
            .update(|c| c.perilaku_tutup = "keluar".to_string());
        ctrl.request_sync();
        let _ = run_frame(&mut app, &ctx, vec![]);
        assert_eq!(
            app.perilaku_tutup_draft, 2,
            "perubahan dari web harus tersinkron ke radio Pengaturan"
        );

        // Batal dari dialog close: config tidak berubah dan dialog
        // benar-benar hilang, termasuk bila winit masih membawa
        // event Close yang sama pada pass berikutnya.
        app.state
            .config
            .update(|c| c.perilaku_tutup = "tanya".to_string());
        let _ = run_frame_close(&mut app, &ctx);
        assert!(
            app.close_prompt_open,
            "klik X asli harus membuka dialog close"
        );
        klik_label(&mut app, &ctx, "Batal");
        assert_eq!(app.state.config().perilaku_tutup, "tanya");
        assert!(!app.close_prompt_open && !app.window_hidden);
        let out = run_frame(&mut app, &ctx, vec![]);
        let texts = collect_texts(&out.shapes);
        assert!(
            !texts.iter().any(|(_, t)| t == "Tutup Ravaa Bell"),
            "dialog close tidak boleh digambar lagi setelah Batal"
        );

        // Event close lama yang masih terbawa pass berikutnya tidak
        // boleh membuka dialog yang baru saja dibatalkan.
        let _ = run_frame_close(&mut app, &ctx);
        assert!(
            !app.close_prompt_open && !app.quit_confirm_open && !app.window_hidden,
            "event close lama setelah Batal tidak boleh membuka dialog lagi"
        );
        let _ = run_frame(&mut app, &ctx, vec![]);
        let _ = run_frame_close(&mut app, &ctx);
        assert!(
            app.close_prompt_open,
            "klik X baru setelah event lama hilang harus membuka dialog lagi"
        );
        app.close_prompt_open = false;

        // Kartu Perilaku Window benar-benar tampil di Pengaturan.
        app.tab = Tab::Pengaturan;
        let _ = run_frame_tall(&mut app, &ctx);
        let out = run_frame_tall(&mut app, &ctx);
        let texts = collect_texts(&out.shapes);
        assert!(
            texts.iter().any(|(_, t)| t == "Perilaku Window"),
            "judul kartu Perilaku Window harus tampil di Pengaturan"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// QRIS bersifat sticky pada layout lebar: saat kolom kiri
    /// digulir dengan wheel, posisi judul QRIS tidak ikut bergerak.
    #[test]
    fn qris_sticky_saat_kolom_kiri_digulir() {
        fn rect_teks(out: &egui::FullOutput, cari: &str) -> egui::Rect {
            collect_texts(&out.shapes)
                .into_iter()
                .find(|(_, t)| t == cari)
                .map(|(r, _)| r)
                .unwrap_or_else(|| panic!("teks {cari:?} harus tampil"))
        }
        fn frame_pendek(
            app: &mut SchoolBellApp,
            ctx: &egui::Context,
            events: Vec<egui::Event>,
        ) -> egui::FullOutput {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1440.0, 620.0),
                )),
                max_texture_side: Some(8192),
                events,
                ..Default::default()
            };
            ctx.run(raw, |ctx| app.render(ctx))
        }

        let (mut app, ctx, dir) = test_app("qris-sticky");
        app.tab = Tab::Bantuan;
        app.update_cek_pernah = true;
        let _ = frame_pendek(&mut app, &ctx, vec![]);
        let sebelum = frame_pendek(&mut app, &ctx, vec![]);
        let qris_sebelum = rect_teks(&sebelum, "Traktir Kopi — QRIS");
        let kiri_sebelum = rect_teks(&sebelum, "Bantuan");
        let pos = egui::pos2(kiri_sebelum.center().x, kiri_sebelum.center().y);
        let _ = frame_pendek(
            &mut app,
            &ctx,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: egui::vec2(0.0, -6.0),
                    modifiers: Default::default(),
                },
            ],
        );
        let sesudah = frame_pendek(&mut app, &ctx, vec![]);
        let qris_sesudah = rect_teks(&sesudah, "Traktir Kopi — QRIS");
        assert!(
            (qris_sebelum.center().y - qris_sesudah.center().y).abs() < 2.0,
            "QRIS sticky tidak boleh ikut bergulir: sebelum {} sesudah {}",
            qris_sebelum.center().y,
            qris_sesudah.center().y
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Kartu Pembaruan mempoll hasil thread cek dan menampilkan
    /// status di samping tombol; untuk rilis yang lebih baru teks
    /// "Versi baru v… tersedia" muncul di atas tombol.
    #[test]
    fn kartu_pembaruan_status_dan_info_versi_baru() {
        let (mut app, ctx, dir) = test_app("update-card");
        let (tx, rx) = std::sync::mpsc::channel();
        app.update_rx = Some(rx);
        app.update_sedang_cek = true;
        app.update_cek_pernah = true;
        app.update_pesan = "Memeriksa rilis terbaru…".into();
        let _ = tx.send(Ok(UpdateEvent::Dicek(crate::update::ReleaseInfo {
            tag: "v99.0.0".into(),
            version: "99.0.0".into(),
            name: "School Bell v99.0.0".into(),
            html_url: "https://example.invalid/release".into(),
            assets: Vec::new(),
            checksums: Vec::new(),
        })));

        app.tab = Tab::Bantuan;
        let _ = run_frame_tall(&mut app, &ctx);
        let out = run_frame_tall(&mut app, &ctx);
        let texts = collect_texts(&out.shapes);
        assert!(
            texts.iter().any(|(_, t)| t == "Pembaruan"),
            "judul kartu Pembaruan harus tampil"
        );
        assert!(
            texts
                .iter()
                .any(|(_, t)| t == "Versi baru v99.0.0 tersedia."),
            "info versi baru harus tampil di atas tombol Pembaruan"
        );
        assert!(
            texts.iter().any(|(_, t)| t == "Pasang Pembaruan"),
            "tombol harus berubah menjadi Pasang Pembaruan bila versi baru ada"
        );
        assert!(
            texts
                .iter()
                .any(|(_, t)| t.contains("Versi v99.0.0 tersedia")),
            "status di samping tombol harus menyebut versi terbaru"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
