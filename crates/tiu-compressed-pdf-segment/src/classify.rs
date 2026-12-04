//! Component extraction and classification (M1 baseline: page-level only).

use serde::Deserialize;
use tiu_compressed_pdf_core::config::parse_params;
use tiu_compressed_pdf_core::page::{ComponentSet, PageAnalysis, PageKind};
use tiu_compressed_pdf_core::stage::*;
use tiu_compressed_pdf_core::{Bitmap, ConfigError, PageImage, StageError};

/// Extracts no components (placeholder until connected components in M2).
pub struct NoComponents;
crate::stage_name!(NoComponents, "none");

impl NoComponents {
    pub fn factory(_: &serde_json::Value) -> Result<Box<dyn ComponentExtractor>, ConfigError> {
        Ok(Box::new(NoComponents))
    }
}

impl ComponentExtractor for NoComponents {
    fn extract(
        &self,
        _: &Bitmap,
        _: &PageImage,
        _: &mut StageCtx,
    ) -> Result<ComponentSet, StageError> {
        Ok(ComponentSet::default())
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SimpleParams {
    /// Luma standard deviation below which an ink-free page is blank.
    pub blank_stddev: f32,
    /// Ink fraction above which the page is treated as a photo.
    pub photo_ink_fraction: f32,
    /// Fraction of near-black/near-white pixels for a bilevel page.
    pub bilevel_fraction: f32,
}

impl Default for SimpleParams {
    fn default() -> Self {
        SimpleParams {
            blank_stddev: 3.0,
            photo_ink_fraction: 0.35,
            bilevel_fraction: 0.995,
        }
    }
}

/// Page-level classifier: every ink pixel goes into the mask.
pub struct SimpleClassifier {
    p: SimpleParams,
}
crate::stage_name!(SimpleClassifier, "simple");

impl SimpleClassifier {
    pub fn factory(v: &serde_json::Value) -> Result<Box<dyn ComponentClassifier>, ConfigError> {
        Ok(Box::new(SimpleClassifier {
            p: parse_params("simple", v)?,
        }))
    }
}

impl ComponentClassifier for SimpleClassifier {
    fn classify(
        &self,
        bin: Bitmap,
        comps: ComponentSet,
        img: &PageImage,
        source_bilevel: bool,
        ctx: &mut StageCtx,
    ) -> Result<PageAnalysis, StageError> {
        let luma = img.luma();
        let n = luma.size().area() as f64;
        let (mut sum, mut sq, mut extreme) = (0u64, 0u64, 0u64);
        for y in 0..luma.height() {
            for &v in luma.row(y) {
                sum += v as u64;
                sq += v as u64 * v as u64;
                if !(48..=207).contains(&v) {
                    extreme += 1;
                }
            }
        }
        let mean = sum as f64 / n;
        let stddev = (sq as f64 / n - mean * mean).max(0.0).sqrt();
        let ink = bin.count_ones() as f64 / n;
        let kind = if source_bilevel {
            PageKind::Bilevel
        } else if bin.is_empty() && stddev < self.p.blank_stddev as f64 {
            PageKind::Blank
        } else if ink > self.p.photo_ink_fraction as f64 {
            PageKind::PhotoOnly
        } else if img.channels() == 1 && extreme as f64 >= n * self.p.bilevel_fraction as f64 {
            PageKind::Bilevel
        } else {
            PageKind::Mixed
        };
        if ctx.debug.enabled() {
            ctx.debug.stats(
                "classifier",
                "simple",
                serde_json::json!({ "kind": kind, "stddev": stddev, "ink_fraction": ink, "extreme_fraction": extreme as f64 / n }),
            );
        }
        Ok(PageAnalysis {
            kind,
            mask: bin,
            image_regions: Vec::new(),
            components: comps,
        })
    }
}
