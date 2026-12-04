//! Segmentation, foreground and background stages.
//!
//! M1 contains simple baseline implementations (Otsu, a global classifier,
//! push-pull inpainting, low-res foreground). Sauvola, connected components
//! and the rule-based classifier follow in M2 as additional variants.

pub mod binarize;
pub mod cc;
pub mod classify;
pub mod foreground;
pub mod inpaint;
pub mod prefilter;
pub mod rules;

use tiu_compressed_pdf_core::Registry;

/// Registers all segmentation stages.
pub fn register(r: &mut Registry) {
    r.add_prefilter("none", prefilter::NoPrefilter::factory);
    r.add_binarizer("otsu", binarize::Otsu::factory);
    r.add_binarizer("sauvola", binarize::local::LocalThreshold::sauvola);
    r.add_binarizer("niblack", binarize::local::LocalThreshold::niblack);
    r.add_binarizer("wolf", binarize::local::LocalThreshold::wolf);
    r.add_extractor("none", classify::NoComponents::factory);
    r.add_extractor("runs", cc::RunComponents::factory);
    r.add_classifier("simple", classify::SimpleClassifier::factory);
    r.add_classifier("rules", rules::RulesClassifier::factory);
    r.add_foreground("lowres_image", foreground::LowResImage::factory);
    r.add_foreground("palette_stencil", foreground::PaletteStencil::factory);
    r.add_inpainter("pushpull", inpaint::PushPull::factory);
}

/// Implements `Stage` for a type with a fixed registry name.
macro_rules! stage_name {
    ($t:ty, $n:literal) => {
        impl tiu_compressed_pdf_core::stage::Stage for $t {
            fn name(&self) -> &'static str {
                $n
            }
        }
    };
}
pub(crate) use stage_name;
