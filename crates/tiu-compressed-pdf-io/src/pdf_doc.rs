//! PDFs that are more than a stack of plain scans (digitally created pages,
//! rotated or inset scans, annotations, bookmarks, forms): the whole object
//! graph is handed on, so that the document can be rewritten without losing
//! anything. Scan pages inside it are marked and can be rebuilt individually.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use lopdf::xref::XrefEntry;
use lopdf::{Document, Object, ObjectId};
use tiu_compressed_pdf_core::page::{PageInput, PdfValue, TextLayer};
use tiu_compressed_pdf_core::{Dpi, InputError, PageImage};

use crate::pdf_in::PdfSource;
use crate::pdf_text::Collector;

/// The image a scan page can be rebuilt from.
#[derive(Clone, Copy, Debug)]
pub struct ScanImage {
    /// Object number of the image.
    pub object: u32,
    /// Maps the unit square to page coordinates.
    pub matrix: [f32; 6],
    /// Stored bytes of the image and its masks.
    pub bytes: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct DigitalPage {
    /// Object number of the page dictionary.
    pub object: u32,
    /// Set if rebuilding the page from this image loses nothing visible.
    pub scan: Option<ScanImage>,
}

/// A PDF that is rewritten as a document.
pub struct DigitalPdf {
    source: PdfSource,
    /// All objects reachable from catalog and info dictionary, by number.
    pub objects: BTreeMap<u32, PdfValue>,
    pub root: u32,
    pub info: Option<u32>,
    /// Header version, e.g. `1.4`.
    pub version: String,
    /// PDF/A-1 forbids object streams.
    pub pdf_a1: bool,
    pub pages: Vec<DigitalPage>,
    /// Largest drawn size in points of images whose uses are all known.
    pub image_sizes: BTreeMap<u32, (f32, f32)>,
}

fn unsupported(m: &str) -> InputError {
    InputError::Unsupported(format!("PDF: {m}"))
}

/// Opens `path` if it is a PDF that must be rewritten as a document. Returns
/// `None` for other formats and for PDFs consisting of plain scans only.
pub fn open_digital(path: &Path, default_dpi: f32) -> Result<Option<DigitalPdf>, InputError> {
    let data = std::fs::read(path)?;
    if crate::detect(&data) != Some(crate::Format::Pdf) {
        return Ok(None);
    }
    let source = PdfSource::new(data, default_dpi)?;
    let scans: Vec<_> = (0..source.pages.len())
        .map(|i| source.scan_placement(i))
        .collect();
    let plain = scans.iter().enumerate().all(|(i, s)| {
        s.as_ref()
            .is_ok_and(|(_, placement)| source.is_plain_scan(i, placement))
    });
    if plain && !source.has_document_features() {
        return Ok(None);
    }
    let doc = &source.doc;
    if doc.was_encrypted() || doc.trailer.has(b"Encrypt") {
        return Err(unsupported(
            "encrypted; rewriting would remove its protection",
        ));
    }
    let root = doc
        .trailer
        .get(b"Root")
        .and_then(Object::as_reference)
        .map_err(|e| InputError::Corrupt(format!("PDF: {e}")))?;
    let info = doc.trailer.get(b"Info").and_then(Object::as_reference).ok();
    let objects = collect(doc, [Some(root), info].into_iter().flatten())?;
    let signed = objects.values().any(|v| match v {
        PdfValue::Dict(d) => d.iter().any(|(k, _)| k.as_slice() == b"ByteRange"),
        _ => false,
    });
    if signed {
        return Err(unsupported(
            "digitally signed; rewriting would invalidate the signature",
        ));
    }
    let pages = source
        .pages
        .iter()
        .zip(&scans)
        .map(|(pid, scan)| DigitalPage {
            object: pid.0,
            scan: scan
                .as_ref()
                .ok()
                .filter(|(_, p)| p.clean)
                .map(|(id, p)| ScanImage {
                    object: id.0,
                    matrix: p.matrix,
                    bytes: stored_bytes(doc, *id),
                }),
        })
        .collect();
    let image_sizes = crate::pdf_scan::display_sizes(
        doc,
        source.pages.iter().filter_map(|&pid| {
            let page = doc.get_dictionary(pid).ok()?;
            let resources =
                crate::pdf_in::inherited(doc, page, b"Resources").and_then(|o| o.as_dict().ok());
            let unit = page
                .get(b"UserUnit")
                .and_then(Object::as_float)
                .unwrap_or(1.0);
            Some((pid, resources, unit))
        }),
    );
    Ok(Some(DigitalPdf {
        image_sizes,
        version: doc.version.clone(),
        pdf_a1: is_pdf_a1(doc, root),
        root: root.0,
        info: info.map(|i| i.0),
        objects,
        pages,
        source,
    }))
}

fn references(v: &PdfValue, out: &mut Vec<u32>) {
    match v {
        PdfValue::Ref(r) => out.push(*r),
        PdfValue::Array(a) => a.iter().for_each(|x| references(x, out)),
        PdfValue::Dict(d) => d.iter().for_each(|(_, x)| references(x, out)),
        PdfValue::Stream { dict, .. } => dict
            .iter()
            .filter(|(k, _)| k.as_slice() != b"Length")
            .for_each(|(_, x)| references(x, out)),
        _ => {}
    }
}

/// Converts all objects reachable from `start`. Iterative, as object chains
/// (outlines) can be very long.
fn collect(
    doc: &Document,
    start: impl Iterator<Item = ObjectId>,
) -> Result<BTreeMap<u32, PdfValue>, InputError> {
    let ids: BTreeMap<u32, ObjectId> = doc.objects.keys().map(|&id| (id.0, id)).collect();
    let mut out = BTreeMap::new();
    let mut todo: Vec<u32> = start.map(|id| id.0).collect();
    let mut seen: BTreeSet<u32> = todo.iter().copied().collect();
    while let Some(n) = todo.pop() {
        let Some(object) = ids.get(&n).and_then(|id| doc.get_object(*id).ok()) else {
            // A reference to a free object is legal; a listed object that
            // could not be read would silently go missing.
            if matches!(
                doc.reference_table.get(n),
                Some(XrefEntry::Normal { .. } | XrefEntry::Compressed { .. })
            ) {
                return Err(InputError::Corrupt(format!("PDF: object {n} unreadable")));
            }
            continue;
        };
        let value = Collector::shallow(doc, object);
        let mut refs = Vec::new();
        references(&value, &mut refs);
        todo.extend(refs.into_iter().filter(|r| seen.insert(*r)));
        out.insert(n, value);
    }
    Ok(out)
}

fn stored_bytes(doc: &Document, id: ObjectId) -> usize {
    let Ok(s) = doc.get_object(id).and_then(Object::as_stream) else {
        return 0;
    };
    let mask: usize = [b"SMask".as_slice(), b"Mask"]
        .iter()
        .filter_map(|k| s.dict.get(k).and_then(Object::as_reference).ok())
        .filter_map(|m| doc.get_object(m).and_then(Object::as_stream).ok())
        .map(|m| m.content.len())
        .sum();
    s.content.len() + mask
}

fn is_pdf_a1(doc: &Document, root: ObjectId) -> bool {
    let Some(xmp) = doc
        .get_dictionary(root)
        .and_then(|c| c.get(b"Metadata"))
        .and_then(Object::as_reference)
        .and_then(|m| doc.get_object(m))
        .and_then(Object::as_stream)
        .ok()
        .map(|s| {
            s.decompressed_content()
                .unwrap_or_else(|_| s.content.clone())
        })
    else {
        return false;
    };
    let text = String::from_utf8_lossy(&xmp);
    ["part>1<", "part=\"1\"", "part='1'"]
        .iter()
        .any(|p| text.contains(&format!("pdfaid:{p}")))
}

impl DigitalPdf {
    /// Decodes an image for re-encoding, if it is of a kind that allows it.
    /// The flag tells whether it is stored as JPEG.
    pub fn image(&self, object: u32) -> Option<(PageImage, bool)> {
        self.source
            .decode_xobject((object, self.generation(object)))
    }

    fn generation(&self, object: u32) -> u16 {
        self.source
            .doc
            .objects
            .range((object, 0)..=(object, u16::MAX))
            .next()
            .map_or(0, |(id, _)| id.1)
    }

    /// The raster of a scan page, with its resolution as placed on the page.
    pub fn scan_input(&mut self, index: usize) -> Result<PageInput, InputError> {
        let scan = self
            .pages
            .get(index)
            .and_then(|p| p.scan)
            .ok_or(InputError::PageIndex(index))?;
        let mut input = self.source.page_image(index)?;
        let m = scan.matrix;
        let (w, h) = (m[0].hypot(m[1]), m[2].hypot(m[3]));
        let size = input.image.size();
        if w > 0.0 && h > 0.0 {
            let (dpi, assumed) = crate::dpi_or_default(
                Some((size.width as f32 * 72.0 / w, size.height as f32 * 72.0 / h)),
                Dpi::uniform(300.0).x,
            );
            input.dpi = dpi;
            input.dpi_assumed = assumed;
        }
        Ok(input)
    }

    /// Invisible text of a page, in the page's own coordinates. Its
    /// references point into [`DigitalPdf::objects`].
    pub fn text_layer(&self, index: usize) -> Option<TextLayer> {
        let pid = *self.source.pages.get(index)?;
        let doc = &self.source.doc;
        let page = doc.get_dictionary(pid).ok()?;
        let resources =
            crate::pdf_in::inherited(doc, page, b"Resources").and_then(|o| o.as_dict().ok());
        crate::pdf_text::extract(doc, pid, resources, (0.0, 0.0))
    }
}
