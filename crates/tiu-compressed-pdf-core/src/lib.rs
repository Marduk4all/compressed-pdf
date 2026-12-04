//! Core of the MRC (Mixed Raster Content) compressor.
//!
//! This crate holds the data model (images, bitmaps, pages, layers), the
//! traits every pipeline stage implements, the configuration schema, the
//! stage registry and the page pipeline. It performs no file or network I/O
//! and has no GUI dependencies. See `ARCHITECTURE.md` in the repository root.

pub mod bitmap;
pub mod config;
pub mod debug;
pub mod error;
pub mod geom;
pub mod image;
pub mod ops;
pub mod page;
pub mod pipeline;
pub mod progress;
pub mod registry;
pub mod stage;

pub use bitmap::Bitmap;
pub use config::Config;
pub use debug::{DebugImage, DebugSink, NoDebug};
pub use error::{ConfigError, InputError, PageError, StageError};
pub use geom::{Dpi, Rect, Size};
pub use image::{GrayImage, Image8, PageImage, RgbImage};
pub use page::{MrcPage, PageInput, PageKind, PageLayer};
pub use pipeline::Pipeline;
pub use progress::CancelToken;
pub use registry::Registry;
