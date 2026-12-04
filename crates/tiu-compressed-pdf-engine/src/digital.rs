//! Rewrites PDFs with digitally created pages. Text, fonts and vector graphics
//! stay as they are; images are re-encoded (and reduced to the profile's
//! photo resolution) where that pays off, scan pages are
//! rebuilt as layers, and all data is packed again. Nothing is rendered.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use rayon::prelude::*;
use tiu_compressed_pdf_core::page::{PageStats, PdfValue};
use tiu_compressed_pdf_core::stage::{ColorModel, EncodedImage, ImageFilter, MaskFilter};
use tiu_compressed_pdf_core::{Bitmap, CancelToken, NoDebug, PageImage, ops};
use tiu_compressed_pdf_io::DigitalPdf;
use tiu_compressed_pdf_pdf::{Document, Replacement, WriterOptions, write_document};

use crate::{Engine, EngineError, FileReport, ProgressEvent};

/// Gray images with at most this share of mid tones count as black and white
/// (scanned signatures stored as JPEG).
const BILEVEL_MID_SHARE: f32 = 0.03;
/// A lossy replacement of a JPEG must be at most this large to be worth the
/// generation loss.
const JPEG_GAIN: f32 = 0.8;
/// The same for losslessly stored pictures.
const FLATE_GAIN: f32 = 0.5;
/// Losslessly stored images with fewer pixels or colors are graphics and stay.
const PHOTO_PIXELS: u64 = 65_536;
const PHOTO_COLORS: usize = 4_096;
/// Pictures are only scaled down if their sides shrink at least this much.
const WORTH_SCALING: f32 = 0.85;

type Dict = Vec<(Vec<u8>, PdfValue)>;

fn get<'a>(d: &'a Dict, key: &str) -> Option<&'a PdfValue> {
    d.iter()
        .find(|(k, _)| k.as_slice() == key.as_bytes())
        .map(|(_, v)| v)
}

fn pdf_name(s: &str) -> PdfValue {
    PdfValue::Name(s.as_bytes().to_vec())
}

fn entry(key: &str, v: PdfValue) -> (Vec<u8>, PdfValue) {
    (key.as_bytes().to_vec(), v)
}

/// The dictionary without the entries describing the old encoding.
fn without_encoding(d: &Dict) -> Dict {
    d.iter()
        .filter(|(k, _)| {
            !matches!(
                k.as_slice(),
                b"Filter" | b"DecodeParms" | b"Length" | b"Decode" | b"BitsPerComponent"
            )
        })
        .cloned()
        .collect()
}

/// `None` if the image is not black and white; else whether it is exactly so.
fn bilevel(img: &PageImage) -> Option<bool> {
    let PageImage::Gray(g) = img else {
        return None;
    };
    let (mut mid, mut exact) = (0u64, true);
    for y in 0..g.height() {
        for &v in g.row(y) {
            exact &= v == 0 || v == 255;
            mid += u64::from((48..208).contains(&v));
        }
    }
    let share = mid as f32 / (u64::from(g.width()) * u64::from(g.height())) as f32;
    (share <= BILEVEL_MID_SHARE).then_some(exact)
}

fn many_colors(img: &PageImage) -> bool {
    let size = img.size();
    if u64::from(size.width) * u64::from(size.height) < PHOTO_PIXELS {
        return false;
    }
    let mut seen = HashSet::new();
    for y in 0..size.height {
        for x in 0..size.width {
            seen.insert(img.rgb_at(x, y));
        }
        if seen.len() > PHOTO_COLORS {
            return true;
        }
    }
    // Gray pictures have at most 256 values.
    img.channels() == 1 && seen.len() > 128
}

impl Engine {
    /// A smaller encoding of the image object `n`, if there is one.
    /// `is_mask` marks transparency masks, which must stay exact.
    fn recompress_image(
        &self,
        doc: &DigitalPdf,
        n: u32,
        is_mask: bool,
        cancel: &CancelToken,
    ) -> Option<PdfValue> {
        let PdfValue::Stream { dict, data } = doc.objects.get(&n)? else {
            return None;
        };
        let (img, jpeg) = doc.image(n)?;
        let limit = (data.len() as f32 * if jpeg { JPEG_GAIN } else { FLATE_GAIN }) as usize;
        let mut out = without_encoding(dict);
        if let Some(exact) = bilevel(&img)
            && (exact || !is_mask)
        {
            let PageImage::Gray(g) = &img else {
                return None;
            };
            let bits = Bitmap::from_fn(g.size(), |x, y| g.pixel(x, y)[0] < 128);
            let m = self.pipeline().encode_bitmap(&bits, cancel).ok()?;
            let limit = if exact { data.len() - 1 } else { limit };
            if m.data.len() > limit {
                return None;
            }
            out.push(entry("BitsPerComponent", PdfValue::Int(1)));
            // In DeviceGray sample 0 is black, as it paints in image masks.
            if m.one_is_ink {
                let d = vec![PdfValue::Int(1), PdfValue::Int(0)];
                out.push(entry("Decode", PdfValue::Array(d)));
            }
            match m.filter {
                MaskFilter::Flate => out.push(entry("Filter", pdf_name("FlateDecode"))),
                MaskFilter::Jbig2 { globals: None } => {
                    out.push(entry("Filter", pdf_name("JBIG2Decode")));
                }
                MaskFilter::Jbig2 { .. } => return None,
                MaskFilter::CcittG4 { black_is_1 } => {
                    out.push(entry("Filter", pdf_name("CCITTFaxDecode")));
                    let parms = vec![
                        entry("K", PdfValue::Int(-1)),
                        entry("Columns", PdfValue::Int(m.size.width.into())),
                        entry("Rows", PdfValue::Int(m.size.height.into())),
                        entry("BlackIs1", PdfValue::Bool(black_is_1)),
                    ];
                    out.push(entry("DecodeParms", PdfValue::Dict(parms)));
                }
            }
            return Some(PdfValue::Stream {
                dict: out,
                data: m.data,
            });
        }
        if is_mask || !(jpeg || many_colors(&img)) {
            return None;
        }
        let img = self.reduce(img, doc.image_sizes.get(&n).copied());
        let size = img.size();
        let enc: EncodedImage = self.pipeline().encode_picture(&img, cancel).ok()?;
        let same_color = match enc.color {
            ColorModel::Gray => img.channels() == 1,
            ColorModel::Rgb => img.channels() == 3,
            ColorModel::Indexed(_) => false,
        };
        if enc.filter != ImageFilter::Dct
            || !same_color
            || enc.size != img.size()
            || enc.data.len() > limit
        {
            return None;
        }
        out.retain(|(k, _)| !matches!(k.as_slice(), b"Width" | b"Height"));
        out.push(entry("Width", PdfValue::Int(size.width.into())));
        out.push(entry("Height", PdfValue::Int(size.height.into())));
        out.push(entry("BitsPerComponent", PdfValue::Int(8)));
        out.push(entry("Filter", pdf_name("DCTDecode")));
        Some(PdfValue::Stream {
            dict: out,
            data: enc.data,
        })
    }

    /// Scales a picture down to the photo resolution of the profile, given
    /// the largest size in points it is shown at.
    fn reduce(&self, img: PageImage, shown: Option<(f32, f32)>) -> PageImage {
        let Some((w, h)) = shown.filter(|&(w, h)| w > 0.0 && h > 0.0) else {
            return img;
        };
        let size = img.size();
        let dpi = (size.width as f32 / w).min(size.height as f32 / h) * 72.0;
        let scale = self.config().photo.max_dpi / dpi;
        if scale < WORTH_SCALING {
            ops::downscale_page(&img, size.scaled(scale))
        } else {
            img
        }
    }

    pub(crate) fn compress_digital(
        &self,
        mut doc: DigitalPdf,
        input: &Path,
        output: &Path,
        progress: &(dyn Fn(ProgressEvent) + Sync),
        cancel: &CancelToken,
    ) -> Result<FileReport, EngineError> {
        let cfg = self.config();
        let input_bytes = std::fs::metadata(input)?.len();
        let count = doc.pages.len();
        progress(ProgressEvent::FileStarted {
            input: input.to_path_buf(),
            pages: count,
        });

        // Rebuild scan pages. A page that fails or does not shrink stays.
        let mut replaced = BTreeMap::new();
        let mut stats = vec![PageStats::default(); count];
        let chunk = rayon::current_num_threads().max(1);
        let indices: Vec<usize> = (0..count).collect();
        for part in indices.chunks(chunk) {
            if cancel.is_cancelled() {
                return Err(EngineError::Cancelled);
            }
            let mut inputs = Vec::new();
            for &i in part {
                if doc.pages[i].scan.is_some() {
                    match doc.scan_input(i) {
                        Ok(p) => inputs.push((i, p)),
                        Err(e) => log::warn!("page {}: kept as it is: {e}", i + 1),
                    }
                }
            }
            let results: Vec<_> = inputs
                .into_par_iter()
                .map(|(i, p)| (i, self.pipeline().run_page(p, &mut NoDebug, cancel)))
                .collect();
            for (i, r) in results {
                let page = match r {
                    Ok(p) => p,
                    Err(e) => {
                        log::warn!("page {}: kept as it is: {e}", i + 1);
                        continue;
                    }
                };
                let Some(scan) = doc.pages[i].scan else {
                    continue;
                };
                let s = &page.stats;
                if s.mask_bytes + s.foreground_bytes + s.background_bytes >= scan.bytes {
                    continue;
                }
                stats[i] = page.stats.clone();
                let text = (cfg.pdf.text_layer
                    != tiu_compressed_pdf_core::config::TextLayerMode::Drop)
                    .then(|| doc.text_layer(i))
                    .flatten();
                stats[i].text_layer = text.is_some();
                replaced.insert(
                    doc.pages[i].object,
                    (
                        scan.object,
                        Replacement {
                            page,
                            matrix: scan.matrix,
                            text,
                        },
                    ),
                );
            }
            for &i in part {
                progress(ProgressEvent::PageDone {
                    input: input.to_path_buf(),
                    page: i,
                });
            }
        }

        // Pack all data again, losslessly; images must then beat this.
        doc.objects.par_iter_mut().for_each(|(_, v)| deflate(v));

        // Re-encode images.
        let rebuilt: BTreeSet<u32> = replaced.values().map(|r| r.0).collect();
        let mut masks = BTreeSet::new();
        let mut images = Vec::new();
        for (&n, v) in &doc.objects {
            let PdfValue::Stream { dict, .. } = v else {
                continue;
            };
            if get(dict, "Subtype") != Some(&pdf_name("Image")) {
                continue;
            }
            images.push(n);
            for key in ["SMask", "Mask"] {
                if let Some(PdfValue::Ref(m)) = get(dict, key) {
                    masks.insert(*m);
                }
            }
        }
        let smaller: Vec<(u32, PdfValue)> = images
            .par_iter()
            .filter(|n| !rebuilt.contains(n))
            .filter_map(|&n| {
                if cancel.is_cancelled() {
                    return None;
                }
                self.recompress_image(&doc, n, masks.contains(&n), cancel)
                    .map(|v| (n, v))
            })
            .collect();
        doc.objects.extend(smaller);

        if cancel.is_cancelled() {
            return Err(EngineError::Cancelled);
        }

        let tmp = output.with_extension("pdf.part");
        let write = || -> Result<u64, EngineError> {
            let file = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
            write_document(
                file,
                WriterOptions {
                    object_streams: cfg.pdf.object_streams && !doc.pdf_a1,
                    keep_font_programs: cfg.pdf.text_layer
                        == tiu_compressed_pdf_core::config::TextLayerMode::KeepFonts,
                },
                &Document {
                    objects: &doc.objects,
                    root: doc.root,
                    info: doc.info,
                    version: &doc.version,
                    replaced: replaced.into_iter().map(|(k, v)| (k, v.1)).collect(),
                },
            )?;
            Ok(std::fs::metadata(&tmp)?.len())
        };
        let output_bytes = match write() {
            Ok(n) if n < input_bytes => n,
            other => {
                let _ = std::fs::remove_file(&tmp);
                return Err(other.err().unwrap_or(EngineError::NotSmaller));
            }
        };
        std::fs::rename(&tmp, output)?;
        Ok(FileReport {
            input: input.to_path_buf(),
            output: output.to_path_buf(),
            input_bytes,
            output_bytes,
            pages: stats,
            failed: Vec::new(),
        })
    }
}

/// Compresses unfiltered streams and deflates Flate streams again, keeping
/// whichever is smaller. XMP metadata stays readable (PDF/A).
fn deflate(v: &mut PdfValue) {
    let PdfValue::Stream { dict, data } = v else {
        return;
    };
    if get(dict, "Type") == Some(&pdf_name("Metadata")) || get(dict, "F").is_some() {
        return;
    }
    let flate = pdf_name("FlateDecode");
    let raw = match get(dict, "Filter") {
        None if get(dict, "DecodeParms").is_none() => None,
        Some(f) if *f == flate || *f == PdfValue::Array(vec![flate.clone()]) => {
            match miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(data, 1 << 29) {
                Ok(raw) => Some(raw),
                Err(_) => return,
            }
        }
        _ => return,
    };
    let unfiltered = raw.is_none();
    let packed = miniz_oxide::deflate::compress_to_vec_zlib(raw.as_deref().unwrap_or(data), 9);
    // A new filter entry costs a few bytes.
    let overhead = if unfiltered { 20 } else { 0 };
    if packed.len() + overhead < data.len() {
        *data = packed;
        if unfiltered {
            dict.push(entry("Filter", flate));
        }
    }
}
