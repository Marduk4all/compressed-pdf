//! Page pipeline: runs all stages for one page.
//!
//! `run_page` is a pure function of (input, configuration): no globals,
//! no clock, no randomness. Pages can be processed in parallel.

use crate::bitmap::Bitmap;
use crate::config::{Config, InkChannel};
use crate::debug::{DebugImage, DebugSink};
use crate::error::{PageError, StageError};
use crate::geom::{Dpi, Size};
use crate::image::{GrayImage, PageImage};
use crate::ops;
use crate::page::*;
use crate::progress::CancelToken;
use crate::stage::*;

/// Instantiated stages plus the configuration they came from.
/// Build it with [`crate::Registry::build_pipeline`].
pub struct Pipeline {
    pub(crate) prefilter: Box<dyn Prefilter>,
    pub(crate) binarizer: Box<dyn Binarizer>,
    pub(crate) extractor: Box<dyn ComponentExtractor>,
    pub(crate) classifier: Box<dyn ComponentClassifier>,
    pub(crate) refiners: Vec<Box<dyn MaskRefiner>>,
    pub(crate) foreground: Box<dyn ForegroundBuilder>,
    pub(crate) inpainter: Box<dyn Inpainter>,
    pub(crate) mask_encoder: Box<dyn MaskEncoder>,
    pub(crate) bg_encoder: Box<dyn ImageEncoder>,
    pub(crate) fg_encoder: Box<dyn ImageEncoder>,
    pub(crate) photo_encoder: Box<dyn ImageEncoder>,
    pub(crate) config: Config,
}

/// Wraps a stage call so errors carry the stage name.
fn st<T>(stage: &'static str, r: Result<T, StageError>) -> Result<T, PageError> {
    r.map_err(|e| match e {
        StageError::Cancelled => PageError::Cancelled,
        source => PageError::Stage { stage, source },
    })
}

impl Pipeline {
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Encodes a picture with the photo encoder (images of digital PDFs).
    pub fn encode_picture(
        &self,
        img: &PageImage,
        cancel: &CancelToken,
    ) -> Result<EncodedImage, PageError> {
        let mut debug = crate::debug::NoDebug;
        let mut ctx = self.image_ctx(&mut debug, cancel);
        st(
            "image_encoder",
            self.photo_encoder.encode(img, ImageRole::Photo, &mut ctx),
        )
    }

    /// Encodes a 1-bit mask with the mask encoder.
    pub fn encode_bitmap(
        &self,
        mask: &Bitmap,
        cancel: &CancelToken,
    ) -> Result<EncodedMask, PageError> {
        let mut debug = crate::debug::NoDebug;
        let mut ctx = self.image_ctx(&mut debug, cancel);
        st("mask_encoder", self.mask_encoder.encode(mask, &mut ctx))
    }

    fn image_ctx<'a>(&self, debug: &'a mut dyn DebugSink, cancel: &'a CancelToken) -> StageCtx<'a> {
        StageCtx {
            dpi: Dpi::uniform(self.config.working.default_dpi),
            debug,
            cancel,
        }
    }

    /// Compresses one page into layers.
    pub fn run_page(
        &self,
        input: PageInput,
        debug: &mut dyn DebugSink,
        cancel: &CancelToken,
    ) -> Result<MrcPage, PageError> {
        let cfg = &self.config;
        let text_layer = input.text_layer;
        let (img, dpi) = self.normalize(input.image, input.dpi);
        let size = img.size();
        let size_pt = (
            size.width as f32 / dpi.x * 72.0,
            size.height as f32 / dpi.y * 72.0,
        );
        let rect = LayerRect {
            x: 0.0,
            y: 0.0,
            width: size_pt.0,
            height: size_pt.1,
        };
        let mut ctx = StageCtx { dpi, debug, cancel };
        let mut stats = PageStats {
            width_px: size.width,
            height_px: size.height,
            dpi: dpi.mean(),
            ..PageStats::default()
        };

        st("prefilter", ctx.check_cancel())?;
        let img = st("prefilter", self.prefilter.apply(img, &mut ctx))?;

        let gray: GrayImage = match cfg.working.ink_channel {
            InkChannel::Luma => img.luma(),
            InkChannel::Min => img.min_channel(),
        };
        let bin = st("binarizer", self.binarizer.binarize(&gray, &mut ctx))?;
        drop(gray);
        dbg_bits(&mut ctx, "binarizer", "binary", &bin);

        st("components", ctx.check_cancel())?;
        let comps = st("components", self.extractor.extract(&bin, &img, &mut ctx))?;
        let mut analysis = st(
            "classifier",
            self.classifier
                .classify(bin, comps, &img, input.source_bilevel, &mut ctx),
        )?;
        for r in &self.refiners {
            st("mask_refiner", ctx.check_cancel())?;
            let m = std::mem::replace(&mut analysis.mask, Bitmap::new(Size::new(1, 1)));
            analysis.mask = st("mask_refiner", r.refine(m, &mut ctx))?;
        }
        dbg_bits(&mut ctx, "mask", "mask", &analysis.mask);
        stats.kind = Some(analysis.kind);
        stats.ink_pixels = analysis.mask.count_ones();

        let mut layers = Vec::new();
        match analysis.kind {
            PageKind::PhotoOnly => {
                let s = (cfg.photo.max_dpi / dpi.mean()).min(1.0);
                let photo = if s < 1.0 {
                    ops::downscale_page(&img, size.scaled(s))
                } else {
                    img
                };
                let enc = st(
                    "image_encoder",
                    self.photo_encoder
                        .encode(&photo, ImageRole::Photo, &mut ctx),
                )?;
                stats.background_bytes = enc.data.len();
                layers.push(PageLayer::Image { rect, image: enc });
            }
            PageKind::Bilevel => {
                let mask = st(
                    "mask_encoder",
                    self.mask_encoder.encode(&analysis.mask, &mut ctx),
                )?;
                stats.mask_bytes = mask.data.len();
                layers.push(PageLayer::Stencil {
                    rect,
                    mask,
                    color: [0, 0, 0],
                });
            }
            // Blank pages keep their background (paper tone, folds, show-through);
            // they simply have no mask. Use `pdf.blank_pages = "drop"` to remove them.
            PageKind::Blank | PageKind::Mixed => {
                // Background.
                st("inpainter", ctx.check_cancel())?;
                let bg = if analysis.mask.is_empty() {
                    ops::downscale_page(&img, size.scaled(cfg.background.scale))
                } else {
                    let hole = ops::dilate(
                        &analysis.mask,
                        dpi.mm_to_px(cfg.background.hole_dilate_mm).min(8),
                    );
                    let filled = st("inpainter", self.inpainter.inpaint(&img, &hole, &mut ctx))?;
                    ops::downscale_page(&filled, size.scaled(cfg.background.scale))
                };
                if ctx.debug.enabled() {
                    ctx.debug
                        .image("background", "background", DebugImage::Page(&bg));
                }
                // Never flatten a page with photo/graphics regions: small images
                // would vanish within the tolerated fraction.
                let flat = if analysis.image_regions.is_empty() {
                    flat_color(
                        &bg,
                        cfg.background.flat_threshold,
                        cfg.background.flat_fraction,
                    )
                } else {
                    None
                };
                match flat {
                    Some(color) => layers.push(PageLayer::Fill { rect, color }),
                    None => {
                        let enc = st(
                            "image_encoder",
                            self.bg_encoder.encode(&bg, ImageRole::Background, &mut ctx),
                        )?;
                        stats.background_bytes = enc.data.len();
                        layers.push(PageLayer::Image { rect, image: enc });
                    }
                }
                drop(bg);

                // Foreground + mask.
                if !analysis.mask.is_empty() {
                    st("foreground", ctx.check_cancel())?;
                    match st(
                        "foreground",
                        self.foreground.build(&img, &analysis, &mut ctx),
                    )? {
                        Foreground::Image(fg) => {
                            if ctx.debug.enabled() {
                                ctx.debug
                                    .image("foreground", "foreground", DebugImage::Page(&fg));
                            }
                            let image = st(
                                "image_encoder",
                                self.fg_encoder.encode(&fg, ImageRole::Foreground, &mut ctx),
                            )?;
                            let mask = st(
                                "mask_encoder",
                                self.mask_encoder.encode(&analysis.mask, &mut ctx),
                            )?;
                            stats.foreground_bytes = image.data.len();
                            stats.mask_bytes = mask.data.len();
                            layers.push(PageLayer::MaskedImage { rect, image, mask });
                        }
                        Foreground::Layers { stencils, image } => {
                            if let Some((fg, m)) = image {
                                if ctx.debug.enabled() {
                                    ctx.debug.image(
                                        "foreground",
                                        "residual",
                                        DebugImage::Page(&fg),
                                    );
                                }
                                let image = st(
                                    "image_encoder",
                                    self.fg_encoder.encode(&fg, ImageRole::Foreground, &mut ctx),
                                )?;
                                let mask =
                                    st("mask_encoder", self.mask_encoder.encode(&m, &mut ctx))?;
                                stats.foreground_bytes += image.data.len();
                                stats.mask_bytes += mask.data.len();
                                layers.push(PageLayer::MaskedImage { rect, image, mask });
                            }
                            for (m, color) in stencils {
                                let mask =
                                    st("mask_encoder", self.mask_encoder.encode(&m, &mut ctx))?;
                                stats.mask_bytes += mask.data.len();
                                layers.push(PageLayer::Stencil { rect, mask, color });
                            }
                        }
                    }
                }
            }
        }
        if cfg.pdf.text_layer != crate::config::TextLayerMode::Drop
            && let Some(t) = text_layer
            && !t.content.is_empty()
        {
            stats.text_layer = true;
            layers.push(PageLayer::Text(t));
        }
        if ctx.debug.enabled()
            && let Ok(v) = serde_json::to_value(&stats)
        {
            ctx.debug.stats("page", "stats", v);
        }
        Ok(MrcPage {
            size_pt,
            layers,
            stats,
        })
    }

    /// Gray detection and resolution cap.
    fn normalize(&self, img: PageImage, dpi: Dpi) -> (PageImage, Dpi) {
        let w = &self.config.working;
        let img = match img {
            PageImage::Rgb(rgb) if is_near_gray(&rgb, w.gray_tolerance, w.gray_fraction) => {
                PageImage::Gray(PageImage::Rgb(rgb).luma())
            }
            other => other,
        };
        let f = (dpi.mean() / w.max_mask_dpi).ceil() as u32;
        if f > 1 {
            let s = img.size();
            let target = Size::new(s.width.div_ceil(f), s.height.div_ceil(f));
            let dpi = Dpi {
                x: dpi.x / f as f32,
                y: dpi.y / f as f32,
            };
            (ops::downscale_page(&img, target), dpi)
        } else {
            (img, dpi)
        }
    }
}

fn dbg_bits(ctx: &mut StageCtx, stage: &str, name: &str, b: &Bitmap) {
    if ctx.debug.enabled() {
        ctx.debug.image(stage, name, DebugImage::Bits(b));
    }
}

fn is_near_gray(rgb: &crate::image::RgbImage, tol: u8, frac: f32) -> bool {
    let total = rgb.size().area();
    let allowed = total - (total as f64 * frac as f64) as u64;
    let mut off = 0u64;
    for y in 0..rgb.height() {
        for p in rgb.row(y).as_chunks::<3>().0 {
            let (mx, mn) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
            if mx - mn > tol {
                off += 1;
                if off > allowed {
                    return false;
                }
            }
        }
    }
    true
}

/// Returns the paper color if the image is (almost) a single flat color.
fn flat_color(img: &PageImage, tol: u8, frac: f32) -> Option<[u8; 3]> {
    let size = img.size();
    // Per-channel histograms → median color.
    let mut hist = [[0u64; 256]; 3];
    for y in 0..size.height {
        for x in 0..size.width {
            let p = img.rgb_at(x, y);
            for c in 0..3 {
                hist[c][p[c] as usize] += 1;
            }
        }
    }
    let half = size.area() / 2;
    let mut med = [0u8; 3];
    for c in 0..3 {
        let mut acc = 0;
        for (v, &n) in hist[c].iter().enumerate() {
            acc += n;
            if acc > half {
                med[c] = v as u8;
                break;
            }
        }
    }
    let mut flat = 0u64;
    for y in 0..size.height {
        for x in 0..size.width {
            let p = img.rgb_at(x, y);
            if (0..3).all(|c| p[c].abs_diff(med[c]) <= tol) {
                flat += 1;
            }
        }
    }
    (flat as f64 >= size.area() as f64 * frac as f64).then_some(med)
}
