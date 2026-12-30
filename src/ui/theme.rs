//! Tema **Ravaa Bell** (`DESIGN.md` di root adalah sumber token warna).
//!
//! Semua komponen GUI mengambil warna dari `Palette` di sini —
//! jangan menulis warna langsung. `config.theme`: "dark", "dark-v1"
//! (bawaan), "light". Font Open Sans dimuat dari `assets/fonts/`.

use eframe::egui;

/// Palet Ravaa Bell yang dipakai seluruh GUI (kartu, menu, bilah status).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    /// true = mode gelap.
    pub dark: bool,
    pub bg: egui::Color32,
    pub surface_lowest: egui::Color32,
    pub surface_low: egui::Color32,
    /// Token `surface`: kartu, tabel, input.
    pub surface: egui::Color32,
    pub surface_high: egui::Color32,
    pub surface_highest: egui::Color32,
    /// Token `text`.
    pub on_surface: egui::Color32,
    /// Token `muted`.
    pub on_variant: egui::Color32,
    /// Token `primary` (tombol utama, teks putih).
    pub primary: egui::Color32,
    pub on_primary: egui::Color32,
    /// Token `soft` sebagai wadah aksen terang.
    pub primary_container: egui::Color32,
    pub on_primary_container: egui::Color32,
    /// Token `danger` (teks tombol henti).
    pub error: egui::Color32,
    /// Token `danger-bg`.
    pub error_container: egui::Color32,
    pub on_error_container: egui::Color32,
    /// Token `ok-bg` (latar status aktif).
    pub success_container: egui::Color32,
    /// Token `ok` (teks status aktif).
    pub on_success_container: egui::Color32,
    /// Token `line`.
    pub outline: egui::Color32,
    pub outline_variant: egui::Color32,
    /// Token `nav`: menu atas + bilah status.
    pub nav: egui::Color32,
    /// Token `soft`: sorotan, bilah judul.
    pub soft: egui::Color32,
    /// Token `accent`: teks/ikon aksen, jam.
    pub accent: egui::Color32,
    /// Teks bilah menu/status: selalu putih di kedua tema.
    pub nav_text: egui::Color32,
    /// Menu tidak aktif.
    pub nav_muted: egui::Color32,
    /// Garis bawah menu aktif.
    pub nav_line: egui::Color32,
    /// Token `ok` sebagai warna teks langsung.
    pub ok: egui::Color32,
    /// Token `danger` sebagai warna teks langsung.
    pub danger: egui::Color32,
    /// Teal khusus jam analog Beranda (angka + jarum detik).
    pub teal: egui::Color32,
    /// Amber untuk hitung mundur bel berikutnya (SuperBar v1).
    pub amber: egui::Color32,
}

fn c(hex: &str) -> egui::Color32 {
    parse_hex(hex).unwrap_or(egui::Color32::GRAY)
}

fn parse_hex(hex: &str) -> Option<egui::Color32> {
    let hex = hex.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(egui::Color32::from_rgb(r, g, b))
}

/// Ravaa Bell gelap bawaan ("Dark" sekarang) — pemetaan tema
/// VS Code 2026 Dark bawaan PC ini (`2026-dark.json`).
pub fn rava_dark() -> Palette {
    Palette {
        dark: true,
        bg: c("121314"),
        surface_lowest: c("0e0f10"),
        surface_low: c("191a1b"),
        surface: c("202122"),
        surface_high: c("242526"),
        surface_highest: c("2c2d2e"),
        on_surface: c("bbbebf"),
        on_variant: c("a1a5a8"),
        primary: c("297aa0"),
        on_primary: c("ffffff"),
        primary_container: c("276782"),
        on_primary_container: c("d6eef9"),
        error: c("f48771"),
        error_container: c("3a1d1d"),
        on_error_container: c("f48771"),
        success_container: c("1c2b21"),
        on_success_container: c("73c991"),
        outline: c("333536"),
        outline_variant: c("2a2b2c"),
        nav: c("191a1b"),
        soft: c("242526"),
        accent: c("48a0c7"),
        nav_text: c("ffffff"),
        nav_muted: c("8c8c8c"),
        nav_line: c("bfbfbf"),
        ok: c("73c991"),
        danger: c("f48771"),
        teal: c("2dd4bf"),
        amber: c("fbbf24"),
    }
}

/// Ravaa Bell gelap versi v1 — palet screenshot `dark-theme.png`
/// (hitam pekat netral): bg `#1a1c23`, panel `#242630`, inset/tabel
/// `#1e2028`, teks `#e2e8f0`, biru `#3b82f6`.
pub fn rava_dark_v1() -> Palette {
    Palette {
        dark: true,
        bg: c("1a1c23"),
        surface_lowest: c("171922"),
        surface_low: c("1e2028"),
        surface: c("242630"),
        surface_high: c("2d2f3a"),
        surface_highest: c("383b48"),
        on_surface: c("e2e8f0"),
        on_variant: c("8ca3b9"),
        primary: c("3b82f6"),
        on_primary: c("ffffff"),
        primary_container: c("2563eb"),
        on_primary_container: c("ffffff"),
        error: c("f87171"),
        error_container: c("b91c1c"),
        on_error_container: c("ffffff"),
        success_container: c("065f46"),
        on_success_container: c("6ee7b7"),
        outline: c("323540"),
        outline_variant: c("3d404e"),
        nav: c("1e2028"),
        soft: c("262934"),
        accent: c("60a5fa"),
        nav_text: c("ffffff"),
        nav_muted: c("8ca3b9"),
        nav_line: c("3b82f6"),
        ok: c("34d399"),
        danger: c("f87171"),
        teal: c("2dd4bf"),
        amber: c("fbbf24"),
    }
}

/// Ravaa Bell terang — palet v1 (`main_light.qss` Modern Light):
/// bg `#f5f7fb`, panel putih, teks `#1a2634`, biru `#3b82f6`.
pub fn rava_light() -> Palette {
    Palette {
        dark: false,
        bg: c("f5f7fb"),
        surface_lowest: c("ffffff"),
        surface_low: c("f8fafc"),
        surface: c("ffffff"),
        surface_high: c("f1f5f9"),
        surface_highest: c("e2e8f0"),
        on_surface: c("1a2634"),
        on_variant: c("64748b"),
        primary: c("3b82f6"),
        on_primary: c("ffffff"),
        primary_container: c("dbeafe"),
        on_primary_container: c("1d4ed8"),
        error: c("dc2626"),
        error_container: c("fee2e2"),
        on_error_container: c("b91c1c"),
        success_container: c("d1fae5"),
        on_success_container: c("065f46"),
        outline: c("e2e8f0"),
        outline_variant: c("cbd5e1"),
        nav: c("ffffff"),
        soft: c("f8fafc"),
        accent: c("3b82f6"),
        nav_text: c("1e293b"),
        nav_muted: c("64748b"),
        nav_line: c("3b82f6"),
        ok: c("065f46"),
        danger: c("dc2626"),
        teal: c("0f766e"),
        amber: c("d97706"),
    }
}

fn widget(
    fill: egui::Color32,
    stroke_color: egui::Color32,
    radius: f32,
    text_color: egui::Color32,
) -> egui::style::WidgetVisuals {
    egui::style::WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: egui::Stroke::new(1.0_f32, stroke_color),
        // fg_stroke juga menentukan warna teks baku widget (teks
        // ketikan TextEdit, label checkbox/radio) — harus warna teks
        // terang, bukan warna garis.
        fg_stroke: egui::Stroke::new(1.0_f32, text_color),
        rounding: egui::Rounding::same(radius),
        expansion: 0.0,
    }
}

/// Terapkan tema ke context egui dan kembalikan palet aktifnya.
/// `scale` adalah zoom factor dari `config.ui_scale` (bawaan 0.85).
pub fn apply(ctx: &egui::Context, theme: &str, scale: f32) -> Palette {
    ctx.set_zoom_factor(scale.clamp(0.70, 1.10));
    let dark = theme != "light";
    let p = match theme {
        "light" => rava_light(),
        "dark" => rava_dark(),
        _ => rava_dark_v1(),
    };
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = p.bg;
    visuals.window_fill = p.surface;
    visuals.extreme_bg_color = p.surface_lowest;
    visuals.faint_bg_color = p.surface_low;
    visuals.code_bg_color = p.surface_lowest;
    // Tanpa override_text_color: hint/placeholder TextEdit memakai
    // weak_text_color (redup seperti placeholder asli), bukan warna
    // teks penuh. Warna teks eksplisit di komponen tetap dari token.
    visuals.hyperlink_color = p.accent;
    visuals.selection.bg_fill = p.primary;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, p.on_primary);
    // Sudut tombol 10px (DESIGN.md); kartu memakai helper radius 16px.
    visuals.slider_trailing_fill = true;
    visuals.widgets.noninteractive = widget(p.surface_low, p.outline_variant, 10.0, p.on_variant);
    // `inactive` juga menjadi rel slider — harus kontras di atas kartu
    // `surface` (bila sama, rel tak terlihat dan hanya handle yang tampak).
    visuals.widgets.inactive = widget(p.surface_high, p.outline, 10.0, p.on_surface);
    visuals.widgets.hovered = widget(p.surface_highest, p.outline, 10.0, p.on_surface);
    visuals.widgets.active = widget(p.primary, p.primary, 10.0, p.on_primary);
    visuals.widgets.open = widget(p.surface_highest, p.primary, 10.0, p.on_surface);
    // Pegangan scroll diwarnai dari `text_color()` widget; saat digeser
    // egui memakai `widgets.active`. Pada tema terang `on_primary`
    // (putih) membuat pegangan jadi putih di atas kartu putih sehingga
    // posisi scroll hilang — tema terang bawaan egui sendiri memakai
    // hitam untuk state ini. Kita samakan ke `on_surface` (gelap);
    // kontras di atas biru `primary` tetap terbaca untuk teks tombol
    // yang ditekan (huruf tebal 16px), dan teks selalu eksplisit pada
    // tombol buatan kita sehingga tidak terpengaruh.
    if !dark {
        visuals.widgets.active.fg_stroke.color = p.on_surface;
    }
    ctx.set_visuals(visuals);

    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "OpenSans".to_owned(),
        egui::FontData::from_static(include_bytes!("../../assets/fonts/OpenSans-Regular.ttf")),
    );
    fonts.font_data.insert(
        "OpenSans-Bold".to_owned(),
        egui::FontData::from_static(include_bytes!("../../assets/fonts/OpenSans-Bold.ttf")),
    );
    if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        fam.insert(0, "OpenSans-Bold".to_owned());
        fam.insert(0, "OpenSans".to_owned());
    }
    // Family eksplisit untuk teks tebal (jam Beranda): egui 0.29 tidak
    // memilih face bold otomatis dari `strong()`.
    fonts.families.insert(
        egui::FontFamily::Name("OpenSans-Bold".into()),
        vec!["OpenSans-Bold".to_owned()],
    );
    if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        fam.insert(0, "OpenSans".to_owned());
    }
    ctx.set_fonts(fonts);

    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(14.0, 8.0);
        s.spacing.interact_size = egui::vec2(38.0, 38.0);
        s.spacing.scroll.bar_width = 10.0;
        // Pegangan saat digeser tampil pudar (baku 0.6) sehingga
        // warnanya melebur ke latar; buat tampil penuh supaya posisi
        // scroll selalu terbaca.
        s.spacing.scroll.active_handle_opacity = 1.0;
        s.spacing.scroll.active_background_opacity = 0.6;
        s.text_styles.insert(
            egui::TextStyle::Heading,
            egui::FontId::new(20.0, egui::FontFamily::Proportional),
        );
        s.text_styles.insert(
            egui::TextStyle::Body,
            egui::FontId::new(16.0, egui::FontFamily::Proportional),
        );
        s.text_styles.insert(
            egui::TextStyle::Button,
            egui::FontId::new(16.0, egui::FontFamily::Proportional),
        );
    });
    p
}

/// Cat latar jendela solid token `bg` (Ravaa Bell tanpa gradien).
/// Dipanggil sekali per frame di `update()` gui.
pub fn paint_background(ctx: &egui::Context, p: &Palette) {
    let rect = ctx.available_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());
    painter.rect_filled(rect, 0.0, p.bg);
    // Tiruan "blur macOS" yang murah: gumpalan gradien lembut di atas
    // warna dasar (egui tidak punya backdrop-blur asli, dan window
    // tetap opaque). Hanya puluhan lingkaran vektor per frame —
    // tanpa tekstur/gambar, tambahan RAM/GPU-nya dapat diabaikan
    // dibanding rendering UI itu sendiri.
    let blob = |center: egui::Pos2, radius: f32, col: egui::Color32, peak_alpha: u8| {
        let steps = 24;
        for i in 0..steps {
            let t = i as f32 / steps as f32;
            let r = radius * (1.0 - t * 0.85);
            let a = peak_alpha / (steps as u8).max(1);
            let c = egui::Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), a);
            painter.circle_filled(center, r, c);
        }
    };
    blob(
        egui::pos2(rect.right() - 90.0, rect.top() + 50.0),
        340.0,
        p.primary_container,
        if p.dark { 36 } else { 70 },
    );
    blob(
        egui::pos2(rect.left() + 70.0, rect.bottom() - 40.0),
        300.0,
        p.teal,
        if p.dark { 22 } else { 40 },
    );
    blob(
        egui::pos2(rect.center().x, rect.top() - 120.0),
        260.0,
        p.accent,
        if p.dark { 18 } else { 30 },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rava_token_sesuai_design() {
        let d = rava_dark();
        assert_eq!(d.bg, egui::Color32::from_rgb(0x12, 0x13, 0x14));
        assert_eq!(d.nav, egui::Color32::from_rgb(0x19, 0x1a, 0x1b));
        assert_eq!(d.nav_muted, egui::Color32::from_rgb(0x8c, 0x8c, 0x8c));
        assert_eq!(d.accent, egui::Color32::from_rgb(0x48, 0xa0, 0xc7));
        assert_eq!(d.primary, egui::Color32::from_rgb(0x29, 0x7a, 0xa0));
        let v1 = rava_dark_v1();
        assert_eq!(v1.bg, egui::Color32::from_rgb(0x1a, 0x1c, 0x23));
        assert_eq!(v1.surface, egui::Color32::from_rgb(0x24, 0x26, 0x30));
        assert_eq!(v1.primary, egui::Color32::from_rgb(0x3b, 0x82, 0xf6));
        assert_eq!(v1.accent, egui::Color32::from_rgb(0x60, 0xa5, 0xfa));
        let l = rava_light();
        assert_eq!(l.bg, egui::Color32::from_rgb(0xf5, 0xf7, 0xfb));
        assert_eq!(l.surface, egui::Color32::from_rgb(0xff, 0xff, 0xff));
        assert_eq!(l.primary, egui::Color32::from_rgb(0x3b, 0x82, 0xf6));
    }

    /// Pegangan scroll diwarnai dari `text_color()` widget state aktif
    /// saat digeser; pada tema terang warnanya wajib gelap supaya
    /// posisi scroll tetap terbaca di atas kartu putih.
    #[test]
    fn tema_terang_state_aktif_memakai_teks_gelap() {
        let ctx = egui::Context::default();
        let p = apply(&ctx, "light", 1.0);
        let aktif = ctx.style().visuals.widgets.active.fg_stroke.color;
        assert_eq!(aktif, p.on_surface);
        assert_ne!(aktif, p.on_primary);
        // Tema gelap tetap memakai teks terang di atas biru.
        let ctx2 = egui::Context::default();
        let p2 = apply(&ctx2, "dark", 1.0);
        let aktif2 = ctx2.style().visuals.widgets.active.fg_stroke.color;
        assert_eq!(aktif2, p2.on_primary);
    }
}
