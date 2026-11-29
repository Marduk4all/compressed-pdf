//! Compressed PDF – Oberfläche.
// Unter Windows kein Konsolenfenster öffnen.
#![cfg_attr(windows, windows_subsystem = "windows")]

use compressed_pdf_gui::app::{APP_NAME, App, WINDOW_TITLE};

fn main() -> eframe::Result {
    compressed_pdf_gui::open_files::install();
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title(WINDOW_TITLE)
        .with_inner_size([680.0, 620.0])
        .with_min_inner_size([480.0, 420.0])
        .with_drag_and_drop(true);
    if let Ok(icon) =
        eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icon-256.png"))
    {
        viewport = viewport.with_icon(icon);
    }
    eframe::run_native(
        APP_NAME,
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
