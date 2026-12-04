//! Background inpainting.

use tiu_compressed_pdf_core::stage::*;
use tiu_compressed_pdf_core::{Bitmap, ConfigError, PageImage, StageError, ops};

/// Push-pull pyramid fill (see `tiu_compressed_pdf_core::ops::push_pull_fill`).
pub struct PushPull;
crate::stage_name!(PushPull, "pushpull");

impl PushPull {
    pub fn factory(_: &serde_json::Value) -> Result<Box<dyn Inpainter>, ConfigError> {
        Ok(Box::new(PushPull))
    }
}

impl Inpainter for PushPull {
    fn inpaint(
        &self,
        img: &PageImage,
        hole: &Bitmap,
        _: &mut StageCtx,
    ) -> Result<PageImage, StageError> {
        Ok(ops::push_pull_page(img, &hole.inverted()))
    }
}
