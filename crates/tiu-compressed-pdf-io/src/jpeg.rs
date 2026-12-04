//! JPEG input via the pure-Rust `jpeg-decoder` crate.
//!
//! zune-jpeg was replaced because it mis-decodes valid files with very short
//! (optimized) Huffman tables, see tests/jpeg_decode.rs.

use jpeg_decoder::{Decoder, PixelFormat};
use tiu_compressed_pdf_core::InputError;
use tiu_compressed_pdf_core::page::{PageInput, PageSource};

pub struct JpegSource {
    data: Vec<u8>,
    default_dpi: f32,
}

impl JpegSource {
    pub fn new(data: Vec<u8>, default_dpi: f32) -> Result<Self, InputError> {
        Ok(JpegSource { data, default_dpi })
    }
}

/// Resolution from EXIF (APP1): IFD0 tags XResolution (0x011A),
/// YResolution (0x011B), ResolutionUnit (0x0128; 2 = inch, 3 = cm).
fn exif_dpi(tiff: &[u8]) -> Option<(f32, f32)> {
    let le = match tiff.get(0..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let u16_at = |o: usize| -> Option<u32> {
        let b = tiff.get(o..o + 2)?;
        Some(if le {
            u16::from_le_bytes([b[0], b[1]])
        } else {
            u16::from_be_bytes([b[0], b[1]])
        } as u32)
    };
    let u32_at = |o: usize| -> Option<u32> {
        let b: [u8; 4] = tiff.get(o..o + 4)?.try_into().ok()?;
        Some(if le {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        })
    };
    let ifd = u32_at(4)? as usize;
    let n = u16_at(ifd)? as usize;
    let (mut x, mut y, mut unit) = (None, None, 2);
    for k in 0..n.min(64) {
        let e = ifd + 2 + k * 12;
        let tag = u16_at(e)?;
        let rational = |e: usize| -> Option<f32> {
            let off = u32_at(e + 8)? as usize;
            let (num, den) = (u32_at(off)?, u32_at(off + 4)?);
            (den > 0).then(|| num as f32 / den as f32)
        };
        match tag {
            0x011A => x = rational(e),
            0x011B => y = rational(e),
            0x0128 => unit = u16_at(e + 8)?,
            _ => {}
        }
    }
    let f = match unit {
        2 => 1.0,
        3 => 2.54,
        _ => return None,
    };
    Some((x? * f, y.or(x)? * f))
}

/// Reads the density from a JFIF APP0 segment or, failing that, EXIF.
fn jfif_dpi(d: &[u8]) -> Option<(f32, f32)> {
    let mut exif = None;
    let mut i = 2;
    while i + 4 <= d.len() && d[i] == 0xFF {
        let marker = d[i + 1];
        let len = u16::from_be_bytes([d[i + 2], d[i + 3]]) as usize;
        if marker == 0xE0 && d.get(i + 4..i + 9) == Some(b"JFIF\0") && i + 16 <= d.len() {
            let unit = d[i + 11];
            let x = u16::from_be_bytes([d[i + 12], d[i + 13]]) as f32;
            let y = u16::from_be_bytes([d[i + 14], d[i + 15]]) as f32;
            match unit {
                1 => return Some((x, y)),
                2 => return Some((x * 2.54, y * 2.54)),
                _ => {}
            }
        }
        if marker == 0xE1 && d.get(i + 4..i + 10) == Some(b"Exif\0\0") {
            exif = d.get(i + 10..(i + 2 + len).min(d.len())).and_then(exif_dpi);
        }
        if marker == 0xDA {
            break;
        }
        i += 2 + len;
    }
    exif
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
                px.as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(|p| {
                        let k = 255 - p[3] as u32;
                        [p[0], p[1], p[2]].map(|c| ((255 - c as u32) * k / 255) as u8)
                    })
                    .collect(),
            ),
        };
        let (dpi, dpi_assumed) = crate::dpi_or_default(jfif_dpi(&self.data), self.default_dpi);
        Ok(PageInput {
            image: crate::to_page_image(w, h, channels, &data)?,
            dpi,
            source_bilevel: false,
            dpi_assumed,
            text_layer: None,
        })
    }
}
