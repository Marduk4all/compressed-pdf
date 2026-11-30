//! Hauptfenster: großes Drop-Feld (bzw. „Dateien laden …“), Profilwahl,
//! Ergebnisliste, Abbrechen. Aufbau wie Leveled Audio / Ducked Audio.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

use compressed_pdf_core::{CancelToken, Config};
use compressed_pdf_engine::{Engine, ProgressEvent, compressed_path};
use eframe::egui::{self, RichText, Stroke};

use crate::header;
use crate::i18n::{Lang, profile_label};
use crate::settings::{self, Dialog};
use crate::theme::{self, section};

pub const APP_NAME: &str = "Compressed PDF";
/// Programmversion aus Cargo.toml, in Kopfzeile und Fenstertitel.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Fenstertitel: Programmname plus Verfahren, damit sofort erkennbar ist, dass
/// nicht nur die Auflösung reduziert wird.
pub const WINDOW_TITLE: &str = "Compressed PDF – Smart MRC Compression";
/// Projekt-Website (GitHub Pages).
pub const WEBSITE: &str = "https://marduk4all.github.io/compressed-pdf/";
const EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "tif", "tiff", "pdf"];

pub enum Status {
    Waiting,
    Running {
        pages: usize,
        done: usize,
    },
    Done {
        input: u64,
        output: u64,
        failed_pages: usize,
    },
    Failed(String),
    Cancelled,
}

pub struct Entry {
    pub input: PathBuf,
    pub output: Option<PathBuf>,
    pub status: Status,
}

/// Nachrichten des Arbeits-Threads.
enum Msg {
    Started(usize, usize),
    PageDone(usize),
    Finished(usize, Result<(PathBuf, u64, u64, usize), String>),
    BatchDone,
}

pub struct App {
    pub lang: Lang,
    pub config: Config,
    pub entries: Vec<Entry>,
    rx: Option<Receiver<Msg>>,
    cancel: CancelToken,
    dialog: Dialog,
    notice: Option<String>,
    /// Flaggen der Sprachumschaltung (beim ersten Frame geladen).
    flags: Option<[egui::TextureHandle; 2]>,
    /// Programm-Icon für die Kopfzeile, exakt für die Pixeldichte (Wert 0)
    /// verkleinert; bei anderer Pixeldichte neu erzeugt.
    logo: Option<(f32, egui::TextureHandle)>,
}

fn supported(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// Ordner werden (nicht rekursiv) nach unterstützten Dateien durchsucht.
/// Bereits erzeugte `-compressed`-Dateien werden übersprungen.
pub fn expand_inputs(paths: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for p in paths {
        if p.is_dir() {
            if let Ok(rd) = std::fs::read_dir(&p) {
                let mut v: Vec<PathBuf> = rd
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|f| f.is_file() && supported(f))
                    .collect();
                v.sort();
                out.extend(v);
            }
        } else if supported(&p) {
            out.push(p);
        }
    }
    out.retain(|p| {
        !p.file_stem()
            .is_some_and(|s| s.to_string_lossy().contains("-compressed"))
    });
    out
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(theme::visuals());
        crate::open_files::set_context(&cc.egui_ctx);
        Self::with_config(Lang::default_lang(), settings::load())
    }

    /// Ohne gespeicherte Einstellungen (Tests, Screenshots).
    pub fn with_config(lang: Lang, config: Config) -> Self {
        App {
            lang,
            config,
            entries: Vec::new(),
            rx: None,
            cancel: CancelToken::new(),
            dialog: Dialog::new(),
            notice: None,
            flags: None,
            logo: None,
        }
    }

    pub fn running(&self) -> bool {
        self.rx.is_some()
    }

    /// Fügt Dateien hinzu und startet die Verarbeitung, falls sie nicht läuft.
    pub fn add_files(&mut self, ctx: &egui::Context, paths: impl IntoIterator<Item = PathBuf>) {
        let paths: Vec<PathBuf> = paths.into_iter().collect();
        let n_given = paths.len();
        let files = expand_inputs(paths);
        self.notice = (files.is_empty() && n_given > 0).then(|| {
            self.lang
                .t(
                    "Keine unterstützten Dateien (PNG, JPEG, TIFF, PDF).",
                    "No supported files (PNG, JPEG, TIFF, PDF).",
                )
                .to_string()
        });
        for f in files {
            self.entries.push(Entry {
                input: f,
                output: None,
                status: Status::Waiting,
            });
        }
        if !self.running() {
            self.start(ctx);
        }
    }

    fn start(&mut self, ctx: &egui::Context) {
        let jobs: Vec<(usize, PathBuf)> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| matches!(e.status, Status::Waiting))
            .map(|(i, e)| (i, e.input.clone()))
            .collect();
        if jobs.is_empty() {
            return;
        }
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.cancel = CancelToken::new();
        let (cancel, cfg, ctx) = (self.cancel.clone(), self.config.clone(), ctx.clone());
        std::thread::spawn(move || worker(cfg, jobs, tx, cancel, ctx));
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.rx else { return };
        let mut done = false;
        while let Ok(m) = rx.try_recv() {
            match m {
                Msg::Started(i, pages) => {
                    self.entries[i].status = Status::Running { pages, done: 0 }
                }
                Msg::PageDone(i) => {
                    if let Status::Running { done, .. } = &mut self.entries[i].status {
                        *done += 1;
                    }
                }
                Msg::Finished(i, r) => {
                    self.entries[i].status = match r {
                        Ok((out, input, output, failed_pages)) => {
                            self.entries[i].output = Some(out);
                            Status::Done {
                                input,
                                output,
                                failed_pages,
                            }
                        }
                        Err(e) if e == "cancelled" => Status::Cancelled,
                        Err(e) => Status::Failed(e),
                    }
                }
                Msg::BatchDone => done = true,
            }
        }
        if done {
            self.rx = None;
            let cancelled = self.cancel.is_cancelled();
            for e in &mut self.entries {
                if matches!(e.status, Status::Running { .. })
                    || (cancelled && matches!(e.status, Status::Waiting))
                {
                    e.status = Status::Cancelled;
                }
            }
            if !cancelled {
                self.start(ctx); // während der Verarbeitung hinzugefügte Dateien
            }
        }
    }

    fn pick_files(&mut self, ctx: &egui::Context) {
        let l = self.lang;
        if let Some(files) = rfd::FileDialog::new()
            .set_title(l.t("Dateien laden", "Load files"))
            .add_filter(l.t("Bilder und PDFs", "Images and PDFs"), &EXTENSIONS)
            .pick_files()
        {
            self.add_files(ctx, files);
        }
    }

    fn ui_drop_zone(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        let ctx = ui.ctx().clone();
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let width = ui.available_width();
        let frame = egui::Frame::new()
            .fill(if hovering {
                theme::DROP_HOVER
            } else {
                theme::DROP
            })
            .stroke(Stroke::new(
                if hovering { 3.0 } else { 2.0 },
                if hovering {
                    theme::ACCENT
                } else {
                    theme::ACCENT.gamma_multiply(0.45)
                },
            ))
            .corner_radius(egui::CornerRadius::same(14))
            .inner_margin(egui::Margin::symmetric(16, 22));
        let resp = frame
            .show(ui, |ui| {
                ui.set_min_width(width - 36.0);
                ui.set_min_height(170.0);
                ui.vertical_centered(|ui| {
                    ui.add_space(6.0);
                    drop_icon(ui);
                    ui.label(
                        RichText::new(if hovering {
                            l.t("Jetzt loslassen", "Release to add")
                        } else {
                            l.t(
                                "PDFs und Bilder hierher ziehen",
                                "Drop PDFs and images here",
                            )
                        })
                        .size(20.0)
                        .strong()
                        .color(theme::ACCENT),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(l.t(
                            "Gescannte PDFs, PNG, JPEG, TIFF · auch ganze Ordner",
                            "Scanned PDFs, PNG, JPEG, TIFF · whole folders too",
                        ))
                        .weak(),
                    );
                    ui.add_space(10.0);
                    if ui
                        .add(theme::primary_button(
                            l.t("Dateien laden …", "Load files …"),
                            true,
                        ))
                        .clicked()
                    {
                        self.pick_files(&ctx);
                    }
                });
            })
            .response;
        let resp = resp
            .interact(egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            self.pick_files(&ctx);
        }
        ui.add_space(4.0);
        ui.label(RichText::new(l.t("Ergebnis: <Name>-compressed.pdf neben der Originaldatei – das Original bleibt unverändert.", "Result: <name>-compressed.pdf next to the original – the original stays untouched.")).small().weak());
        if let Some(n) = &self.notice {
            ui.colored_label(theme::WARN, n);
        }
    }

    fn ui_settings(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        ui.horizontal(|ui| {
            // Beschriftung als Screenreader-Name der Auswahl (labelled_by)
            let label = ui.label(l.t("Profil", "Profile"));
            let current = self.config.profile.clone().unwrap_or_default();
            let mut chosen = current.clone();
            egui::ComboBox::from_id_salt("main_profile")
                .width(300.0)
                .selected_text(profile_label(l, &current))
                .show_ui(ui, |ui| {
                    for p in compressed_pdf_engine::PROFILES {
                        ui.selectable_value(&mut chosen, p.to_string(), profile_label(l, p));
                    }
                })
                .response
                .labelled_by(label.id);
            if chosen != current
                && let Ok(c) = compressed_pdf_engine::profile(&chosen)
            {
                if let Err(e) = settings::save(&c) {
                    self.notice = Some(e);
                }
                self.config = c;
            }
            if ui
                .button(l.t("Alle Parameter …", "All parameters …"))
                .clicked()
            {
                self.dialog.open_with(&self.config);
            }
        });
    }

    fn ui_results(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        egui::Grid::new("files")
            .striped(true)
            .num_columns(2)
            .spacing([16.0, 6.0])
            .show(ui, |ui| {
                for e in &self.entries {
                    let name = e
                        .input
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    ui.label(name).on_hover_text(e.input.display().to_string());
                    match &e.status {
                        Status::Waiting => {
                            ui.weak(l.t("wartet", "waiting"));
                        }
                        Status::Running { pages, done } => {
                            let f = if *pages > 0 {
                                *done as f32 / *pages as f32
                            } else {
                                0.0
                            };
                            ui.add(
                                egui::ProgressBar::new(f)
                                    .desired_width(240.0)
                                    .fill(theme::ACCENT2)
                                    .text(
                                        RichText::new(format!(
                                            "{} {done}/{pages}",
                                            l.t("Seite", "page")
                                        ))
                                        .color(egui::Color32::WHITE),
                                    ),
                            );
                        }
                        Status::Done {
                            input,
                            output,
                            failed_pages,
                        } => {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(l.t("fertig", "done"))
                                        .color(theme::OK)
                                        .strong(),
                                );
                                let r =
                                    ui.label(format!("{} -> {}", human(*input), human(*output)));
                                if let Some(o) = &e.output {
                                    r.on_hover_text(o.display().to_string());
                                }
                                ui.label(
                                    RichText::new(format!(
                                        "{:.1}×",
                                        *input as f64 / (*output).max(1) as f64
                                    ))
                                    .strong()
                                    .color(theme::ACCENT),
                                );
                                if *failed_pages > 0 {
                                    ui.colored_label(
                                        theme::WARN,
                                        format!(
                                            "{failed_pages} {}",
                                            l.t("Seite(n) fehlgeschlagen", "page(s) failed")
                                        ),
                                    );
                                }
                            });
                        }
                        Status::Failed(m) => {
                            ui.colored_label(
                                theme::ERROR,
                                format!("{} {m}", l.t("Fehler:", "Error:")),
                            );
                        }
                        Status::Cancelled => {
                            ui.weak(l.t("abgebrochen", "cancelled"));
                        }
                    }
                    ui.end_row();
                }
            });
    }

    fn ui_bar(&mut self, ui: &mut egui::Ui) {
        let l = self.lang;
        ui.horizontal(|ui| {
            let total = self.entries.len();
            let done: Vec<(u64, u64)> = self
                .entries
                .iter()
                .filter_map(|e| {
                    if let Status::Done { input, output, .. } = e.status {
                        Some((input, output))
                    } else {
                        None
                    }
                })
                .collect();
            let (i, o) = done.iter().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
            let text = if total == 0 {
                l.t("Bereit.", "Ready.").to_string()
            } else {
                format!(
                    "{} {} / {total}   ·   {} -> {}",
                    l.t("Fertig:", "Done:"),
                    done.len(),
                    human(i),
                    human(o)
                )
            };
            ui.label(RichText::new(text).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.running() {
                    if ui
                        .add(theme::primary_button(l.t("Abbrechen", "Cancel"), true))
                        .clicked()
                    {
                        self.cancel.cancel();
                    }
                    ui.spinner();
                } else if total > 0 && ui.button(l.t("Liste leeren", "Clear list")).clicked() {
                    self.entries.clear();
                    self.notice = None;
                }
            });
        });
    }
}

fn worker(
    cfg: Config,
    jobs: Vec<(usize, PathBuf)>,
    tx: Sender<Msg>,
    cancel: CancelToken,
    ctx: egui::Context,
) {
    let send = |m: Msg| {
        let _ = tx.send(m);
        ctx.request_repaint();
    };
    match Engine::new(cfg) {
        Err(e) => {
            for (i, _) in &jobs {
                send(Msg::Finished(*i, Err(e.to_string())));
            }
        }
        Ok(engine) => {
            for (i, input) in jobs {
                if cancel.is_cancelled() {
                    break;
                }
                let out = compressed_path(&input);
                let (tx2, ctx2) = (tx.clone(), ctx.clone());
                let progress = move |ev: ProgressEvent| {
                    let m = match ev {
                        ProgressEvent::FileStarted { pages, .. } => Msg::Started(i, pages),
                        ProgressEvent::PageDone { .. } | ProgressEvent::PageFailed { .. } => {
                            Msg::PageDone(i)
                        }
                    };
                    let _ = tx2.send(m);
                    ctx2.request_repaint();
                };
                let r = engine
                    .compress_file(&input, &out, &progress, &cancel)
                    .map(|rep| {
                        (
                            rep.output.clone(),
                            rep.input_bytes,
                            rep.output_bytes,
                            rep.failed.len(),
                        )
                    })
                    .map_err(|e| e.to_string());
                send(Msg::Finished(i, r));
            }
        }
    }
    send(Msg::BatchDone);
}

/// Pfeil in eine Ablage (gezeichnet, unabhängig von Emoji-Schriften).
fn drop_icon(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(56.0, 50.0), egui::Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    let s = Stroke::new(4.0, theme::ACCENT);
    p.line_segment(
        [
            egui::pos2(c.x, rect.top() + 2.0),
            egui::pos2(c.x, c.y + 6.0),
        ],
        s,
    );
    p.add(egui::Shape::convex_polygon(
        vec![
            egui::pos2(c.x - 12.0, c.y - 2.0),
            egui::pos2(c.x + 12.0, c.y - 2.0),
            egui::pos2(c.x, c.y + 12.0),
        ],
        theme::ACCENT,
        Stroke::NONE,
    ));
    let (y, x0, x1) = (rect.bottom() - 4.0, rect.left() + 6.0, rect.right() - 6.0);
    p.line_segment([egui::pos2(x0, y - 12.0), egui::pos2(x0, y)], s);
    p.line_segment([egui::pos2(x0, y), egui::pos2(x1, y)], s);
    p.line_segment([egui::pos2(x1, y), egui::pos2(x1, y - 12.0)], s);
}

fn human(b: u64) -> String {
    if b >= 1 << 20 {
        format!("{:.1} MB", b as f64 / (1 << 20) as f64)
    } else {
        format!("{:.0} KB", b as f64 / 1024.0)
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll(&ctx);
        // Auf das Programm-Icon gezogen / per Kommandozeile übergeben.
        let opened = crate::open_files::take();
        if !opened.is_empty() {
            self.add_files(&ctx, opened);
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        if !dropped.is_empty() {
            self.add_files(&ctx, dropped);
        }
        if let Some(cfg) = self.dialog.show(&ctx, self.lang) {
            self.config = cfg;
        }
        let bar = egui::Frame::side_top_panel(ui.style())
            .fill(theme::BAR)
            .stroke(Stroke::new(1.0, theme::ACCENT.gamma_multiply(0.35)));
        egui::Panel::bottom("bar")
            .min_size(52.0)
            .frame(bar)
            .show(ui, |ui| {
                ui.add_space(6.0);
                self.ui_bar(ui);
                ui.add_space(6.0);
            });
        let l = self.lang;
        egui::Panel::top("top").show(ui, |ui| {
            ui.horizontal(|ui| {
                // Kopfzeile nach FRAMEWORK.md §6: Icon 56 pt, fetter Titel 28 pt mit
                // Version daneben, Untertitel in eigener Zeile darunter.
                // Das 1024-px-Original wird einmal exakt auf die Bildschirmpixel
                // verkleinert und 1:1 mit „nächstes Pixel“ angezeigt – weder
                // GPU-Skalierung noch Mipmaps; linear gefiltert verwischte eine
                // Bruchteil-Position das Icon.
                const ICON_PT: f32 = 56.0;
                let ppp = ui.ctx().pixels_per_point();
                if self.logo.as_ref().is_none_or(|(p, _)| *p != ppp) {
                    let px = (ICON_PT * ppp).round().max(1.0) as usize;
                    let img = header::icon_image(px);
                    self.logo = Some((ppp, ui.ctx().load_texture("app-icon", img, egui::TextureOptions::NEAREST)));
                }
                if let Some((_, tex)) = self.logo.as_ref() {
                    ui.add(egui::Image::new(tex).fit_to_exact_size(tex.size_vec2() / ppp));
                }
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.horizontal(|ui| {
                        header::bold_text(ui, APP_NAME, 28.0, theme::ACCENT);
                        // Programmversion, klein neben dem Namen
                        ui.label(RichText::new(format!("v{VERSION}")).small().weak())
                            .on_hover_text(l.t("Programmversion", "Program version"));
                    });
                    ui.label(
                        RichText::new(l.t("Intelligente MRC-Kompression", "Smart MRC compression"))
                            .size(15.0)
                            .strong()
                            .color(theme::ACCENT2),
                    )
                    .on_hover_text(l.t(
                        "MRC (Mixed Raster Content, ITU-T T.44): Jede Seite wird analysiert und in Ebenen zerlegt – \
                         scharfe Textmaske in voller Auflösung (verlustfrei, JBIG2/CCITT G4), Textfarben und ein \
                         bereinigter Hintergrund mit Bildern (JPEG, reduzierte Auflösung). Text bleibt scharf, \
                         die Datei wird ein Vielfaches kleiner.",
                        "MRC (Mixed Raster Content, ITU-T T.44): every page is analysed and split into layers – \
                         a sharp full-resolution text mask (lossless, JBIG2/CCITT G4), text colors and a cleaned \
                         background with images (JPEG, reduced resolution). Text stays sharp while the file \
                         becomes many times smaller.",
                    ));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let flags = self.flags.get_or_insert_with(|| {
                        let opts = egui::TextureOptions::LINEAR;
                        [
                            ui.ctx().load_texture("flag-de", crate::flags::image(Lang::De, 36), opts),
                            ui.ctx().load_texture("flag-en", crate::flags::image(Lang::En, 36), opts),
                        ]
                    });
                    for (lang, label, tip, tex) in
                        [(Lang::De, "DE", "Deutsch", &flags[0]), (Lang::En, "EN", "English", &flags[1])]
                    {
                        let h = 12.0;
                        let img = egui::Image::new(tex)
                            .fit_to_exact_size(egui::vec2(h * crate::flags::aspect(lang), h))
                            .corner_radius(2.0);
                        if ui.add(egui::Button::selectable(self.lang == lang, (img, label))).on_hover_text(tip).clicked() {
                            self.lang = lang;
                        }
                    }
                    ui.separator();
                    // Deutsche Seite unter /de/, englische unter der Wurzel.
                    let url = match self.lang {
                        Lang::De => format!("{WEBSITE}de/"),
                        Lang::En => WEBSITE.to_string(),
                    };
                    ui.hyperlink_to(RichText::new("Website").color(theme::ACCENT), &url).on_hover_text(&url);
                });
            });
        });
        let l = self.lang;
        egui::CentralPanel::default_margins().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                section(ui, "1", l.t("Dateien", "Files"));
                self.ui_drop_zone(ui);
                ui.separator();
                section(ui, "2", l.t("Einstellungen", "Settings"));
                ui.add_enabled_ui(!self.running(), |ui| self.ui_settings(ui));
                if !self.entries.is_empty() {
                    ui.separator();
                    section(ui, "3", l.t("Ergebnis", "Result"));
                    self.ui_results(ui);
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_folders_and_filters() {
        let dir = std::env::temp_dir().join(format!("cpdf-gui-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["a.pdf", "b.JPG", "c.txt", "a-compressed.pdf"] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        let got = expand_inputs([
            dir.clone(),
            PathBuf::from("/x/scan.tif"),
            PathBuf::from("/x/notes.docx"),
        ]);
        let names: Vec<String> = got
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["a.pdf", "b.JPG", "scan.tif"]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
