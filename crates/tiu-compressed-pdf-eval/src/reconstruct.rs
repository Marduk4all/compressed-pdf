//! Re-renders an `MrcPage` from its encoded layers.

use tiu_compressed_pdf_core::page::{MrcPage, PageLayer};
use tiu_compressed_pdf_core::stage::{
    ColorModel, EncodedImage, EncodedMask, ImageFilter, MaskFilter,
};
use tiu_compressed_pdf_core::{Bitmap, PageImage, RgbImage, Size};

fn err(m: impl std::fmt::Display) -> String {
    m.to_string()
}

/// Decodes an encoded image into RGB.
pub fn decode_image(e: &EncodedImage) -> Result<RgbImage, String> {
    let img = match e.filter {
        ImageFilter::Dct => tiu_compressed_pdf_io::decode_jpeg(&e.data).map_err(err)?,
        ImageFilter::Flate { .. } => {
            let raw = tiu_compressed_pdf_codecs::flate::unzlib(&e.data).map_err(err)?;
            let (w, h) = (e.size.width, e.size.height);
            match &e.color {
                ColorModel::Gray => PageImage::Gray(
                    tiu_compressed_pdf_core::GrayImage::from_packed(e.size, &raw).map_err(err)?,
                ),
                ColorModel::Rgb => {
                    PageImage::Rgb(RgbImage::from_packed(e.size, &raw).map_err(err)?)
                }
                ColorModel::Indexed(p) => {
                    let px: Vec<u8> = raw
                        .iter()
                        .take((w * h) as usize)
                        .flat_map(|&i| p.get(i as usize).copied().unwrap_or([0; 3]))
                        .collect();
                    PageImage::Rgb(RgbImage::from_packed(e.size, &px).map_err(err)?)
                }
            }
        }
    };
    Ok(match img {
        PageImage::Rgb(c) => c,
        PageImage::Gray(g) => {
            let px: Vec<u8> = g.to_packed().iter().flat_map(|&v| [v, v, v]).collect();
            RgbImage::from_packed(g.size(), &px).map_err(err)?
        }
    })
}

/// Decodes a mask exactly as a PDF viewer would and returns where it paints.
///
/// 1. The filter produces samples: Flate = raw bits; CCITT (BlackIs1 false)
///    and JBIG2 output black as 0.
/// 2. `/Decode [1 0]` (written when `one_is_ink`) inverts the samples.
/// 3. Image masks paint where the decoded sample is 0.
///
/// Emulating the viewer (instead of trusting `one_is_ink`) lets the
/// evaluation catch polarity bugs.
pub fn decode_mask(m: &EncodedMask) -> Result<Bitmap, String> {
    // `samples`: 1 bits as the PDF filter would output them.
    let samples = match &m.filter {
        MaskFilter::Flate => {
            let raw = tiu_compressed_pdf_codecs::flate::unzlib(&m.data).map_err(err)?;
            let stride = (m.size.width as usize).div_ceil(8);
            Bitmap::from_fn(m.size, |x, y| {
                raw.get(y as usize * stride + x as usize / 8)
                    .is_some_and(|b| b & (0x80 >> (x % 8)) != 0)
            })
        }
        MaskFilter::CcittG4 { black_is_1 } => {
            let black =
                tiu_compressed_pdf_codecs::ccitt::decode_g4(&m.data, m.size).map_err(err)?;
            if *black_is_1 { black } else { black.inverted() }
        }
        MaskFilter::Jbig2 { .. } => {
            tiu_compressed_pdf_codecs::jbig2::decode_generic(&m.data, m.size)
                .map_err(err)?
                .inverted()
        }
    };
    // Decode [1 0] inverts; then paint where the sample is 0.
    Ok(if m.one_is_ink {
        samples
    } else {
        samples.inverted()
    })
}

/// Bilinear sample of `img` at the centre of target pixel (x, y) of a `t`-sized raster.
fn sample(img: &RgbImage, t: Size, x: u32, y: u32) -> [u8; 3] {
    let (sw, sh) = (img.width() as i64, img.height() as i64);
    // Fixed point with 8 fractional bits.
    let fx =
        (((2 * x as i64 + 1) * sw * 256) / (2 * t.width as i64) - 128).clamp(0, (sw - 1) * 256);
    let fy =
        (((2 * y as i64 + 1) * sh * 256) / (2 * t.height as i64) - 128).clamp(0, (sh - 1) * 256);
    let (x0, y0) = ((fx >> 8) as u32, (fy >> 8) as u32);
    let (ax, ay) = ((fx & 255) as u32, (fy & 255) as u32);
    let x1 = (x0 + 1).min(sw as u32 - 1);
    let y1 = (y0 + 1).min(sh as u32 - 1);
    let (p00, p10, p01, p11) = (
        img.pixel(x0, y0),
        img.pixel(x1, y0),
        img.pixel(x0, y1),
        img.pixel(x1, y1),
    );
    std::array::from_fn(|c| {
        let top = p00[c] as u32 * (256 - ax) + p10[c] as u32 * ax;
        let bot = p01[c] as u32 * (256 - ax) + p11[c] as u32 * ax;
        ((top * (256 - ay) + bot * ay + 32768) >> 16) as u8
    })
}

/// Nearest-neighbour lookup of a mask for target pixel (x, y).
fn mask_at(m: &Bitmap, t: Size, x: u32, y: u32) -> bool {
    m.get(
        (x as u64 * m.width() as u64 / t.width as u64) as u32,
        (y as u64 * m.height() as u64 / t.height as u64) as u32,
    )
}

/// Result of reconstruction: the composed page and the union of all masks.
pub struct Reconstruction {
    pub image: RgbImage,
    pub ink: Bitmap,
}

/// Renders `page` at `size` pixels (full-page layers assumed, as the
/// pipeline produces them).
pub fn reconstruct(page: &MrcPage, size: Size) -> Result<Reconstruction, String> {
    let mut out = RgbImage::new_filled(size, 255);
    let mut ink = Bitmap::new(size);
    for layer in &page.layers {
        match layer {
            // Invisible text does not change the rendered page.
            PageLayer::Text(_) => {}
            PageLayer::Fill { color, .. } => {
                for y in 0..size.height {
                    for x in 0..size.width {
                        out.set_pixel(x, y, *color);
                    }
                }
            }
            PageLayer::Image { image, .. } => {
                let img = decode_image(image)?;
                for y in 0..size.height {
                    for x in 0..size.width {
                        out.set_pixel(x, y, sample(&img, size, x, y));
                    }
                }
            }
            PageLayer::MaskedImage { image, mask, .. } => {
                let img = decode_image(image)?;
                let m = decode_mask(mask)?;
                for y in 0..size.height {
                    for x in 0..size.width {
                        if mask_at(&m, size, x, y) {
                            out.set_pixel(x, y, sample(&img, size, x, y));
                            ink.set(x, y, true);
                        }
                    }
                }
            }
            PageLayer::Stencil { mask, color, .. } => {
                let m = decode_mask(mask)?;
                for y in 0..size.height {
                    for x in 0..size.width {
                        if mask_at(&m, size, x, y) {
                            out.set_pixel(x, y, *color);
                            ink.set(x, y, true);
                        }
                    }
                }
            }
        }
    }
    Ok(Reconstruction { image: out, ink })
}
