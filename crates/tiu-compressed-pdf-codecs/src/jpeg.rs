//! Baseline JPEG via the pure-Rust `jpeg-encoder` crate.

use jpeg_encoder::{ColorType, Encoder, SamplingFactor};
use serde::Deserialize;
use tiu_compressed_pdf_core::config::parse_params;
use tiu_compressed_pdf_core::stage::*;
use tiu_compressed_pdf_core::{ConfigError, PageImage, StageError};

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
pub enum Subsampling {
    #[serde(rename = "444")]
    S444,
    #[serde(rename = "420")]
    S420,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct JpegParams {
    /// 1–100.
    pub quality: u8,
    pub subsampling: Subsampling,
}

impl Default for JpegParams {
    fn default() -> Self {
        JpegParams {
            quality: 50,
            subsampling: Subsampling::S420,
        }
    }
}

pub struct JpegEncoder {
    p: JpegParams,
}

impl JpegEncoder {
    pub fn factory(v: &serde_json::Value) -> Result<Box<dyn ImageEncoder>, ConfigError> {
        let p: JpegParams = parse_params("jpeg", v)?;
        if !(1..=100).contains(&p.quality) {
            return Err(ConfigError::Params {
                stage: "jpeg".into(),
                message: "quality must be 1–100".into(),
            });
        }
        Ok(Box::new(JpegEncoder { p }))
    }
}

impl Stage for JpegEncoder {
    fn name(&self) -> &'static str {
        "jpeg"
    }
}

impl ImageEncoder for JpegEncoder {
    fn encode(
        &self,
        img: &PageImage,
        _: ImageRole,
        _: &mut StageCtx,
    ) -> Result<EncodedImage, StageError> {
        let size = img.size();
        if size.width > u16::MAX as u32 || size.height > u16::MAX as u32 {
            return Err(StageError::Encode("image too large for JPEG".into()));
        }
        let (raw, ct, color) = match img {
            PageImage::Gray(g) => (g.to_packed(), ColorType::Luma, ColorModel::Gray),
            PageImage::Rgb(c) => (c.to_packed(), ColorType::Rgb, ColorModel::Rgb),
        };
        let mut out = Vec::new();
        let mut enc = Encoder::new(&mut out, self.p.quality);
        // Optimized tables are valid JPEG (verified with macOS ImageIO,
        // pdfium and jpeg-decoder) and save 20–45 % at low qualities.
        // zune-jpeg mis-decodes them, which is why tiu-compressed-pdf-io uses jpeg-decoder.
        enc.set_optimized_huffman_tables(true);
        enc.set_sampling_factor(match self.p.subsampling {
            Subsampling::S444 => SamplingFactor::R_4_4_4,
            Subsampling::S420 => SamplingFactor::R_4_2_0,
        });
        enc.encode(&raw, size.width as u16, size.height as u16, ct)
            .map_err(|e| StageError::Encode(e.to_string()))?;
        Ok(EncodedImage {
            data: out,
            filter: ImageFilter::Dct,
            color,
            bits_per_component: 8,
            size,
        })
    }
}
