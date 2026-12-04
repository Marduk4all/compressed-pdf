//! Persistent settings and the settings dialog (generic config editor).

use std::path::PathBuf;

use eframe::egui;
use tiu_compressed_pdf_core::Config;

use crate::i18n::Lang;
use crate::theme;

/// `~/.config/tiu-compressed-pdf/settings.toml` (Linux), `~/Library/Application Support/tiu-compressed-pdf/…`
/// (macOS), `%APPDATA%\tiu-compressed-pdf\…` (Windows).
pub fn settings_path() -> Option<PathBuf> {
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    };
    base.map(|b| b.join("tiu-compressed-pdf").join("settings.toml"))
}

pub fn load() -> Config {
    settings_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| Config::from_toml(&t).ok())
        .or_else(|| tiu_compressed_pdf_engine::profile("standard").ok())
        .unwrap_or_default()
}

pub fn save(cfg: &Config) -> Result<(), String> {
    let p = settings_path().ok_or("no configuration directory")?;
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&p, cfg.to_toml().map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// State of the open settings window.
pub struct Dialog {
    pub open: bool,
    profile: String,
    /// Editable copy as JSON; stage `params` are edited as JSON text.
    value: serde_json::Value,
    params_text: Vec<(String, String)>,
    message: Option<(bool, String)>,
    stages: Vec<(&'static str, Vec<&'static str>)>,
}

impl Default for Dialog {
    fn default() -> Self {
        Self::new()
    }
}

impl Dialog {
    pub fn new() -> Self {
        Dialog {
            open: false,
            profile: String::new(),
            value: serde_json::Value::Null,
            params_text: Vec::new(),
            message: None,
            stages: tiu_compressed_pdf_engine::registry().listing(),
        }
    }

    pub fn open_with(&mut self, cfg: &Config) {
        self.open = true;
        self.message = None;
        self.load_config(cfg);
    }

    pub fn load_config(&mut self, cfg: &Config) {
        self.profile = cfg.profile.clone().unwrap_or_else(|| "standard".into());
        self.value = serde_json::to_value(cfg).unwrap_or_default();
        self.params_text.clear();
        collect_params(&self.value, "", &mut self.params_text);
    }

    fn build_config(&self) -> Result<Config, String> {
        let mut v = self.value.clone();
        for (path, text) in &self.params_text {
            let parsed: serde_json::Value = if text.trim().is_empty() {
                serde_json::Value::Null
            } else {
                serde_json::from_str(text).map_err(|e| format!("{path}.params: {e}"))?
            };
            if let Some(o) = pointer_mut(&mut v, path).and_then(|slot| slot.as_object_mut()) {
                if parsed.is_null() {
                    o.remove("params");
                } else {
                    o.insert("params".into(), parsed);
                }
            }
        }
        let cfg = Config::from_json(&v.to_string()).map_err(|e| e.to_string())?;
        // Validate stage names and parameters by building the pipeline.
        tiu_compressed_pdf_engine::Engine::new(cfg.clone()).map_err(|e| e.to_string())?;
        Ok(cfg)
    }

    /// Shows the window; returns a new configuration when the user applied one.
    pub fn show(&mut self, ctx: &egui::Context, l: Lang) -> Option<Config> {
        if !self.open {
            return None;
        }
        let mut applied = None;
        let mut open = self.open;
        egui::Window::new(l.t("Alle Parameter", "All parameters"))
            .open(&mut open)
            .default_width(520.0)
            .vscroll(true)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let label = ui.label(l.t("Profil", "Profile"));
                    let before = self.profile.clone();
                    egui::ComboBox::from_id_salt("profile")
                        .selected_text(&self.profile)
                        .show_ui(ui, |ui| {
                            for p in tiu_compressed_pdf_engine::PROFILES {
                                ui.selectable_value(&mut self.profile, p.to_string(), *p);
                            }
                        })
                        .response
                        .labelled_by(label.id);
                    if (self.profile != before
                        || ui
                            .button(l.t("Profil neu laden", "Reload profile"))
                            .clicked())
                        && let Ok(c) = tiu_compressed_pdf_engine::profile(&self.profile)
                    {
                        self.load_config(&c);
                        self.message = None;
                    }
                });
                ui.separator();
                egui::CollapsingHeader::new(l.t("Parameter", "Parameters"))
                    .default_open(true)
                    .show(ui, |ui| {
                        let stages = self.stages.clone();
                        edit_tree(ui, "", &mut self.value, &mut self.params_text, &stages);
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(l.t("Übernehmen", "Apply")).clicked() {
                        match self.build_config() {
                            Ok(c) => {
                                self.message = Some(match save(&c) {
                                    Ok(()) => (true, l.t("Gespeichert.", "Saved.").to_string()),
                                    Err(e) => (false, e),
                                });
                                applied = Some(c);
                            }
                            Err(e) => self.message = Some((false, e)),
                        }
                    }
                    if ui
                        .button(l.t("Aus Datei laden …", "Load from file …"))
                        .clicked()
                        && let Some(p) = rfd::FileDialog::new()
                            .add_filter("TOML", &["toml"])
                            .pick_file()
                    {
                        match std::fs::read_to_string(&p)
                            .map_err(|e| e.to_string())
                            .and_then(|t| Config::from_toml(&t).map_err(|e| e.to_string()))
                        {
                            Ok(c) => self.load_config(&c),
                            Err(e) => self.message = Some((false, e)),
                        }
                    }
                    if ui
                        .button(l.t("In Datei speichern …", "Save to file …"))
                        .clicked()
                    {
                        match self.build_config() {
                            Ok(c) => {
                                if let Some(p) = rfd::FileDialog::new()
                                    .add_filter("TOML", &["toml"])
                                    .set_file_name("tiu-compressed-pdf.toml")
                                    .save_file()
                                {
                                    let r = c.to_toml().map_err(|e| e.to_string()).and_then(|t| {
                                        std::fs::write(p, t).map_err(|e| e.to_string())
                                    });
                                    self.message = Some(match r {
                                        Ok(()) => (true, l.t("Gespeichert.", "Saved.").to_string()),
                                        Err(e) => (false, e),
                                    });
                                }
                            }
                            Err(e) => self.message = Some((false, e)),
                        }
                    }
                });
                if let Some((ok, m)) = &self.message {
                    let color = if *ok { theme::OK } else { theme::ERROR };
                    ui.colored_label(color, m);
                }
            });
        self.open = open;
        applied
    }
}

fn collect_params(v: &serde_json::Value, path: &str, out: &mut Vec<(String, String)>) {
    if let Some(o) = v.as_object() {
        if o.contains_key("name") && o.get("name").is_some_and(|n| n.is_string()) {
            let text = o
                .get("params")
                .filter(|p| !p.is_null())
                .map(|p| p.to_string())
                .unwrap_or_default();
            out.push((path.to_string(), text));
            return;
        }
        for (k, c) in o {
            collect_params(c, &format!("{path}/{k}"), out);
        }
    } else if let Some(a) = v.as_array() {
        for (i, c) in a.iter().enumerate() {
            collect_params(c, &format!("{path}/{i}"), out);
        }
    }
}

fn pointer_mut<'a>(v: &'a mut serde_json::Value, path: &str) -> Option<&'a mut serde_json::Value> {
    if path.is_empty() {
        Some(v)
    } else {
        v.pointer_mut(path)
    }
}

/// Registry kind for a stage section path such as `/image_encoder/photo`.
fn stage_kind(path: &str) -> &str {
    // Section names equal registry kinds; image_encoder/<role> uses "image_encoder".
    path.trim_start_matches('/').split('/').next().unwrap_or("")
}

fn edit_tree(
    ui: &mut egui::Ui,
    path: &str,
    v: &mut serde_json::Value,
    params: &mut [(String, String)],
    stages: &[(&'static str, Vec<&'static str>)],
) {
    use serde_json::Value;
    match v {
        Value::Object(o) => {
            let is_stage = o.get("name").is_some_and(|n| n.is_string());
            if is_stage {
                let kind = stage_kind(path);
                let names = stages
                    .iter()
                    .find(|(k, _)| *k == kind)
                    .map(|(_, n)| n.clone())
                    .unwrap_or_default();
                if let Some(Value::String(name)) = o.get_mut("name") {
                    ui.horizontal(|ui| {
                        let label = ui.label("name");
                        egui::ComboBox::from_id_salt(format!("{path}/name"))
                            .selected_text(name.as_str())
                            .show_ui(ui, |ui| {
                                for n in &names {
                                    ui.selectable_value(name, n.to_string(), *n);
                                }
                            })
                            .response
                            .labelled_by(label.id);
                    });
                }
                if let Some((_, text)) = params.iter_mut().find(|(p, _)| p == path) {
                    ui.horizontal(|ui| {
                        ui.label("params");
                        ui.add(
                            egui::TextEdit::singleline(text)
                                .hint_text("{ \"quality\": 40 }")
                                .desired_width(320.0),
                        );
                    });
                }
                return;
            }
            let keys: Vec<String> = o.keys().cloned().collect();
            for k in keys {
                let child_path = format!("{path}/{k}");
                let Some(child) = o.get_mut(&k) else { continue };
                if child.is_object() || child.is_array() {
                    egui::CollapsingHeader::new(&k)
                        .id_salt(&child_path)
                        .show(ui, |ui| edit_tree(ui, &child_path, child, params, stages));
                } else {
                    ui.horizontal(|ui| {
                        ui.label(&k);
                        edit_tree(ui, &child_path, child, params, stages);
                    });
                }
            }
        }
        Value::Array(a) => {
            if a.is_empty() {
                ui.label("—");
            }
            for (i, c) in a.iter_mut().enumerate() {
                let p = format!("{path}/{i}");
                edit_tree(ui, &p, c, params, stages);
            }
        }
        Value::Bool(b) => {
            ui.checkbox(b, "");
        }
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                let mut x = i;
                if ui.add(egui::DragValue::new(&mut x)).changed() {
                    *v = Value::from(x);
                }
            } else if let Some(f) = n.as_f64() {
                let mut x = f;
                if ui
                    .add(egui::DragValue::new(&mut x).speed(0.01).max_decimals(4))
                    .changed()
                {
                    *v = serde_json::Number::from_f64(x)
                        .map(Value::Number)
                        .unwrap_or(Value::Null);
                }
            }
        }
        Value::String(s) => {
            ui.text_edit_singleline(s);
        }
        Value::Null => {
            ui.label("—");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_roundtrip_and_validation() {
        for p in tiu_compressed_pdf_engine::PROFILES {
            let cfg = tiu_compressed_pdf_engine::profile(p).unwrap();
            let mut d = Dialog::new();
            d.load_config(&cfg);
            assert_eq!(d.build_config().unwrap(), cfg, "profile {p}");
        }
        let mut d = Dialog::new();
        d.load_config(&tiu_compressed_pdf_engine::profile("standard").unwrap());
        // Edited params are applied …
        let slot = d
            .params_text
            .iter_mut()
            .find(|(p, _)| p == "/image_encoder/background")
            .unwrap();
        slot.1 = "{\"quality\": 22}".into();
        let c = d.build_config().unwrap();
        assert_eq!(c.image_encoder.background.params["quality"], 22);
        // … and invalid ones are rejected with a message.
        let slot = d
            .params_text
            .iter_mut()
            .find(|(p, _)| p == "/image_encoder/background")
            .unwrap();
        slot.1 = "{\"quality\": 0}".into();
        assert!(d.build_config().is_err());
    }
}
