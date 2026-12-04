use std::io::Cursor;

use tiff::ColorType;
use tiff::decoder::{Decoder, DecodingResult};
use tiff::tags::Tag;
use tiu_compressed_pdf_core::InputError;
use tiu_compressed_pdf_core::page::{PageInput, PageSource};

pub struct TiffSource {
    data: Vec<u8>,
    pages: usize,
    default_dpi: f32,
}

fn corrupt(e: impl std::fmt::Display) -> InputError {
    InputError::Corrupt(format!("TIFF: {e}"))
}

impl TiffSource {
    pub fn new(data: Vec<u8>, default_dpi: f32) -> Result<Self, InputError> {
        let mut dec = Decoder::new(Cursor::new(&data)).map_err(corrupt)?;
        let mut pages = 1;
        while dec.more_images() {
            dec.next_image().map_err(corrupt)?;
            pages += 1;
        }
        Ok(TiffSource {
            data,
            pages,
            default_dpi,
        })
    }
}

fn rational(dec: &mut Decoder<Cursor<&Vec<u8>>>, tag: Tag) -> Option<f32> {
    dec.find_tag(tag)
        .ok()
        .flatten()
        .and_then(|v| v.into_f32().ok())
}

impl PageSource for TiffSource {
    fn page_count(&self) -> usize {
        self.pages
    }

    fn page(&mut self, index: usize) -> Result<PageInput, InputError> {
        if index >= self.pages {
            return Err(InputError::PageIndex(index));
        }
        let mut dec = Decoder::new(Cursor::new(&self.data)).map_err(corrupt)?;
        dec.seek_to_image(index).map_err(corrupt)?;
        let (w, h) = dec.dimensions().map_err(corrupt)?;
        let unit = dec
            .find_tag(Tag::ResolutionUnit)
            .ok()
            .flatten()
            .and_then(|v| v.into_u16().ok())
            .unwrap_or(2);
        let dpi = match (
            rational(&mut dec, Tag::XResolution),
            rational(&mut dec, Tag::YResolution),
        ) {
            (Some(x), Some(y)) if unit == 2 => Some((x, y)),
            (Some(x), Some(y)) if unit == 3 => Some((x * 2.54, y * 2.54)),
            _ => None,
        };
        let photometric = dec
            .find_tag(Tag::PhotometricInterpretation)
            .ok()
            .flatten()
            .and_then(|v| v.into_u16().ok());
        let ct = dec.colortype().map_err(corrupt)?;
        let raw = dec.read_image().map_err(corrupt)?;
        let samples: Vec<u8> = match raw {
            DecodingResult::U8(v) => v,
            DecodingResult::U16(v) => v.into_iter().map(|s| (s >> 8) as u8).collect(),
            _ => return Err(InputError::Unsupported("TIFF sample format".into())),
        };
        let (channels, data, bilevel) = match ct {
            ColorType::Gray(1) => {
                // Packed rows → 8-bit gray. WhiteIsZero (0) means 1 = black.
                let stride = (w as usize).div_ceil(8);
                let white_is_zero = photometric == Some(0);
                let mut g = Vec::with_capacity(w as usize * h as usize);
                for row in samples.chunks(stride).take(h as usize) {
                    for x in 0..w as usize {
                        let bit = row[x >> 3] & (0x80 >> (x & 7)) != 0;
                        g.push(if bit != white_is_zero { 255 } else { 0 });
                    }
                }
                (1, g, true)
            }
            ColorType::Gray(_) => {
                let v = if photometric == Some(0) {
                    samples.iter().map(|s| 255 - s).collect()
                } else {
                    samples
                };
                (1, v, false)
            }
            ColorType::GrayA(_) => (2, samples, false),
            ColorType::RGB(_) => (3, samples, false),
            ColorType::RGBA(_) => (4, samples, false),
            other => {
                return Err(InputError::Unsupported(format!(
                    "TIFF color type {other:?}"
                )));
            }
        };
        let (dpi, dpi_assumed) = crate::dpi_or_default(dpi, self.default_dpi);
        Ok(PageInput {
            image: crate::to_page_image(w, h, channels, &data)?,
            dpi,
            source_bilevel: bilevel,
            dpi_assumed,
            text_layer: None,
        })
    }
}
