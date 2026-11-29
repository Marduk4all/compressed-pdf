use mrc_core::page::{PageInput, PageSource};
use mrc_core::InputError;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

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

impl PageSource for JpegSource {
    fn page_count(&self) -> usize {
        1
    }

    fn page(&mut self, index: usize) -> Result<PageInput, InputError> {
        if index != 0 {
            return Err(InputError::PageIndex(index));
        }
        let mut probe = JpegDecoder::new(&self.data);
        probe.decode_headers().map_err(|e| InputError::Corrupt(format!("JPEG: {e:?}")))?;
        let gray = probe.get_input_colorspace() == Some(ColorSpace::Luma);
        let out = if gray { ColorSpace::Luma } else { ColorSpace::RGB };
        let opts = DecoderOptions::default().jpeg_set_out_colorspace(out);
        let mut dec = JpegDecoder::new_with_options(&self.data, opts);
        let pixels = dec.decode().map_err(|e| InputError::Corrupt(format!("JPEG: {e:?}")))?;
        let (w, h) = dec.dimensions().ok_or_else(|| InputError::Corrupt("JPEG: no dimensions".into()))?;
        let (dpi, dpi_assumed) = crate::dpi_or_default(jfif_dpi(&self.data), self.default_dpi);
        Ok(PageInput {
            image: crate::to_page_image(w as u32, h as u32, out.num_components(), &pixels)?,
            dpi,
            source_bilevel: false,
            dpi_assumed,
        })
    }
}
