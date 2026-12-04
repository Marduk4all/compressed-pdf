//! Facade used by CLI and GUI: registers all stage implementations, provides
//! the built-in profiles and compresses whole files.

mod debug_dir;
mod digital;
mod engine;

pub use debug_dir::DirDebugSink;
pub use engine::{Engine, EngineError, FileReport, PageFailure, ProgressEvent, compressed_path};

use tiu_compressed_pdf_core::{Config, ConfigError, Registry};

/// Registry with every built-in stage.
pub fn registry() -> Registry {
    let mut r = Registry::new();
    tiu_compressed_pdf_segment::register(&mut r);
    tiu_compressed_pdf_codecs::register(&mut r);
    r
}

/// Names of the built-in profiles.
/// Ordered from largest/best to smallest/roughest.
pub const PROFILES: &[&str] = &["archive", "standard", "smallest", "ultra", "extreme"];

/// Loads a built-in profile by name.
pub fn profile(name: &str) -> Result<Config, ConfigError> {
    let text = match name {
        "archive" => include_str!("../../../profiles/archive.toml"),
        "standard" => include_str!("../../../profiles/standard.toml"),
        "smallest" => include_str!("../../../profiles/smallest.toml"),
        "ultra" => include_str!("../../../profiles/ultra.toml"),
        "extreme" => include_str!("../../../profiles/extreme.toml"),
        other => {
            return Err(ConfigError::Parse(format!(
                "unknown profile '{other}' (available: {})",
                PROFILES.join(", ")
            )));
        }
    };
    Config::from_toml(text)
}
