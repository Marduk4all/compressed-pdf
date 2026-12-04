//! Screenshots der Oberfläche (Deutsch und Englisch), wie bei TIU Audio Ducker.
//! Rendert die echte GUI ohne Fenster (egui_kittest + wgpu) und schreibt PNGs.
//!
//! Aufruf: cargo run --release -p tiu-compressed-pdf-gui --example screenshots -- [Zielordner]
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use egui_kittest::Harness;
use tiu_compressed_pdf_gui::app::{App, Entry, Status};
use tiu_compressed_pdf_gui::i18n::Lang;
use tiu_compressed_pdf_gui::theme;

fn main() {
    let out = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "docs/images".into()),
    );
    std::fs::create_dir_all(&out).unwrap();
    for (lang, tag) in [(Lang::De, "de"), (Lang::En, "en")] {
        for with_results in [false, true] {
            let mut h = Harness::builder()
                .with_size([680.0, if with_results { 700.0 } else { 560.0 }])
                .with_pixels_per_point(2.0)
                .wgpu()
                .with_accessibility_check(false)
                .build_eframe(move |cc| {
                    cc.egui_ctx.set_visuals(theme::visuals());
                    let mut app = App::with_config(
                        lang,
                        tiu_compressed_pdf_engine::profile("standard").unwrap(),
                    );
                    if with_results {
                        let e = |n: &str, s: Status| Entry {
                            input: PathBuf::from(format!("/scans/{n}")),
                            output: None,
                            status: s,
                        };
                        app.entries = vec![
                            e(
                                "sample-scan.jpg",
                                Status::Done {
                                    input: 2_203_167,
                                    output: 47_120,
                                    failed_pages: 0,
                                },
                            ),
                            e(
                                "invoice-scan.pdf",
                                Status::Done {
                                    input: 3_028_737,
                                    output: 278_782,
                                    failed_pages: 0,
                                },
                            ),
                            e("contract-2026.tif", Status::Running { pages: 4, done: 1 }),
                            e("photo-album.pdf", Status::Waiting),
                            e(
                                "protected.pdf",
                                Status::Failed(
                                    "unsupported format: PDF: encrypted with a password".into(),
                                ),
                            ),
                        ];
                    }
                    app
                });
            for _ in 0..4 {
                h.step();
            }
            let name = format!(
                "gui-{}-{tag}.png",
                if with_results { "result" } else { "start" }
            );
            h.render().unwrap().save(out.join(&name)).unwrap();
            println!("{}", out.join(name).display());
        }
    }
}
