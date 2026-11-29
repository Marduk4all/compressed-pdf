//! Page model: input page, analysis result and the layered output page.

use serde::Serialize;

use crate::bitmap::Bitmap;
use crate::error::InputError;
use crate::geom::{Dpi, Rect};
use crate::image::PageImage;
use crate::stage::{EncodedImage, EncodedMask};

/// One page as delivered by an input source.
#[derive(Clone, Debug)]
pub struct PageInput {
    pub image: PageImage,
    pub dpi: Dpi,
    /// True if the source was already bilevel (1-bit TIFF, CCITT in PDF).
    pub source_bilevel: bool,
    /// True if the source had no resolution information (default DPI used).
    pub dpi_assumed: bool,
    /// Invisible text layer (e.g. OCR) of an input PDF page, carried over to
    /// the output so the result stays searchable.
    pub text_layer: Option<TextLayer>,
}

/// A PDF object independent of any PDF library, used to carry objects
/// (fonts, encodings, …) from an input PDF into the output.
/// Names are raw bytes (without the leading slash).
#[derive(Clone, Debug, PartialEq)]
pub enum PdfValue {
    Null,
    Bool(bool),
    Int(i64),
    Real(f32),
    Name(Vec<u8>),
    Str(Vec<u8>),
    Array(Vec<PdfValue>),
    Dict(Vec<(Vec<u8>, PdfValue)>),
    /// Reference to an object of `TextLayer::objects` (source object number).
    Ref(u32),
    /// Stream with its dictionary and still-encoded data.
    Stream {
        dict: Vec<(Vec<u8>, PdfValue)>,
        data: Vec<u8>,
    },
}

/// Text layer of a source page: content operators plus the resources and
/// indirect objects they need. Coordinates are relative to a page whose
/// MediaBox starts at (0, 0).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextLayer {
    /// Content stream fragment (text and graphics-state operators only,
    /// balanced `q`/`Q`, text forced invisible with `3 Tr`).
    pub content: Vec<u8>,
    /// Resource categories (`Font`, `ExtGState`, `ColorSpace`, `Properties`)
    /// mapped to their (direct) dictionaries.
    pub resources: Vec<(Vec<u8>, PdfValue)>,
    /// Indirect objects referenced from `resources`, by source object number.
    pub objects: std::collections::BTreeMap<u32, PdfValue>,
    /// Font descriptors whose embedded font programs (`FontFile*`) may be
    /// dropped: the font has a ToUnicode map or an encoding, and the text
    /// is invisible, so copy and search keep working without glyph shapes.
    pub strippable_descriptors: std::collections::BTreeSet<u32>,
}

/// Lazily yields pages; keeps memory bounded for large multi-page inputs.
pub trait PageSource: Send {
    fn page_count(&self) -> usize;
    fn page(&mut self, index: usize) -> Result<PageInput, InputError>;
}

/// Classification of a connected component.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum ComponentClass {
    Text,
    LineArt,
    Image,
    Noise,
}

/// Measured features of a component (filled by the extractor).
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct ComponentFeatures {
    pub fill_ratio: f32,
    pub aspect: f32,
    pub stroke_width: f32,
    pub mean_rgb: [u8; 3],
    pub color_stddev: f32,
    pub contrast: f32,
    pub holes: u16,
}

#[derive(Clone, Debug, Serialize)]
pub struct Component {
    pub id: u32,
    pub bbox: Rect,
    pub area: u32,
    pub features: ComponentFeatures,
    pub class: ComponentClass,
}

/// A horizontal run of ink pixels `[x0, x1)` in row `y`, owned by a component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub y: u32,
    pub x0: u32,
    pub x1: u32,
    /// Index into `ComponentSet::components`.
    pub label: u32,
}

/// Components of one page plus their run-length pixels (rows ascending).
/// Runs replace a full label image (saves ~35 MB at A4/300 dpi).
#[derive(Clone, Debug, Default)]
pub struct ComponentSet {
    pub components: Vec<Component>,
    pub runs: Vec<Run>,
}

impl ComponentSet {
    /// Paints all components for which `keep(component)` is true.
    pub fn render(&self, size: crate::Size, mut keep: impl FnMut(&Component) -> bool) -> Bitmap {
        let flags: Vec<bool> = self.components.iter().map(&mut keep).collect();
        let mut out = Bitmap::new(size);
        for r in &self.runs {
            if flags[r.label as usize] {
                for x in r.x0..r.x1 {
                    out.set(x, r.y, true);
                }
            }
        }
        out
    }
}

/// What a page turned out to be; drives the special cases.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum PageKind {
    Blank,
    Bilevel,
    PhotoOnly,
    Mixed,
}

/// Result of segmentation, at working resolution.
#[derive(Clone, Debug)]
pub struct PageAnalysis {
    pub kind: PageKind,
    /// Text + line art, 1 = ink.
    pub mask: Bitmap,
    /// Photo/graphics regions excluded from the mask.
    pub image_regions: Vec<Rect>,
    pub components: ComponentSet,
}

/// Rectangle on the page in PDF points (origin bottom-left).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct LayerRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// RGB color, 0–255 per channel.
pub type LayerColor = [u8; 3];

/// A drawable layer. Layers are painted bottom-up in list order.
/// A later OCR text layer becomes another variant (not implemented).
#[derive(Clone, Debug)]
pub enum PageLayer {
    /// Solid rectangle (e.g. a flat paper background).
    Fill { rect: LayerRect, color: LayerColor },
    /// Opaque image, typically the background or a photo-only page.
    Image {
        rect: LayerRect,
        image: EncodedImage,
    },
    /// Color image shown only where `mask` marks ink (PDF explicit /Mask).
    MaskedImage {
        rect: LayerRect,
        image: EncodedImage,
        mask: EncodedMask,
    },
    /// 1-bit stencil filled with one color (PDF /ImageMask).
    Stencil {
        rect: LayerRect,
        mask: EncodedMask,
        color: LayerColor,
    },
    /// Invisible text (OCR) carried over from the input; drawn last.
    Text(TextLayer),
}

/// Per-page statistics for reports.
#[derive(Clone, Debug, Default, Serialize)]
pub struct PageStats {
    pub kind: Option<PageKind>,
    pub width_px: u32,
    pub height_px: u32,
    pub dpi: f32,
    pub mask_bytes: usize,
    pub foreground_bytes: usize,
    pub background_bytes: usize,
    pub ink_pixels: u64,
    /// Whether an input text layer was carried over.
    pub text_layer: bool,
}

/// Output page: size and ordered layers, independent of PDF syntax.
#[derive(Clone, Debug)]
pub struct MrcPage {
    /// MediaBox width and height in PDF points.
    pub size_pt: (f32, f32),
    pub layers: Vec<PageLayer>,
    pub stats: PageStats,
}
