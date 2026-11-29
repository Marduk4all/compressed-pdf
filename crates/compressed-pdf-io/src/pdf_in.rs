//! Image-PDF input: extracts the main raster image of each page.
//!
//! This is not a PDF renderer. Each page must consist of (essentially) one
//! scanned image; other content such as an OCR text layer is ignored. The
//! largest image XObject of the page is taken and its resolution derived
//! from the page's MediaBox.
//!
//! Supported filters: DCTDecode, FlateDecode (with PNG/TIFF predictors),
//! CCITTFaxDecode (Group 4). Color spaces: DeviceGray/RGB/CMYK, ICCBased,
//! Indexed, 1-bit and 8-bit. JBIG2 and JPEG 2000 are reported as unsupported.

use compressed_pdf_core::page::{PageInput, PageSource};
use compressed_pdf_core::{InputError, Size};

use lopdf::{Dictionary, Document, Object, ObjectId};

pub struct PdfSource {
    doc: Document,
    pages: Vec<ObjectId>,
    default_dpi: f32,
}

fn corrupt(e: impl std::fmt::Display) -> InputError {
    InputError::Corrupt(format!("PDF: {e}"))
}

fn unsupported(m: impl std::fmt::Display) -> InputError {
    InputError::Unsupported(format!("PDF: {m}"))
}

impl PdfSource {
    pub fn new(data: Vec<u8>, default_dpi: f32) -> Result<Self, InputError> {
        let mut doc = Document::load_mem(&data).map_err(corrupt)?;
        if doc.is_encrypted() {
            doc.decrypt("")
                .map_err(|_| unsupported("encrypted with a password"))?;
        }
        let pages = doc.get_pages().into_values().collect();
        Ok(PdfSource {
            doc,
            pages,
            default_dpi,
        })
    }
}

fn num(o: &Object) -> Option<f32> {
    match o {
        Object::Integer(i) => Some(*i as f32),
        Object::Real(r) => Some(*r),
        _ => None,
    }
}

/// Looks up `key` in the page or its ancestors (inheritable attributes).
fn inherited<'a>(doc: &'a Document, mut page: &'a Dictionary, key: &[u8]) -> Option<&'a Object> {
    for _ in 0..32 {
        if let Ok(v) = page.get(key) {
            return doc.dereference(v).ok().map(|(_, o)| o);
        }
        let parent = page.get(b"Parent").ok()?.as_reference().ok()?;
        page = doc.get_dictionary(parent).ok()?;
    }
    None
}

fn deref<'a>(doc: &'a Document, o: &'a Object) -> &'a Object {
    doc.dereference(o).map(|(_, o)| o).unwrap_or(o)
}

/// Undoes PNG (10–15) or TIFF (2) predictors.
fn unpredict(
    data: Vec<u8>,
    parms: Option<&Dictionary>,
    doc: &Document,
) -> Result<Vec<u8>, InputError> {
    let get = |k: &[u8], d: i64| {
        parms
            .and_then(|p| p.get(k).ok())
            .map(|o| deref(doc, o))
            .and_then(|o| o.as_i64().ok())
            .unwrap_or(d)
    };
    let predictor = get(b"Predictor", 1);
    if predictor < 2 {
        return Ok(data);
    }
    let colors = get(b"Colors", 1) as usize;
    let bpc = get(b"BitsPerComponent", 8) as usize;
    let columns = get(b"Columns", 1) as usize;
    let bpp = (colors * bpc).div_ceil(8).max(1);
    let row = (colors * bpc * columns).div_ceil(8);
    if predictor == 2 {
        if bpc != 8 {
            return Err(unsupported("TIFF predictor with bpc != 8"));
        }
        let mut d = data;
        for r in d.chunks_mut(row) {
            for i in bpp..r.len() {
                r[i] = r[i].wrapping_add(r[i - bpp]);
            }
        }
        return Ok(d);
    }
    let mut out = Vec::with_capacity(data.len());
    let mut prev = vec![0u8; row];
    for chunk in data.chunks(row + 1) {
        if chunk.len() < row + 1 {
            break;
        }
        let (ft, src) = (chunk[0], &chunk[1..]);
        let mut cur = src.to_vec();
        for i in 0..row {
            let a = if i >= bpp { cur[i - bpp] as i32 } else { 0 };
            let b = prev[i] as i32;
            let c = if i >= bpp { prev[i - bpp] as i32 } else { 0 };
            let pred = match ft {
                0 => 0,
                1 => a,
                2 => b,
                3 => (a + b) / 2,
                4 => {
                    let p = a + b - c;
                    let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
                    if pa <= pb && pa <= pc {
                        a
                    } else if pb <= pc {
                        b
                    } else {
                        c
                    }
                }
                _ => return Err(corrupt("bad PNG predictor")),
            };
            cur[i] = (cur[i] as i32 + pred) as u8;
        }
        out.extend_from_slice(&cur);
        prev = cur;
    }
    Ok(out)
}

enum Cs {
    Gray,
    Rgb,
    Cmyk,
    Indexed { base: Box<Cs>, table: Vec<u8> },
}

impl Cs {
    fn components(&self) -> usize {
        match self {
            Cs::Gray | Cs::Indexed { .. } => 1,
            Cs::Rgb => 3,
            Cs::Cmyk => 4,
        }
    }
}

fn color_space(doc: &Document, o: &Object) -> Result<Cs, InputError> {
    match deref(doc, o) {
        Object::Name(n) => match n.as_slice() {
            b"DeviceGray" | b"CalGray" | b"G" => Ok(Cs::Gray),
            b"DeviceRGB" | b"CalRGB" | b"RGB" => Ok(Cs::Rgb),
            b"DeviceCMYK" | b"CMYK" => Ok(Cs::Cmyk),
            other => Err(unsupported(format!(
                "color space {}",
                String::from_utf8_lossy(other)
            ))),
        },
        Object::Array(a) => {
            let name = a.first().and_then(|o| o.as_name().ok()).unwrap_or(b"");
            match name {
                b"ICCBased" => {
                    let n = a
                        .get(1)
                        .map(|o| deref(doc, o))
                        .and_then(|o| o.as_stream().ok())
                        .and_then(|s| s.dict.get(b"N").ok().and_then(|n| n.as_i64().ok()))
                        .unwrap_or(3);
                    Ok(match n {
                        1 => Cs::Gray,
                        4 => Cs::Cmyk,
                        _ => Cs::Rgb,
                    })
                }
                b"CalGray" => Ok(Cs::Gray),
                b"CalRGB" => Ok(Cs::Rgb),
                b"Indexed" | b"I" => {
                    let base = color_space(
                        doc,
                        a.get(1).ok_or_else(|| corrupt("Indexed without base"))?,
                    )?;
                    let table = match a.get(3).map(|o| deref(doc, o)) {
                        Some(Object::String(s, _)) => s.clone(),
                        Some(Object::Stream(s)) => s.decompressed_content().map_err(corrupt)?,
                        _ => return Err(corrupt("Indexed without lookup table")),
                    };
                    Ok(Cs::Indexed {
                        base: Box::new(base),
                        table,
                    })
                }
                other => Err(unsupported(format!(
                    "color space {}",
                    String::from_utf8_lossy(other)
                ))),
            }
        }
        _ => Err(corrupt("invalid color space")),
    }
}

fn cmyk_to_rgb(c: u8, m: u8, y: u8, k: u8) -> [u8; 3] {
    let f = |v: u8| ((255 - v as u32) * (255 - k as u32) / 255) as u8;
    [f(c), f(m), f(y)]
}

/// Converts samples (8-bit, `n` components) into (channels, pixels).
fn to_gray_or_rgb(cs: &Cs, samples: &[u8], n_px: usize) -> Result<(usize, Vec<u8>), InputError> {
    Ok(match cs {
        Cs::Gray => (1, samples[..n_px].to_vec()),
        Cs::Rgb => (3, samples[..n_px * 3].to_vec()),
        Cs::Cmyk => (
            3,
            samples[..n_px * 4]
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|p| cmyk_to_rgb(p[0], p[1], p[2], p[3]))
                .collect(),
        ),
        Cs::Indexed { base, table } => {
            let bn = base.components();
            let mut rgb = Vec::with_capacity(n_px * 3);
            for &i in &samples[..n_px] {
                let o = i as usize * bn;
                let e = table
                    .get(o..o + bn)
                    .ok_or_else(|| corrupt("palette index out of range"))?;
                match bn {
                    1 => rgb.extend_from_slice(&[e[0], e[0], e[0]]),
                    3 => rgb.extend_from_slice(e),
                    _ => rgb.extend_from_slice(&cmyk_to_rgb(e[0], e[1], e[2], e[3])),
                }
            }
            (3, rgb)
        }
    })
}

/// Expands packed samples of `bpc` < 8 bits to 8-bit, rows padded to bytes.
fn expand_bits(data: &[u8], w: usize, h: usize, comps: usize, bpc: usize, scale: bool) -> Vec<u8> {
    let row_bytes = (w * comps * bpc).div_ceil(8);
    let max = (1u32 << bpc) - 1;
    let mut out = Vec::with_capacity(w * h * comps);
    for row in data.chunks(row_bytes).take(h) {
        for i in 0..w * comps {
            let bit = i * bpc;
            let byte = row.get(bit / 8).copied().unwrap_or(0);
            let v = (byte >> (8 - bpc - bit % 8)) as u32 & max;
            out.push(if scale {
                (v * 255 / max) as u8
            } else {
                v as u8
            });
        }
    }
    out
}

impl PageSource for PdfSource {
    fn page_count(&self) -> usize {
        self.pages.len()
    }

    fn page(&mut self, index: usize) -> Result<PageInput, InputError> {
        let mut p = self.page_image(index)?;
        let pid = self.pages[index];
        let doc = &self.doc;
        if let Ok(page) = doc.get_dictionary(pid) {
            let resources = inherited(doc, page, b"Resources").and_then(|o| o.as_dict().ok());
            let origin = inherited(doc, page, b"MediaBox")
                .and_then(|o| o.as_array().ok())
                .and_then(|a| Some((num(deref(doc, a.first()?))?, num(deref(doc, a.get(1)?))?)))
                .unwrap_or((0.0, 0.0));
            p.text_layer = crate::pdf_text::extract(doc, pid, resources, origin);
        }
        Ok(p)
    }
}

impl PdfSource {
    /// The page's main image (see module docs).
    fn page_image(&mut self, index: usize) -> Result<PageInput, InputError> {
        let doc = &self.doc;
        let pid = *self.pages.get(index).ok_or(InputError::PageIndex(index))?;
        let page = doc.get_dictionary(pid).map_err(corrupt)?;
        let images = doc.get_page_images(pid).map_err(corrupt)?;
        let img = images
            .iter()
            .max_by_key(|i| (i.width * i.height, std::cmp::Reverse(i.id)))
            .ok_or_else(|| unsupported("page contains no image"))?;
        // Several page-sized images = layered page (e.g. already MRC-compressed).
        let aspect = img.width as f64 / img.height as f64;
        let layered = images
            .iter()
            .filter(|i| {
                i.height > 0
                    && ((i.width as f64 / i.height as f64) / aspect - 1.0).abs() < 0.03
                    && i.width * 5 >= img.width
            })
            .count();
        if layered > 1 {
            return Err(unsupported(
                "page consists of several stacked images (already MRC-compressed?)",
            ));
        }
        let (w, h) = (img.width as usize, img.height as usize);
        if w == 0 || h == 0 || w > 60000 || h > 60000 {
            return Err(corrupt("invalid image size"));
        }
        let dict = img.origin_dict;
        // Resolution from MediaBox (assumes the image fills the page).
        let dpi = inherited(doc, page, b"MediaBox")
            .and_then(|o| o.as_array().ok())
            .and_then(|a| {
                let v: Vec<f32> = a.iter().filter_map(|o| num(deref(doc, o))).collect();
                (v.len() == 4).then(|| ((v[2] - v[0]).abs(), (v[3] - v[1]).abs()))
            });
        let dpi = dpi.and_then(|(pw, ph)| {
            (pw > 0.0 && ph > 0.0).then(|| (w as f32 / (pw / 72.0), h as f32 / (ph / 72.0)))
        });
        let (dpi, dpi_assumed) = crate::dpi_or_default(dpi, self.default_dpi);

        let filters = img.filters.clone().unwrap_or_default();
        let parms_list: Vec<Option<&Dictionary>> =
            match dict.get(b"DecodeParms").map(|o| deref(doc, o)) {
                Ok(Object::Dictionary(d)) => vec![Some(d)],
                Ok(Object::Array(a)) => a.iter().map(|o| deref(doc, o).as_dict().ok()).collect(),
                _ => vec![None],
            };
        let image_mask = dict
            .get(b"ImageMask")
            .ok()
            .and_then(|o| o.as_bool().ok())
            .unwrap_or(false);
        let bpc = if image_mask {
            1
        } else {
            img.bits_per_component.unwrap_or(8) as usize
        };
        let decode_inverted = dict
            .get(b"Decode")
            .ok()
            .and_then(|o| deref(doc, o).as_array().ok())
            .and_then(|a| a.first().and_then(|o| num(deref(doc, o))))
            .is_some_and(|v| v > 0.5);

        // Run the filter chain.
        let mut data = img.content.to_vec();
        for (i, f) in filters.iter().enumerate() {
            let parms = parms_list.get(i).copied().flatten();
            match f.as_str() {
                "FlateDecode" | "Fl" => {
                    data = miniz_oxide::inflate::decompress_to_vec_zlib(&data)
                        .map_err(|e| corrupt(format!("inflate: {e:?}")))?;
                    data = unpredict(data, parms, doc)?;
                }
                "DCTDecode" | "DCT" => {
                    // Decoded by the JPEG reader, which also knows the color model.
                    let mut src = crate::jpeg::JpegSource::new(data, dpi.mean())?;
                    let mut p = src.page(0)?;
                    p.dpi = dpi;
                    p.dpi_assumed = dpi_assumed;
                    return Ok(p);
                }
                "CCITTFaxDecode" | "CCF" => {
                    let k = parms
                        .and_then(|p| p.get(b"K").ok())
                        .and_then(|o| o.as_i64().ok())
                        .unwrap_or(0);
                    if k >= 0 {
                        return Err(unsupported("CCITT Group 3 (K >= 0) is not supported yet"));
                    }
                    let black_is_1 = parms
                        .and_then(|p| p.get(b"BlackIs1").ok())
                        .and_then(|o| o.as_bool().ok())
                        .unwrap_or(false);
                    let bits = compressed_pdf_codecs::ccitt::decode_g4(
                        &data,
                        Size::new(w as u32, h as u32),
                    )
                    .map_err(corrupt)?;
                    // decode_g4: black → 1. Convert to sample bits as the filter would output.
                    let mut packed = bits.to_packed();
                    if !black_is_1 {
                        packed.iter_mut().for_each(|b| *b = !*b);
                    }
                    data = packed;
                }
                "JBIG2Decode" => return Err(unsupported("JBIG2 images are not supported yet")),
                "JPXDecode" => return Err(unsupported("JPEG 2000 images are not supported yet")),
                other => return Err(unsupported(format!("filter {other}"))),
            }
        }

        if bpc == 1 && (image_mask || color_space_is_gray(doc, dict)) {
            // 1-bit: sample 0 = black unless Decode [1 0] (or image mask, where 0 paints).
            let samples = expand_bits(&data, w, h, 1, 1, false);
            let black_is = if image_mask {
                !decode_inverted
            } else {
                decode_inverted
            };
            let gray: Vec<u8> = samples
                .iter()
                .map(|&s| if (s == 0) == black_is { 0 } else { 255 })
                .collect();
            return Ok(PageInput {
                image: crate::to_page_image(w as u32, h as u32, 1, &gray)?,
                dpi,
                source_bilevel: true,
                dpi_assumed,
                text_layer: None,
            });
        }
        let cs = color_space(
            doc,
            dict.get(b"ColorSpace")
                .map_err(|_| corrupt("image without color space"))?,
        )?;
        let comps = cs.components();
        let is_indexed = matches!(cs, Cs::Indexed { .. });
        let samples = match bpc {
            8 => data,
            1 | 2 | 4 => expand_bits(&data, w, h, comps, bpc, !is_indexed),
            16 => data.as_chunks::<2>().0.iter().map(|c| c[0]).collect(),
            _ => return Err(unsupported(format!("{bpc} bits per component"))),
        };
        if samples.len() < w * h * comps {
            return Err(corrupt("image data too short"));
        }
        let mut samples = samples;
        if decode_inverted && !is_indexed {
            samples.iter_mut().for_each(|s| *s = 255 - *s);
        }
        let (channels, px) = to_gray_or_rgb(&cs, &samples, w * h)?;
        Ok(PageInput {
            image: crate::to_page_image(w as u32, h as u32, channels, &px)?,
            dpi,
            source_bilevel: false,
            dpi_assumed,
            text_layer: None,
        })
    }
}

fn color_space_is_gray(doc: &Document, dict: &Dictionary) -> bool {
    dict.get(b"ColorSpace")
        .ok()
        .map(|o| matches!(color_space(doc, o), Ok(Cs::Gray)))
        .unwrap_or(true)
}
