//! Foreground builders.

use mrc_core::config::parse_params;
use mrc_core::page::PageAnalysis;
use mrc_core::stage::*;
use mrc_core::{ConfigError, PageImage, StageError, ops};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LowResParams {
    /// Foreground resolution relative to the mask.
    pub scale: f32,
}

impl Default for LowResParams {
    fn default() -> Self {
        LowResParams { scale: 0.25 }
    }
}

/// Ink colors spread into the surrounding area ("bleed", so JPEG sees no
/// edges), then downscaled. Used with the full-resolution mask.
pub struct LowResImage {
    p: LowResParams,
}
crate::stage_name!(LowResImage, "lowres_image");

impl LowResImage {
    pub fn factory(v: &serde_json::Value) -> Result<Box<dyn ForegroundBuilder>, ConfigError> {
        let p: LowResParams = parse_params("lowres_image", v)?;
        if !(0.01..=1.0).contains(&p.scale) {
            return Err(ConfigError::Params { stage: "lowres_image".into(), message: "scale must be in 0.01–1".into() });
        }
        Ok(Box::new(LowResImage { p }))
    }
}

impl ForegroundBuilder for LowResImage {
    fn build(&self, img: &PageImage, a: &PageAnalysis, _: &mut StageCtx) -> Result<Foreground, StageError> {
        let bled = ops::push_pull_page(img, &a.mask);
        Ok(Foreground::Image(ops::downscale_page(&bled, img.size().scaled(self.p.scale))))
    }
}
