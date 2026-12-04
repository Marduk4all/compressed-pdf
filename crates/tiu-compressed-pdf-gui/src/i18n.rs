//! Sprache der Oberfläche (Deutsch / Englisch), umschaltbar wie bei TIU Audio Ducker.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    De,
    En,
}

impl Lang {
    /// Startsprache: immer Englisch (umschaltbar über DE/EN oben rechts).
    pub fn default_lang() -> Lang {
        Lang::En
    }

    pub fn t(self, de: &'static str, en: &'static str) -> &'static str {
        match self {
            Lang::De => de,
            Lang::En => en,
        }
    }
}

/// Kurzbeschreibung der eingebauten Profile.
pub fn profile_label(l: Lang, p: &str) -> &'static str {
    match p {
        "archive" => l.t("Archiv – höchste Qualität", "Archive – best quality"),
        "standard" => l.t("Standard – ausgewogen", "Standard – balanced"),
        "smallest" => l.t(
            "Klein – stärker komprimiert",
            "Small – stronger compression",
        ),
        "ultra" => l.t(
            "Ultra – Text scharf, Bilder gröber",
            "Ultra – sharp text, coarser images",
        ),
        "extreme" => l.t(
            "Extrem – kleinste Dateien, Text etwas rauer",
            "Extreme – smallest files, rougher text",
        ),
        _ => l.t("Eigene Einstellungen", "Custom settings"),
    }
}
