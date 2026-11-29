//! JPEG input via the pure-Rust `jpeg-decoder` crate.
//!
//! zune-jpeg was replaced because it mis-decodes valid files with very short
//! (optimized) Huffman tables, see tests/jpeg_decode.rs.

use jpeg_decoder::{Decoder, PixelFormat};
use mrc_core::InputError;
use mrc_core::page::{PageInput, PageSource};

pub struct JpegSource {
    data: Vec<u8>,
    default_dpi: f32,
}

impl JpegSource {
    pub fn new(data: Vec<u8>, default_dpi: f32) -> Result<Self, InputError> {
        Ok(JpegSource { data, default_dpi })
    }
}

/// Reads the density from a JFIF APP0 segment, if present.
fn jfif_dpi(d: &[u8]) -> Option<(f32, f32)> {
    let mut i = 2;
    while i + 4 <= d.len() && d[i] == 0xFF {
        let marker = d[i + 1];
        let len = u16::from_be_bytes([d[i + 2], d[i + 3]]) as usize;
        if marker == 0xE0 && d.get(i + 4..i + 9) == Some(b"JFIF\0") && i + 16 <= d.len() {
            let unit = d[i + 11];
            let x = u16::from_be_bytes([d[i + 12], d[i + 13]]) as f32;
            let y = u16::from_be_bytes([d[i + 14], d[i + 15]]) as f32;
            return match unit {
                1 => Some((x, y)),
                2 => Some((x * 2.54, y * 2.54)),
                _ => None,
            };
        }
        if marker == 0xDA {
            break;
        }
        i += 2 + len;
    }
    None
}

fn corrupt(e: impl std::fmt::Display) -> InputError {
    InputError::Corrupt(format!("JPEG: {e}"))
}

impl PageSource for JpegSource {
    fn page_count(&self) -> usize {
        1
    }

    fn page(&mut self, index: usize) -> Result<PageInput, InputError> {
        if index != 0 {
            return Err(InputError::PageIndex(index));
        }
        let mut dec = Decoder::new(std::io::Cursor::new(&self.data));
        let px = dec.decode().map_err(corrupt)?;
        let info = dec.info().ok_or_else(|| corrupt("no image info"))?;
        let (w, h) = (info.width as u32, info.height as u32);
        let (channels, data) = match info.pixel_format {
            PixelFormat::L8 => (1, px),
            PixelFormat::L16 => (1, px.as_chunks::<2>().0.iter().map(|c| c[0]).collect()),
            PixelFormat::RGB24 => (3, px),
            PixelFormat::CMYK32 => (
                3,
                px.as_chunks::<4>().0.iter()
                    .flat_map(|p| {
                        let k = 255 - p[3] as u32;
                        [p[0], p[1], p[2]].map(|c| ((255 - c as u32) * k / 255) as u8)
                    })
                    .collect(),
            ),
        };
        let (dpi, dpi_assumed) = crate::dpi_or_default(jfif_dpi(&self.data), self.default_dpi);
        Ok(PageInput { image: crate::to_page_image(w, h, channels, &data)?, dpi, source_bilevel: false, dpi_assumed })
    }
}
