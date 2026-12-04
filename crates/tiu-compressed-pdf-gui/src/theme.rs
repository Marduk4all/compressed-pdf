//! Farben und Abschnittsköpfe – gleicher Aufbau wie TIU Audio Leveler und TIU
//! Audio Ducker (eigene Projekte, MIT OR Apache-2.0), hier mit roter Palette.

use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};

/// Karmin (Icon oben).
pub const ACCENT: Color32 = Color32::from_rgb(0xB7, 0x1C, 0x2C);
/// Zinnober (Icon unten).
pub const ACCENT2: Color32 = Color32::from_rgb(0xE8, 0x5D, 0x3A);
pub const OK: Color32 = Color32::from_rgb(0x1B, 0x8A, 0x4B);
pub const WARN: Color32 = Color32::from_rgb(0xD9, 0x8A, 0x0E);
pub const ERROR: Color32 = Color32::from_rgb(0x8E, 0x14, 0x1E);
/// Hintergrund der unteren Leiste.
pub const BAR: Color32 = Color32::from_rgb(0xFB, 0xE9, 0xE8);
/// Hintergrund des Drop-Felds.
pub const DROP: Color32 = Color32::from_rgb(0xFD, 0xF1, 0xF0);
/// Drop-Feld, während Dateien darüber gezogen werden.
pub const DROP_HOVER: Color32 = Color32::from_rgb(0xF8, 0xD6, 0xD2);

pub fn visuals() -> Visuals {
    let mut v = Visuals::light();
    v.panel_fill = Color32::from_rgb(0xFC, 0xF7, 0xF7);
    v.window_fill = Color32::WHITE;
    v.faint_bg_color = Color32::from_rgb(0xFA, 0xEE, 0xED);
    v.extreme_bg_color = Color32::WHITE;
    v.hyperlink_color = ACCENT;
    v.error_fg_color = ERROR;
    v.warn_fg_color = WARN;
    v.selection.bg_fill = Color32::from_rgb(0xF3, 0xC5, 0xC2);
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    let r = CornerRadius::same(6);
    let w = &mut v.widgets;
    w.inactive.weak_bg_fill = Color32::from_rgb(0xF6, 0xDF, 0xDD);
    w.inactive.bg_fill = Color32::from_rgb(0xF0, 0xCF, 0xCC);
    w.hovered.weak_bg_fill = Color32::from_rgb(0xF2, 0xD2, 0xCF);
    w.hovered.bg_fill = Color32::from_rgb(0xEB, 0xBA, 0xB5);
    w.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
    w.active.weak_bg_fill = Color32::from_rgb(0xE4, 0x9E, 0x98);
    w.active.bg_fill = ACCENT;
    w.active.bg_stroke = Stroke::new(1.0, ACCENT);
    for s in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        s.corner_radius = r;
    }
    v.slider_trailing_fill = true;
    v
}

/// Abschnittsüberschrift mit farbiger Nummer.
pub fn section(ui: &mut egui::Ui, nr: &str, title: &str) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        egui::Frame::new()
            .fill(ACCENT)
            .corner_radius(CornerRadius::same(11))
            .inner_margin(egui::Margin::symmetric(7, 1))
            .show(ui, |ui| {
                ui.label(egui::RichText::new(nr).strong().color(Color32::WHITE));
            });
        ui.label(egui::RichText::new(title).heading().strong().color(ACCENT));
    });
    ui.add_space(2.0);
}

/// Hauptknopf (Karmin, weiße Schrift), wenn aktiv.
pub fn primary_button(text: &str, enabled: bool) -> egui::Button<'static> {
    let label = egui::RichText::new(text.to_string()).strong().size(15.0);
    let b = if enabled {
        egui::Button::new(label.color(Color32::WHITE)).fill(ACCENT)
    } else {
        egui::Button::new(label)
    };
    b.min_size([150.0, 32.0].into())
        .corner_radius(CornerRadius::same(8))
}
