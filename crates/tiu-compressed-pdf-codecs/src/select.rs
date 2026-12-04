//! `auto` mask encoder: encodes with every candidate and keeps the smallest.
//! Ties go to the earlier candidate, so the result is deterministic.

use tiu_compressed_pdf_core::stage::*;
use tiu_compressed_pdf_core::{Bitmap, ConfigError, StageError};

use crate::ccitt::G4MaskEncoder;
use crate::flate::FlateMaskEncoder;
use crate::jbig2::Jbig2MaskEncoder;

pub struct AutoMaskEncoder {
    candidates: Vec<Box<dyn MaskEncoder>>,
}

impl AutoMaskEncoder {
    pub fn factory(_: &serde_json::Value) -> Result<Box<dyn MaskEncoder>, ConfigError> {
        Ok(Box::new(AutoMaskEncoder {
            candidates: vec![
                Jbig2MaskEncoder::factory(&serde_json::Value::Null)?,
                G4MaskEncoder::factory(&serde_json::Value::Null)?,
                FlateMaskEncoder::factory(&serde_json::Value::Null)?,
            ],
        }))
    }
}

impl Stage for AutoMaskEncoder {
    fn name(&self) -> &'static str {
        "auto"
    }
}

impl MaskEncoder for AutoMaskEncoder {
    fn encode(&self, mask: &Bitmap, ctx: &mut StageCtx) -> Result<EncodedMask, StageError> {
        let mut best: Option<EncodedMask> = None;
        for c in &self.candidates {
            let e = c.encode(mask, ctx)?;
            if best.as_ref().is_none_or(|b| e.data.len() < b.data.len()) {
                best = Some(e);
            }
        }
        best.ok_or_else(|| StageError::Encode("no mask encoder candidates".into()))
    }
}
