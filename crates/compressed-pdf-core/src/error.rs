//! Typed errors. The library never panics on bad input; it returns these.

use thiserror::Error;

/// Error inside a single pipeline stage.
#[derive(Debug, Error)]
pub enum StageError {
    #[error("cancelled")]
    Cancelled,
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("encoding failed: {0}")]
    Encode(String),
}

/// Error while processing one page. Never aborts other pages.
#[derive(Debug, Error)]
pub enum PageError {
    #[error("cancelled")]
    Cancelled,
    #[error("stage {stage} failed: {source}")]
    Stage {
        stage: &'static str,
        #[source]
        source: StageError,
    },
    #[error("unsupported input: {0}")]
    Unsupported(String),
}

/// Error in configuration or stage lookup.
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("unknown {kind} '{name}' (available: {available})")]
    UnknownStage {
        kind: &'static str,
        name: String,
        available: String,
    },
    #[error("invalid parameters for '{stage}': {message}")]
    Params { stage: String, message: String },
    #[error("cannot parse configuration: {0}")]
    Parse(String),
    #[error("unsupported configuration version {0}")]
    Version(u32),
}

/// Error while reading input files.
#[derive(Debug, Error)]
pub enum InputError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("unsupported format: {0}")]
    Unsupported(String),
    #[error("corrupt input: {0}")]
    Corrupt(String),
    #[error("page index {0} out of range")]
    PageIndex(usize),
}
