//! Prefilters.

use tiu_compressed_pdf_core::stage::*;
use tiu_compressed_pdf_core::{ConfigError, PageImage, StageError};

/// Pass-through.
pub struct NoPrefilter;
crate::stage_name!(NoPrefilter, "none");

impl NoPrefilter {
    pub fn factory(_: &serde_json::Value) -> Result<Box<dyn Prefilter>, ConfigError> {
        Ok(Box::new(NoPrefilter))
    }
}

impl Prefilter for NoPrefilter {
    fn apply(&self, img: PageImage, _: &mut StageCtx) -> Result<PageImage, StageError> {
        Ok(img)
    }
}
