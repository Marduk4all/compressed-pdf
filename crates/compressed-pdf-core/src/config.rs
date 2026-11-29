//! Complete, versioned, serializable configuration.
//!
//! Each stage is selected by name and receives its own parameter table
//! (`params`), which the stage parses itself. New stages therefore need no
//! change here.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::error::ConfigError;

/// Current schema version.
pub const CONFIG_VERSION: u32 = 1;

/// `{ name = "sauvola", params = { k = 0.3 } }`
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageConfig {
    pub name: String,
    #[serde(default, skip_serializing_if = "serde_json::Value::is_null")]
    pub params: serde_json::Value,
}

impl StageConfig {
    pub fn named(name: &str) -> Self {
        StageConfig {
            name: name.to_string(),
            params: serde_json::Value::Null,
        }
    }
}

/// Parses a stage's parameter table into its own struct. `null` → defaults.
pub fn parse_params<T: DeserializeOwned + Default>(
    stage: &str,
    v: &serde_json::Value,
) -> Result<T, ConfigError> {
    if v.is_null() {
        return Ok(T::default());
    }
    serde_json::from_value(v.clone()).map_err(|e| ConfigError::Params {
        stage: stage.to_string(),
        message: e.to_string(),
    })
}

/// Which gray channel segmentation works on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InkChannel {
    Luma,
    Min,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WorkingConfig {
    /// Used when the input has no resolution information.
    pub default_dpi: f32,
    /// Inputs above this resolution are reduced by an integer factor.
    pub max_mask_dpi: f32,
    /// RGB pages whose channels differ by at most this are treated as gray.
    pub gray_tolerance: u8,
    /// Fraction of pixels that must be within `gray_tolerance`.
    pub gray_fraction: f32,
    pub ink_channel: InkChannel,
}

impl Default for WorkingConfig {
    fn default() -> Self {
        WorkingConfig {
            default_dpi: 300.0,
            max_mask_dpi: 400.0,
            gray_tolerance: 6,
            gray_fraction: 0.999,
            ink_channel: InkChannel::Min,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BackgroundConfig {
    /// Background resolution relative to the mask (e.g. 1/3).
    pub scale: f32,
    /// Mask dilation before inpainting, in millimetres.
    pub hole_dilate_mm: f32,
    /// Max channel deviation for the "flat background" shortcut.
    pub flat_threshold: u8,
    /// Fraction of pixels that must be flat for the shortcut.
    pub flat_fraction: f32,
}

impl Default for BackgroundConfig {
    fn default() -> Self {
        BackgroundConfig {
            scale: 1.0 / 3.0,
            hole_dilate_mm: 0.25,
            flat_threshold: 4,
            flat_fraction: 0.998,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PhotoConfig {
    /// Photo-only pages are downscaled to at most this resolution.
    pub max_dpi: f32,
}

impl Default for PhotoConfig {
    fn default() -> Self {
        PhotoConfig { max_dpi: 200.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ImageEncoderConfigs {
    pub background: StageConfig,
    pub foreground: StageConfig,
    pub photo: StageConfig,
}

impl Default for ImageEncoderConfigs {
    fn default() -> Self {
        let jpeg = |q: u8| StageConfig {
            name: "jpeg".into(),
            params: serde_json::json!({ "quality": q }),
        };
        ImageEncoderConfigs {
            background: jpeg(40),
            foreground: jpeg(60),
            photo: jpeg(70),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BlankPages {
    Keep,
    Drop,
}

/// What happens to a text layer (OCR) of an input PDF.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TextLayerMode {
    /// Keep it searchable; drop embedded font programs where that is safe
    /// (invisible text with a character mapping). Smallest result.
    Keep,
    /// Keep it including all embedded font programs.
    KeepFonts,
    /// Remove it.
    Drop,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PdfConfig {
    /// Use object streams + cross-reference stream (PDF 1.5).
    pub object_streams: bool,
    /// Store this configuration in the PDF (Catalog /PieceInfo).
    pub embed_config: bool,
    pub blank_pages: BlankPages,
    /// Text layer (OCR) of input PDFs.
    pub text_layer: TextLayerMode,
}

impl Default for PdfConfig {
    fn default() -> Self {
        PdfConfig {
            object_streams: true,
            embed_config: true,
            blank_pages: BlankPages::Keep,
            text_layer: TextLayerMode::Keep,
        }
    }
}

/// Full configuration. Every field has a default (the "standard" profile).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    pub working: WorkingConfig,
    pub prefilter: StageConfig,
    pub binarizer: StageConfig,
    pub components: StageConfig,
    pub classifier: StageConfig,
    pub mask_refiner: Vec<StageConfig>,
    pub foreground: StageConfig,
    pub inpainter: StageConfig,
    pub background: BackgroundConfig,
    pub photo: PhotoConfig,
    pub mask_encoder: StageConfig,
    pub image_encoder: ImageEncoderConfigs,
    pub pdf: PdfConfig,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            version: CONFIG_VERSION,
            profile: None,
            working: WorkingConfig::default(),
            prefilter: StageConfig::named("none"),
            binarizer: StageConfig::named("otsu"),
            components: StageConfig::named("runs"),
            classifier: StageConfig::named("rules"),
            mask_refiner: Vec::new(),
            foreground: StageConfig::named("palette_stencil"),
            inpainter: StageConfig::named("pushpull"),
            background: BackgroundConfig::default(),
            photo: PhotoConfig::default(),
            mask_encoder: StageConfig::named("auto"),
            image_encoder: ImageEncoderConfigs::default(),
            pdf: PdfConfig::default(),
        }
    }
}

impl Config {
    /// Parses TOML and migrates older schema versions.
    pub fn from_toml(text: &str) -> Result<Self, ConfigError> {
        let cfg: Config = toml::from_str(text).map_err(|e| ConfigError::Parse(e.to_string()))?;
        cfg.migrate()
    }

    /// Parses JSON (as embedded in PDFs) and migrates older versions.
    pub fn from_json(text: &str) -> Result<Self, ConfigError> {
        let cfg: Config =
            serde_json::from_str(text).map_err(|e| ConfigError::Parse(e.to_string()))?;
        cfg.migrate()
    }

    pub fn to_toml(&self) -> Result<String, ConfigError> {
        toml::to_string_pretty(self).map_err(|e| ConfigError::Parse(e.to_string()))
    }

    pub fn to_json(&self) -> Result<String, ConfigError> {
        serde_json::to_string(self).map_err(|e| ConfigError::Parse(e.to_string()))
    }

    /// Applies migrations `v(n) → v(n+1)` up to [`CONFIG_VERSION`].
    fn migrate(self) -> Result<Self, ConfigError> {
        match self.version {
            CONFIG_VERSION => Ok(self),
            v => Err(ConfigError::Version(v)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_roundtrip() {
        let c = Config::default();
        let text = c.to_toml().unwrap();
        assert_eq!(Config::from_toml(&text).unwrap(), c);
    }

    #[test]
    fn rejects_unknown_fields() {
        assert!(Config::from_toml("version = 1\nfoo = 2").is_err());
    }
}
