//! Traits implemented by every pipeline stage, plus encoded data types.
//!
//! To add a variant of a stage: implement the trait in a new file of the
//! relevant crate and register a factory in that crate's `register()`.

use serde::Serialize;

use crate::bitmap::Bitmap;
use crate::debug::DebugSink;
use crate::error::StageError;
use crate::geom::{Dpi, Size};
use crate::image::{GrayImage, PageImage};
use crate::page::{ComponentSet, PageAnalysis};
use crate::progress::CancelToken;

/// Context handed to every stage call.
pub struct StageCtx<'a> {
    pub dpi: Dpi,
    pub debug: &'a mut dyn DebugSink,
    pub cancel: &'a CancelToken,
}

impl StageCtx<'_> {
    /// Returns `Err(Cancelled)` once cancellation was requested.
    pub fn check_cancel(&self) -> Result<(), StageError> {
        if self.cancel.is_cancelled() {
            Err(StageError::Cancelled)
        } else {
            Ok(())
        }
    }
}

/// Common supertrait: every stage has a stable registry name.
pub trait Stage: Send + Sync {
    fn name(&self) -> &'static str;
}

/// Optional noise reduction before segmentation.
pub trait Prefilter: Stage {
    fn apply(&self, img: PageImage, ctx: &mut StageCtx) -> Result<PageImage, StageError>;
}

/// Gray image → candidate ink bitmap (1 = dark/ink).
pub trait Binarizer: Stage {
    fn binarize(&self, gray: &GrayImage, ctx: &mut StageCtx) -> Result<Bitmap, StageError>;
}

/// Labels connected components and measures their features.
pub trait ComponentExtractor: Stage {
    fn extract(
        &self,
        bin: &Bitmap,
        img: &PageImage,
        ctx: &mut StageCtx,
    ) -> Result<ComponentSet, StageError>;
}

/// Classifies components, finds image regions, decides the page kind and
/// produces the final mask.
pub trait ComponentClassifier: Stage {
    fn classify(
        &self,
        bin: Bitmap,
        comps: ComponentSet,
        img: &PageImage,
        source_bilevel: bool,
        ctx: &mut StageCtx,
    ) -> Result<PageAnalysis, StageError>;
}

/// Optional mask post-processing (despeckle, smoothing).
pub trait MaskRefiner: Stage {
    fn refine(&self, mask: Bitmap, ctx: &mut StageCtx) -> Result<Bitmap, StageError>;
}

/// Foreground produced by a [`ForegroundBuilder`].
#[derive(Clone, Debug)]
pub enum Foreground {
    /// Low-resolution color image used together with the full mask.
    Image(PageImage),
    /// Ink drawn as single-color stencils (sub-mask, color), plus an optional
    /// low-resolution color image for ink that fits no stencil color,
    /// together with that ink's mask.
    Layers {
        stencils: Vec<(Bitmap, [u8; 3])>,
        image: Option<(PageImage, Bitmap)>,
    },
}

/// Builds the foreground (ink colors) bound to the mask.
pub trait ForegroundBuilder: Stage {
    fn build(
        &self,
        img: &PageImage,
        analysis: &PageAnalysis,
        ctx: &mut StageCtx,
    ) -> Result<Foreground, StageError>;
}

/// Removes ink under `hole` (1 = unknown) from the background.
pub trait Inpainter: Stage {
    fn inpaint(
        &self,
        img: &PageImage,
        hole: &Bitmap,
        ctx: &mut StageCtx,
    ) -> Result<PageImage, StageError>;
}

/// Encodes a 1-bit mask.
pub trait MaskEncoder: Stage {
    fn encode(&self, mask: &Bitmap, ctx: &mut StageCtx) -> Result<EncodedMask, StageError>;
}

/// What an image is used for; encoders may choose settings per role.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum ImageRole {
    Background,
    Foreground,
    Photo,
}

/// Encodes a continuous-tone image.
pub trait ImageEncoder: Stage {
    fn encode(
        &self,
        img: &PageImage,
        role: ImageRole,
        ctx: &mut StageCtx,
    ) -> Result<EncodedImage, StageError>;
}

/// PDF stream filter of an encoded image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImageFilter {
    Dct,
    /// Flate; `predictor` is the PDF /Predictor value (1 = none).
    Flate {
        predictor: u8,
    },
}

/// Color model of an encoded image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ColorModel {
    Gray,
    Rgb,
    /// Indexed RGB palette (max 256 entries).
    Indexed(Vec<[u8; 3]>),
}

#[derive(Clone, Debug)]
pub struct EncodedImage {
    pub data: Vec<u8>,
    pub filter: ImageFilter,
    pub color: ColorModel,
    pub bits_per_component: u8,
    pub size: Size,
}

/// PDF stream filter of an encoded mask.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MaskFilter {
    Flate,
    CcittG4 { black_is_1: bool },
    Jbig2 { globals: Option<Vec<u8>> },
}

#[derive(Clone, Debug)]
pub struct EncodedMask {
    pub data: Vec<u8>,
    pub filter: MaskFilter,
    pub size: Size,
    /// Whether a decoded 1 means ink; the PDF writer derives /Decode from it.
    pub one_is_ink: bool,
}
