//! TIU Compressed PDF – Oberfläche.
// Unter Windows kein Konsolenfenster öffnen.
#![cfg_attr(windows, windows_subsystem = "windows")]

use tiu_compressed_pdf_gui::app::{APP_NAME, App, VERSION, WINDOW_TITLE};

fn main() -> eframe::Result {
    tiu_compressed_pdf_gui::open_files::install();
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title(format!("{WINDOW_TITLE} · v{VERSION}"))
        .with_inner_size([680.0, 620.0])
        .with_min_inner_size([480.0, 420.0])
        .with_drag_and_drop(true);
    // Fenster-/Dock-Icon in voller Auflösung (1024 px): macOS ersetzt damit zur
    // Laufzeit das Icon des App-Pakets – mit 256 px wirkte es im Dock hochskaliert.
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icon.png"))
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
