//! Stage registry: maps configuration names to factories.

use std::collections::BTreeMap;

use crate::config::{Config, StageConfig};
use crate::error::ConfigError;
use crate::pipeline::Pipeline;
use crate::stage::*;

/// Builds a stage from its parameter table.
pub type Factory<T> = fn(&serde_json::Value) -> Result<Box<T>, ConfigError>;

macro_rules! registry {
    ($( $field:ident, $add:ident, $build:ident, $tr:ident, $kind:literal; )*) => {
        /// All registered stage implementations, by trait and name.
        #[derive(Default)]
        pub struct Registry {
            $( $field: BTreeMap<&'static str, Factory<dyn $tr>>, )*
        }

        impl Registry {
            pub fn new() -> Self { Self::default() }

            $(
                pub fn $add(&mut self, name: &'static str, f: Factory<dyn $tr>) {
                    self.$field.insert(name, f);
                }
                pub fn $build(&self, cfg: &StageConfig) -> Result<Box<dyn $tr>, ConfigError> {
                    match self.$field.get(cfg.name.as_str()) {
                        Some(f) => f(&cfg.params),
                        None => Err(ConfigError::UnknownStage {
                            kind: $kind,
                            name: cfg.name.clone(),
                            available: self.$field.keys().copied().collect::<Vec<_>>().join(", "),
                        }),
                    }
                }
            )*

            /// Names of all registered stages, grouped by kind.
            pub fn listing(&self) -> Vec<(&'static str, Vec<&'static str>)> {
                vec![ $( ($kind, self.$field.keys().copied().collect()), )* ]
            }
        }
    };
}

registry! {
    prefilters, add_prefilter, build_prefilter, Prefilter, "prefilter";
    binarizers, add_binarizer, build_binarizer, Binarizer, "binarizer";
    extractors, add_extractor, build_extractor, ComponentExtractor, "components";
    classifiers, add_classifier, build_classifier, ComponentClassifier, "classifier";
    refiners, add_refiner, build_refiner, MaskRefiner, "mask_refiner";
    foregrounds, add_foreground, build_foreground, ForegroundBuilder, "foreground";
    inpainters, add_inpainter, build_inpainter, Inpainter, "inpainter";
    mask_encoders, add_mask_encoder, build_mask_encoder, MaskEncoder, "mask_encoder";
    image_encoders, add_image_encoder, build_image_encoder, ImageEncoder, "image_encoder";
}

impl Registry {
    /// Instantiates every stage named in `cfg`.
    pub fn build_pipeline(&self, cfg: &Config) -> Result<Pipeline, ConfigError> {
        Ok(Pipeline {
            prefilter: self.build_prefilter(&cfg.prefilter)?,
            binarizer: self.build_binarizer(&cfg.binarizer)?,
            extractor: self.build_extractor(&cfg.components)?,
            classifier: self.build_classifier(&cfg.classifier)?,
            refiners: cfg
                .mask_refiner
                .iter()
                .map(|c| self.build_refiner(c))
                .collect::<Result<_, _>>()?,
            foreground: self.build_foreground(&cfg.foreground)?,
            inpainter: self.build_inpainter(&cfg.inpainter)?,
            mask_encoder: self.build_mask_encoder(&cfg.mask_encoder)?,
            bg_encoder: self.build_image_encoder(&cfg.image_encoder.background)?,
            fg_encoder: self.build_image_encoder(&cfg.image_encoder.foreground)?,
            photo_encoder: self.build_image_encoder(&cfg.image_encoder.photo)?,
            config: cfg.clone(),
        })
    }
}
