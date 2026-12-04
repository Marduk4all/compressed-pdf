//! Checks that a PDF page really is a scan, i.e. that its main image is what
//! the page shows. Without this a digitally created page with a logo would be
//! "compressed" into that logo, stretched over the whole page.
//!
//! The content stream (including form XObjects) is walked to find where the
//! image is drawn and whether visible text is painted afterwards.

use std::collections::{BTreeMap, BTreeSet};

use lopdf::{Dictionary, Document, Object, ObjectId};
use tiu_compressed_pdf_core::InputError;

use crate::pdf_text::{instructions, name_bytes};

/// Share of the page the image has to cover. Leaves room for scans placed
/// with a small margin.
const MIN_COVERAGE: f32 = 0.8;
const MAX_FORM_DEPTH: usize = 8;

/// PDF transformation matrix `[a b c d e f]`.
pub(crate) type Matrix = [f32; 6];
const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// `m` applied first, then `n`.
fn concat(m: Matrix, n: Matrix) -> Matrix {
    [
        m[0] * n[0] + m[1] * n[2],
        m[0] * n[1] + m[1] * n[3],
        m[2] * n[0] + m[3] * n[2],
        m[2] * n[1] + m[3] * n[3],
        m[4] * n[0] + m[5] * n[2] + n[4],
        m[4] * n[1] + m[5] * n[3] + n[5],
    ]
}

/// Share of `page` (`[x0 y0 x1 y1]`) inside the bounding box of the unit
/// square transformed by `m`.
fn coverage(m: Matrix, page: [f32; 4]) -> f32 {
    let xs = [m[4], m[4] + m[0], m[4] + m[2], m[4] + m[0] + m[2]];
    let ys = [m[5], m[5] + m[1], m[5] + m[3], m[5] + m[1] + m[3]];
    let span = |v: [f32; 4], lo: f32, hi: f32| {
        let min = v.into_iter().fold(f32::INFINITY, f32::min);
        let max = v.into_iter().fold(f32::NEG_INFINITY, f32::max);
        (max.min(hi) - min.max(lo)).max(0.0)
    };
    let area = (page[2] - page[0]) * (page[3] - page[1]);
    if area <= 0.0 {
        return 0.0;
    }
    span(xs, page[0], page[2]) * span(ys, page[1], page[3]) / area
}

fn deref<'a>(doc: &'a Document, o: &'a Object) -> &'a Object {
    doc.dereference(o).map(|(_, o)| o).unwrap_or(o)
}

fn number(tok: &[u8]) -> Option<f32> {
    std::str::from_utf8(tok).ok()?.parse().ok()
}

fn matrix(values: impl Iterator<Item = Option<f32>>) -> Option<Matrix> {
    let v: Vec<f32> = values.collect::<Option<_>>()?;
    v.try_into().ok()
}

struct Walk<'a> {
    doc: &'a Document,
    image: ObjectId,
    /// Largest transformation (by page coverage) the image is drawn with.
    placed: Option<Matrix>,
    page: [f32; 4],
    text_over_image: bool,
    /// Something else (paths, other images) is painted after the image.
    painted_over_image: bool,
}

/// Where a scan page draws its image.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Placement {
    /// Maps the unit square to page coordinates.
    pub matrix: Matrix,
    /// Nothing but the image (and invisible text) would be lost if the page
    /// were rebuilt from it.
    pub clean: bool,
}

impl<'a> Walk<'a> {
    fn content(
        &mut self,
        data: &[u8],
        resources: Option<&'a Dictionary>,
        mut ctm: Matrix,
        mut render_mode: i32,
        depth: usize,
    ) {
        let doc = self.doc;
        let mut stack = Vec::new();
        for ins in instructions(data) {
            match ins.op {
                b"q" => stack.push((ctm, render_mode)),
                b"Q" => {
                    if let Some(s) = stack.pop() {
                        (ctm, render_mode) = s;
                    }
                }
                b"cm" => {
                    if let Some(m) = matrix(ins.operands.iter().map(|t| number(t))) {
                        ctm = concat(m, ctm);
                    }
                }
                b"Tr" => {
                    if let Some(v) = ins.operands.first().and_then(|t| number(t)) {
                        render_mode = v as i32;
                    }
                }
                b"Tj" | b"TJ" | b"'" | b"\"" => {
                    // Modes 3 and 7 paint nothing (OCR text).
                    if self.placed.is_some() && !matches!(render_mode, 3 | 7) {
                        self.text_over_image = true;
                    }
                }
                b"S" | b"s" | b"f" | b"F" | b"f*" | b"B" | b"B*" | b"b" | b"b*" | b"sh" | b"BI" => {
                    self.painted_over_image |= self.placed.is_some();
                }
                b"Do" => {
                    let Some(name) = ins.operands.first().map(|t| name_bytes(t)) else {
                        continue;
                    };
                    let Some(id) = resources
                        .and_then(|r| r.get(b"XObject").ok())
                        .and_then(|o| deref(doc, o).as_dict().ok())
                        .and_then(|d| d.get(&name).ok())
                        .and_then(|o| o.as_reference().ok())
                    else {
                        continue;
                    };
                    if id == self.image {
                        let better = self
                            .placed
                            .is_none_or(|p| coverage(ctm, self.page) > coverage(p, self.page));
                        if better {
                            self.placed = Some(ctm);
                        }
                        continue;
                    }
                    let Ok(form) = doc.get_object(id).and_then(Object::as_stream) else {
                        continue;
                    };
                    let is_form = form.dict.get(b"Subtype").and_then(Object::as_name).ok()
                        == Some(b"Form".as_slice());
                    if !is_form || depth >= MAX_FORM_DEPTH {
                        self.painted_over_image |= self.placed.is_some();
                        continue;
                    }
                    let (own, res, body) = self::form(doc, form, resources);
                    self.content(&body, res, concat(own, ctm), render_mode, depth + 1);
                }
                _ => {}
            }
        }
    }
}

/// Rejects pages whose visible content is not the image `image`.
/// `page_box` is the visible page area, if the file states one.
pub(crate) fn check(
    doc: &Document,
    page_id: ObjectId,
    resources: Option<&Dictionary>,
    image: ObjectId,
    page_box: Option<[f32; 4]>,
) -> Result<Placement, InputError> {
    let not_a_scan = |why: &str| {
        Err(InputError::Unsupported(format!(
            "PDF: not a scanned page ({why})"
        )))
    };
    let mut walk = Walk {
        doc,
        image,
        placed: None,
        page: page_box.unwrap_or_default(),
        text_over_image: false,
        painted_over_image: false,
    };
    walk.content(&doc.get_page_content(page_id), resources, IDENTITY, 0, 0);
    let Some(placed) = walk.placed else {
        return not_a_scan("its main image is not drawn");
    };
    if let Some(page) = page_box
        && coverage(placed, page) < MIN_COVERAGE
    {
        return not_a_scan("no image covers the page");
    }
    if walk.text_over_image {
        return not_a_scan("it has visible text");
    }
    Ok(Placement {
        matrix: placed,
        clean: !walk.painted_over_image,
    })
}

/// Content invocations followed per document before giving up.
const MAX_INVOCATIONS: usize = 100_000;

/// Where images are drawn, over all pages.
#[derive(Default)]
struct Usage {
    /// Largest drawn width and height in points.
    size: BTreeMap<ObjectId, (f32, f32)>,
    /// XObject dictionaries (by address) through which an image was drawn.
    drawn_through: BTreeSet<(ObjectId, usize)>,
    invocations: usize,
}

impl Usage {
    fn content<'a>(
        &mut self,
        doc: &'a Document,
        data: &[u8],
        resources: Option<&'a Dictionary>,
        mut ctm: Matrix,
        depth: usize,
    ) {
        let mut stack = Vec::new();
        for ins in instructions(data) {
            match ins.op {
                b"q" => stack.push(ctm),
                b"Q" => ctm = stack.pop().unwrap_or(ctm),
                b"cm" => {
                    if let Some(m) = matrix(ins.operands.iter().map(|t| number(t))) {
                        ctm = concat(m, ctm);
                    }
                }
                b"Do" => {
                    self.invocations += 1;
                    if self.invocations > MAX_INVOCATIONS {
                        return;
                    }
                    let Some(dict) = resources
                        .and_then(|r| r.get(b"XObject").ok())
                        .and_then(|o| deref(doc, o).as_dict().ok())
                    else {
                        continue;
                    };
                    let Some(id) = ins
                        .operands
                        .first()
                        .and_then(|t| dict.get(&name_bytes(t)).ok())
                        .and_then(|o| o.as_reference().ok())
                    else {
                        continue;
                    };
                    let Ok(x) = doc.get_object(id).and_then(Object::as_stream) else {
                        continue;
                    };
                    match x.dict.get(b"Subtype").and_then(Object::as_name) {
                        Ok(b"Image") => {
                            let s = self.size.entry(id).or_default();
                            s.0 = s.0.max(ctm[0].hypot(ctm[1]));
                            s.1 = s.1.max(ctm[2].hypot(ctm[3]));
                            self.drawn_through
                                .insert((id, std::ptr::from_ref(dict) as usize));
                        }
                        Ok(b"Form") if depth < MAX_FORM_DEPTH => {
                            let (own, res, body) = form(doc, x, resources);
                            self.content(doc, &body, res, concat(own, ctm), depth + 1);
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
}

/// Matrix, resources and content of a form XObject.
fn form<'a>(
    doc: &'a Document,
    form: &'a lopdf::Stream,
    outer: Option<&'a Dictionary>,
) -> (Matrix, Option<&'a Dictionary>, Vec<u8>) {
    let own = form
        .dict
        .get(b"Matrix")
        .ok()
        .and_then(|o| deref(doc, o).as_array().ok())
        .and_then(|a| matrix(a.iter().map(|o| deref(doc, o).as_float().ok())))
        .unwrap_or(IDENTITY);
    let resources = form
        .dict
        .get(b"Resources")
        .ok()
        .and_then(|o| deref(doc, o).as_dict().ok())
        .or(outer);
    let body = form
        .decompressed_content()
        .unwrap_or_else(|_| form.content.clone());
    (own, resources, body)
}

/// Collects references to `images` in `o` that did not take part in drawing.
fn other_uses(o: &Object, usage: &Usage, unknown: &mut BTreeSet<ObjectId>) {
    let dict = |d: &Dictionary, unknown: &mut BTreeSet<ObjectId>| {
        let address = std::ptr::from_ref(d) as usize;
        for (_, v) in d.iter() {
            match v {
                Object::Reference(id) => {
                    if usage.size.contains_key(id) && !usage.drawn_through.contains(&(*id, address))
                    {
                        unknown.insert(*id);
                    }
                }
                other => other_uses(other, usage, unknown),
            }
        }
    };
    match o {
        Object::Reference(id) => {
            // Only reached from arrays and indirect references.
            if usage.size.contains_key(id) {
                unknown.insert(*id);
            }
        }
        Object::Array(a) => a.iter().for_each(|x| other_uses(x, usage, unknown)),
        Object::Dictionary(d) => dict(d, unknown),
        Object::Stream(s) => dict(&s.dict, unknown),
        _ => {}
    }
}

/// Largest size in points (width, height) of every image whose uses are all
/// known: each dictionary naming it draws it from a page or form. Images that
/// patterns, annotations or the like may show at another size are left out.
pub(crate) fn display_sizes<'a>(
    doc: &'a Document,
    pages: impl Iterator<Item = (ObjectId, Option<&'a Dictionary>, f32)>,
) -> BTreeMap<u32, (f32, f32)> {
    let mut usage = Usage::default();
    for (page, resources, unit) in pages {
        let scale = [unit, 0.0, 0.0, unit, 0.0, 0.0];
        usage.content(doc, &doc.get_page_content(page), resources, scale, 0);
    }
    if usage.invocations > MAX_INVOCATIONS {
        return BTreeMap::new();
    }
    let mut unknown = BTreeSet::new();
    for o in doc.objects.values() {
        other_uses(o, &usage, &mut unknown);
    }
    usage
        .size
        .into_iter()
        .filter(|(id, _)| !unknown.contains(id))
        .map(|(id, size)| (id.0, size))
        .collect()
}
