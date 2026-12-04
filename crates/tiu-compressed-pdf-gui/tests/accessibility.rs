//! Barrierefreiheit (FRAMEWORK.md §6): Jedes Bedienelement hat einen Namen für
//! Screenreader (AccessKit). egui_kittest prüft das bei jedem Schritt und bricht sonst ab.
//! Geprüft wird in beiden Sprachen: Hauptfenster mit Ergebnisliste und der Dialog
//! „Alle Parameter“ mit allen Gruppen aufgeklappt.
//! Herkunft: Framework-Vorlage `vorlagen/gui/accessibility-test.rs` (aus TIU Audio Ducker).
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use tiu_compressed_pdf_gui::app::{App, Entry, Status};
use tiu_compressed_pdf_gui::i18n::Lang;

fn harness(lang: Lang) -> Harness<'static, App> {
    Harness::builder()
        .with_size(egui::vec2(760.0, 3000.0))
        .allow_missing_glyphs()
        .build_eframe(move |_cc| {
            let mut app = App::with_config(
                lang,
                tiu_compressed_pdf_engine::profile("standard").unwrap(),
            );
            // Ergebnisliste mit allen Zuständen, damit auch deren Elemente geprüft werden
            let e = |n: &str, status: Status| Entry {
                input: PathBuf::from(format!("/scans/{n}")),
                output: None,
                status,
            };
            app.entries = vec![
                e(
                    "a.pdf",
                    Status::Done {
                        input: 3_000_000,
                        output: 280_000,
                        failed_pages: 0,
                    },
                ),
                e("b.tif", Status::Running { pages: 4, done: 1 }),
                e("c.pdf", Status::Waiting),
                e("d.pdf", Status::Failed("encrypted".into())),
            ];
            app
        })
}

#[test]
fn every_control_has_an_accessible_name() {
    for lang in [Lang::En, Lang::De] {
        let mut h = harness(lang);
        h.run_steps(2);
        // Stichproben im Hauptfenster
        for label in [
            lang.t("Dateien laden …", "Load files …"),
            "Website",
            "DE",
            "EN",
        ] {
            assert!(
                h.query_all_by_label(label).next().is_some(),
                "{lang:?}: {label} nicht sichtbar"
            );
        }
        // Dialog „Alle Parameter“ öffnen und alle Gruppen aufklappen
        h.get_by_label(lang.t("Alle Parameter …", "All parameters …"))
            .click();
        h.run_steps(2);
        loop {
            let closed = h
                .query_all(egui_kittest::kittest::by())
                .find(|n| n.accesskit_node().data().is_expanded() == Some(false));
            let Some(node) = closed else { break };
            node.click();
            h.run_steps(2);
        }
        h.run_steps(2);
        for label in [
            lang.t("Profil neu laden", "Reload profile"),
            lang.t("Übernehmen", "Apply"),
        ] {
            assert!(
                h.query_all_by_label(label).next().is_some(),
                "{lang:?}: {label} nicht sichtbar"
            );
        }
    }
}
