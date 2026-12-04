//! Mask and image codecs.
//!
//! Flate masks/images, baseline JPEG and CCITT G4 (encoder + decoder).
//! JBIG2 generic region (template 0, TPGDON), lossless.

pub mod ccitt;
pub mod flate;
pub mod jbig2;
pub mod jpeg;
pub mod select;

use tiu_compressed_pdf_core::Registry;

/// Registers all codec stages.
pub fn register(r: &mut Registry) {
    r.add_mask_encoder("auto", select::AutoMaskEncoder::factory);
    r.add_mask_encoder("jbig2-generic", jbig2::Jbig2MaskEncoder::factory);
    r.add_mask_encoder("ccitt-g4", ccitt::G4MaskEncoder::factory);
    r.add_mask_encoder("flate", flate::FlateMaskEncoder::factory);
    r.add_image_encoder("flate", flate::FlateImageEncoder::factory);
    r.add_image_encoder("jpeg", jpeg::JpegEncoder::factory);
}
