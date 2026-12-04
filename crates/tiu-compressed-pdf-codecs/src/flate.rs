//! Flate (zlib) encoding of masks and images.

use serde::Deserialize;
use tiu_compressed_pdf_core::config::parse_params;
use tiu_compressed_pdf_core::stage::*;
use tiu_compressed_pdf_core::{Bitmap, ConfigError, PageImage, StageError};

/// Compresses to the zlib format expected by PDF /FlateDecode.
pub fn zlib(data: &[u8], level: u8) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, level.min(10))
}

/// Inverse of [`zlib`], used by tests and the PDF reader.
pub fn unzlib(data: &[u8]) -> Result<Vec<u8>, StageError> {
    miniz_oxide::inflate::decompress_to_vec_zlib(data)
        .map_err(|e| StageError::InvalidInput(format!("inflate: {e:?}")))
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FlateParams {
    /// 0–10 (miniz levels; 10 = slowest/smallest).
    pub level: u8,
}

impl Default for FlateParams {
    fn default() -> Self {
        FlateParams { level: 9 }
    }
}

/// 1-bit mask, packed MSB first, zlib-compressed. Fallback/reference codec.
pub struct FlateMaskEncoder {
    p: FlateParams,
}

impl FlateMaskEncoder {
    pub fn factory(v: &serde_json::Value) -> Result<Box<dyn MaskEncoder>, ConfigError> {
        Ok(Box::new(FlateMaskEncoder {
            p: parse_params("flate", v)?,
        }))
    }
}

impl Stage for FlateMaskEncoder {
    fn name(&self) -> &'static str {
        "flate"
    }
}

impl MaskEncoder for FlateMaskEncoder {
    fn encode(&self, mask: &Bitmap, _: &mut StageCtx) -> Result<EncodedMask, StageError> {
        Ok(EncodedMask {
            data: zlib(&mask.to_packed(), self.p.level),
            filter: MaskFilter::Flate,
            size: mask.size(),
            one_is_ink: true,
        })
    }
}

/// Lossless 8-bit gray/RGB image, zlib-compressed.
pub struct FlateImageEncoder {
    p: FlateParams,
}

impl FlateImageEncoder {
    pub fn factory(v: &serde_json::Value) -> Result<Box<dyn ImageEncoder>, ConfigError> {
        Ok(Box::new(FlateImageEncoder {
            p: parse_params("flate", v)?,
        }))
    }
}

impl Stage for FlateImageEncoder {
    fn name(&self) -> &'static str {
        "flate"
    }
}

impl ImageEncoder for FlateImageEncoder {
    fn encode(
        &self,
        img: &PageImage,
        _: ImageRole,
        _: &mut StageCtx,
    ) -> Result<EncodedImage, StageError> {
        let (raw, color) = match img {
            PageImage::Gray(g) => (g.to_packed(), ColorModel::Gray),
            PageImage::Rgb(c) => (c.to_packed(), ColorModel::Rgb),
        };
        Ok(EncodedImage {
            data: zlib(&raw, self.p.level),
            filter: ImageFilter::Flate { predictor: 1 },
            color,
            bits_per_component: 8,
            size: img.size(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiu_compressed_pdf_core::Size;

    #[test]
    fn mask_roundtrip() {
        let m = Bitmap::from_fn(Size::new(37, 11), |x, y| (x * 7 + y * 3) % 5 == 0);
        let mut dbg = tiu_compressed_pdf_core::NoDebug;
        let cancel = tiu_compressed_pdf_core::CancelToken::new();
        let mut ctx = StageCtx {
            dpi: tiu_compressed_pdf_core::Dpi::uniform(300.0),
            debug: &mut dbg,
            cancel: &cancel,
        };
        let enc = FlateMaskEncoder {
            p: FlateParams::default(),
        }
        .encode(&m, &mut ctx)
        .unwrap();
        assert_eq!(unzlib(&enc.data).unwrap(), m.to_packed());
    }
}
