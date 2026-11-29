//! Debug/inspection output of intermediate results.

use crate::bitmap::Bitmap;
use crate::image::{GrayImage, PageImage};

/// An intermediate image handed to a [`DebugSink`].
pub enum DebugImage<'a> {
    Gray(&'a GrayImage),
    Page(&'a PageImage),
    Bits(&'a Bitmap),
}

/// Receives intermediate results; implementations write PNG + JSON.
/// Stages call `enabled` first to skip expensive preparation.
pub trait DebugSink {
    fn enabled(&self) -> bool;
    fn image(&mut self, stage: &str, name: &str, img: DebugImage<'_>);
    fn stats(&mut self, stage: &str, name: &str, value: serde_json::Value);
}

/// Default sink that discards everything.
pub struct NoDebug;

impl DebugSink for NoDebug {
    fn enabled(&self) -> bool {
        false
    }
    fn image(&mut self, _: &str, _: &str, _: DebugImage<'_>) {}
    fn stats(&mut self, _: &str, _: &str, _: serde_json::Value) {}
}
