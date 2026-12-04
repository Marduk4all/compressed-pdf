use std::io::Cursor;

use tiu_compressed_pdf_core::InputError;
use tiu_compressed_pdf_core::page::{PageInput, PageSource};

pub struct PngSource {
    data: Vec<u8>,
    default_dpi: f32,
}

impl PngSource {
    pub fn new(data: Vec<u8>, default_dpi: f32) -> Result<Self, InputError> {
        Ok(PngSource { data, default_dpi })
    }
}

fn corrupt(e: impl std::fmt::Display) -> InputError {
    InputError::Corrupt(format!("PNG: {e}"))
}

impl PageSource for PngSource {
    fn page_count(&self) -> usize {
        1
    }

    fn page(&mut self, index: usize) -> Result<PageInput, InputError> {
        if index != 0 {
            return Err(InputError::PageIndex(index));
        }
        let mut dec = png::Decoder::new(Cursor::new(&self.data));
        dec.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = dec.read_info().map_err(corrupt)?;
        let info = reader.info();
        let dpi = info.pixel_dims.and_then(|d| match d.unit {
            png::Unit::Meter => Some((d.xppu as f32 * 0.0254, d.yppu as f32 * 0.0254)),
            png::Unit::Unspecified => None,
        });
        let bilevel =
            info.bit_depth == png::BitDepth::One && info.color_type == png::ColorType::Grayscale;
        let size = reader
            .output_buffer_size()
            .ok_or_else(|| corrupt("image too large"))?;
        let mut buf = vec![0; size];
        let frame = reader.next_frame(&mut buf).map_err(corrupt)?;
        let channels = frame.color_type.samples();
        buf.truncate(frame.buffer_size());
        // Rows may be padded to line_size; repack tightly.
        let row = frame.width as usize * channels;
        let packed: Vec<u8> = if frame.line_size == row {
            buf
        } else {
            buf.chunks(frame.line_size)
                .flat_map(|r| r[..row].to_vec())
                .collect()
        };
        let (dpi, dpi_assumed) = crate::dpi_or_default(dpi, self.default_dpi);
        Ok(PageInput {
            image: crate::to_page_image(frame.width, frame.height, channels, &packed)?,
            dpi,
            source_bilevel: bilevel,
            dpi_assumed,
            text_layer: None,
        })
    }
}
