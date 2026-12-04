//! Raster input: PNG, JPEG, TIFF (multi-page) and image PDFs.
//!
//! Every format implements [`tiu_compressed_pdf_core::page::PageSource`] and decodes pages
//! lazily. Alpha is composited onto white, 16-bit is reduced to 8-bit.

mod jpeg;
mod pdf_doc;
mod pdf_in;
mod pdf_scan;
mod pdf_text;
mod png_in;
mod tiff_in;

pub use pdf_doc::{DigitalPage, DigitalPdf, ScanImage, open_digital};

use std::path::Path;

use tiu_compressed_pdf_core::page::PageSource;
use tiu_compressed_pdf_core::{Dpi, InputError};

/// Detected input format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Png,
    Jpeg,
    Tiff,
    Pdf,
}

/// Detects the format from the first bytes.
pub fn detect(head: &[u8]) -> Option<Format> {
    if head.starts_with(b"\x89PNG") {
        Some(Format::Png)
    } else if head.starts_with(&[0xFF, 0xD8]) {
        Some(Format::Jpeg)
    } else if head.starts_with(b"II*\0") || head.starts_with(b"MM\0*") {
        Some(Format::Tiff)
    } else if head.starts_with(b"%PDF") {
        Some(Format::Pdf)
    } else {
        None
    }
}

/// Opens a raster file. `default_dpi` is used when the file has none.
pub fn open(path: &Path, default_dpi: f32) -> Result<Box<dyn PageSource>, InputError> {
    let data = std::fs::read(path)?;
    match detect(&data) {
        Some(Format::Png) => Ok(Box::new(png_in::PngSource::new(data, default_dpi)?)),
        Some(Format::Jpeg) => Ok(Box::new(jpeg::JpegSource::new(data, default_dpi)?)),
        Some(Format::Tiff) => Ok(Box::new(tiff_in::TiffSource::new(data, default_dpi)?)),
        Some(Format::Pdf) => Ok(Box::new(pdf_in::PdfSource::new(data, default_dpi)?)),
        None => Err(InputError::Unsupported(format!(
            "unknown file type: {}",
            path.display()
        ))),
    }
}

/// Decodes a JPEG stream (used by the evaluation harness).
pub fn decode_jpeg(data: &[u8]) -> Result<tiu_compressed_pdf_core::PageImage, InputError> {
    use tiu_compressed_pdf_core::page::PageSource;
    Ok(jpeg::JpegSource::new(data.to_vec(), 300.0)?.page(0)?.image)
}

/// Picks the given DPI if plausible, else the default (and flags it).
pub(crate) fn dpi_or_default(d: Option<(f32, f32)>, default_dpi: f32) -> (Dpi, bool) {
    match d {
        Some((x, y)) if (20.0..=10000.0).contains(&x) && (20.0..=10000.0).contains(&y) => {
            (Dpi { x, y }, false)
        }
        _ => (Dpi::uniform(default_dpi), true),
    }
}

/// Composites gray+alpha / RGBA onto white and builds a page image.
pub(crate) fn to_page_image(
    w: u32,
    h: u32,
    channels: usize,
    data: &[u8],
) -> Result<tiu_compressed_pdf_core::PageImage, InputError> {
    use tiu_compressed_pdf_core::{GrayImage, PageImage, RgbImage, Size};
    let size = Size::new(w, h);
    let bad = |e: tiu_compressed_pdf_core::StageError| InputError::Corrupt(e.to_string());
    let over_white =
        |v: u8, a: u8| ((v as u32 * a as u32 + 255 * (255 - a as u32) + 127) / 255) as u8;
    match channels {
        1 => Ok(PageImage::Gray(
            GrayImage::from_packed(size, data).map_err(bad)?,
        )),
        2 => {
            let g: Vec<u8> = data
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| over_white(p[0], p[1]))
                .collect();
            Ok(PageImage::Gray(
                GrayImage::from_packed(size, &g).map_err(bad)?,
            ))
        }
        3 => Ok(PageImage::Rgb(
            RgbImage::from_packed(size, data).map_err(bad)?,
        )),
        4 => {
            let c: Vec<u8> = data
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|p| {
                    [
                        over_white(p[0], p[3]),
                        over_white(p[1], p[3]),
                        over_white(p[2], p[3]),
                    ]
                })
                .collect();
            Ok(PageImage::Rgb(
                RgbImage::from_packed(size, &c).map_err(bad)?,
            ))
        }
        n => Err(InputError::Unsupported(format!("{n} channels"))),
    }
}
