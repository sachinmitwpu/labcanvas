//! Shared colours, fonts and widget styling.

use egui::{Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Visuals};

pub const ACCENT: Color32 = Color32::from_rgb(46, 107, 246);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(232, 240, 255);
pub const TEXT: Color32 = Color32::from_rgb(23, 32, 48);
pub const SUBTLE: Color32 = Color32::from_rgb(100, 116, 139);
pub const MUTED: Color32 = Color32::from_rgb(148, 158, 172);
pub const BORDER: Color32 = Color32::from_rgb(226, 232, 243);
pub const BORDER_SOFT: Color32 = Color32::from_rgb(236, 240, 247);
pub const PANEL: Color32 = Color32::from_rgb(255, 255, 255);
pub const CANVAS_BG: Color32 = Color32::from_rgb(238, 241, 246);
pub const SOFT: Color32 = Color32::from_rgb(246, 248, 252);
pub const HOVER: Color32 = Color32::from_rgb(239, 243, 251);
pub const PINK: Color32 = Color32::from_rgb(236, 72, 153);

pub const INTER: &[u8] = include_bytes!("../assets/fonts/Inter.ttf");

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "inter".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(INTER)),
    );
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "inter".to_owned());
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style_of(egui::Theme::Light)).clone();
    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(19.0, FontFamily::Proportional),
    );
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(13.0, FontFamily::Proportional));
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(13.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(11.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(12.0, FontFamily::Monospace),
    );

    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.interact_size.y = 26.0;
    style.spacing.scroll.bar_width = 7.0;
    style.spacing.scroll.floating = true;

    let v = &mut style.visuals;
    *v = Visuals::light();
    v.override_text_color = Some(TEXT);
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.faint_bg_color = SOFT;
    v.extreme_bg_color = Color32::from_rgb(252, 253, 255);
    v.selection.bg_fill = ACCENT.gamma_multiply(0.22);
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.hyperlink_color = ACCENT;
    v.window_corner_radius = CornerRadius::same(14);
    v.menu_corner_radius = CornerRadius::same(10);
    v.widgets.noninteractive.bg_fill = PANEL;
    v.widgets.noninteractive.weak_bg_fill = SOFT;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    v.widgets.inactive.bg_fill = Color32::from_rgb(243, 246, 251);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(243, 246, 251);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.inactive.corner_radius = CornerRadius::same(8);

    v.widgets.hovered.bg_fill = HOVER;
    v.widgets.hovered.weak_bg_fill = HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(198, 212, 240));
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.hovered.corner_radius = CornerRadius::same(8);

    v.widgets.active.bg_fill = ACCENT_SOFT;
    v.widgets.active.weak_bg_fill = ACCENT_SOFT;
    v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    v.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);
    v.widgets.active.corner_radius = CornerRadius::same(8);

    v.widgets.open.bg_fill = HOVER;
    v.widgets.open.weak_bg_fill = HOVER;
    v.widgets.open.bg_stroke = Stroke::new(1.0, BORDER);
    v.widgets.open.corner_radius = CornerRadius::same(8);

    v.window_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(40),
    };
    v.popup_shadow = egui::epaint::Shadow {
        offset: [0, 4],
        blur: 16,
        spread: 0,
        color: Color32::from_black_alpha(30),
    };

    ctx.set_style_of(egui::Theme::Light, style);
    ctx.set_theme(egui::ThemePreference::Light);
}

/// A small filled button used all over the editor chrome.
pub fn chip(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    let text =
        egui::RichText::new(label)
            .size(12.0)
            .color(if selected { Color32::WHITE } else { TEXT });
    let mut button = egui::Button::new(text)
        .corner_radius(CornerRadius::same(20))
        .min_size(egui::vec2(0.0, 24.0));
    if selected {
        button = button.fill(ACCENT).stroke(Stroke::NONE);
    }
    ui.add(button)
}
