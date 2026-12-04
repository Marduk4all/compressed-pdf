//! Writes a whole PDF object graph (rewritten input documents). Unused objects
//! are dropped, the rest is packed into object streams.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;

use tiu_compressed_pdf_core::page::{MrcPage, PdfValue, TextLayer};

use crate::object::{Dict, Obj, fmt_real, name};
use crate::writer::{PdfError, PdfWriter, WriterOptions, latin1, mrc_flate};

/// A page of the graph whose content is replaced by compressed layers.
pub struct Replacement {
    pub page: MrcPage,
    /// Maps the unit square (the whole layered page) to page coordinates.
    pub matrix: [f32; 6],
    /// Invisible text in page coordinates, referring to graph objects.
    pub text: Option<TextLayer>,
}

pub struct Document<'a> {
    pub objects: &'a BTreeMap<u32, PdfValue>,
    pub root: u32,
    pub info: Option<u32>,
    pub version: &'a str,
    /// By object number of the page dictionary.
    pub replaced: BTreeMap<u32, Replacement>,
}

fn is_font_program(key: &[u8]) -> bool {
    matches!(key, b"FontFile" | b"FontFile2" | b"FontFile3")
}

const REPLACED_KEYS: [&[u8]; 2] = [b"Contents", b"Resources"];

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

impl Document<'_> {
    /// Font descriptors that only the invisible text of replaced pages still
    /// needs, and which can therefore do without their font programs.
    fn strippable(&self) -> BTreeSet<u32> {
        let visible = self.used(false, &BTreeSet::new());
        self.replaced
            .values()
            .filter_map(|r| r.text.as_ref())
            .flat_map(|t| t.strippable_descriptors.iter().copied())
            .filter(|d| !visible.contains(d))
            .collect()
    }

    /// Objects still in use after the replacements, with or without what the
    /// carried-over text of replaced pages refers to.
    fn used(&self, with_text: bool, strip: &BTreeSet<u32>) -> BTreeSet<u32> {
        let mut seen = BTreeSet::new();
        let mut todo: Vec<u32> = [Some(self.root), self.info].into_iter().flatten().collect();
        while let Some(n) = todo.pop() {
            let Some(v) = self.objects.get(&n) else {
                continue;
            };
            if !seen.insert(n) {
                continue;
            }
            match (self.replaced.get(&n), v) {
                (Some(r), PdfValue::Dict(d)) => {
                    d.iter()
                        .filter(|(k, _)| !REPLACED_KEYS.contains(&k.as_slice()))
                        .for_each(|(_, x)| references(x, &mut todo));
                    if let Some(t) = r.text.as_ref().filter(|_| with_text) {
                        t.resources
                            .iter()
                            .for_each(|(_, x)| references(x, &mut todo));
                    }
                }
                (_, PdfValue::Dict(d)) if strip.contains(&n) => d
                    .iter()
                    .filter(|(k, _)| !is_font_program(k))
                    .for_each(|(_, x)| references(x, &mut todo)),
                _ => references(v, &mut todo),
            }
        }
        seen
    }
}

fn convert(v: &PdfValue, ids: &BTreeMap<u32, u32>) -> Obj {
    match v {
        PdfValue::Null | PdfValue::Stream { .. } => Obj::Null,
        PdfValue::Bool(b) => Obj::Bool(*b),
        PdfValue::Int(i) => Obj::Int(*i),
        PdfValue::Real(r) => Obj::Real(*r),
        PdfValue::Name(n) => Obj::Name(latin1(n)),
        PdfValue::Str(s) => Obj::Str(s.clone()),
        PdfValue::Array(a) => Obj::Array(a.iter().map(|x| convert(x, ids)).collect()),
        PdfValue::Dict(d) => Obj::Dict(convert_dict(d, ids)),
        PdfValue::Ref(r) => ids.get(r).map_or(Obj::Null, |&i| Obj::Ref(i)),
    }
}

fn convert_dict(d: &[(Vec<u8>, PdfValue)], ids: &BTreeMap<u32, u32>) -> Dict {
    Dict(
        d.iter()
            .map(|(k, v)| (latin1(k), convert(v, ids)))
            .collect(),
    )
}

/// Serializes `doc`. Returns the sink.
pub fn write_document<W: Write>(
    out: W,
    opts: WriterOptions,
    doc: &Document,
) -> Result<W, PdfError> {
    // Object streams need PDF 1.5.
    let version = if opts.object_streams && doc.version < "1.5" {
        "1.5"
    } else {
        doc.version
    };
    let mut w = PdfWriter::with_version(out, opts, version)?;
    w.entries.truncate(1); // no reserved catalog / page tree
    let strip = if w.opts.keep_font_programs {
        BTreeSet::new()
    } else {
        doc.strippable()
    };
    let used = doc.used(true, &strip);
    let ids: BTreeMap<u32, u32> = used.iter().map(|&n| (n, w.alloc())).collect();
    let root = *ids.get(&doc.root).ok_or(PdfError::NoPages)?;
    let info = doc.info.and_then(|i| ids.get(&i).copied());

    for (&src, &id) in &ids {
        match &doc.objects[&src] {
            PdfValue::Stream { dict, data } => {
                let mut d = convert_dict(dict, &ids);
                d.0.retain(|(k, _)| k != "Length");
                w.put_stream(id, d, data)?;
            }
            PdfValue::Dict(dict) => {
                let mut d = convert_dict(dict, &ids);
                if strip.contains(&src) {
                    d.0.retain(|(k, _)| !is_font_program(k.as_bytes()));
                }
                if let Some(r) = doc.replaced.get(&src) {
                    let (contents, resources) = replacement(&mut w, r, &ids)?;
                    d.set("Contents", Obj::Ref(contents));
                    d.set("Resources", Obj::Dict(resources));
                }
                w.put(id, &Obj::Dict(d))?;
            }
            other => w.put(id, &convert(other, &ids))?,
        }
    }
    if w.opts.object_streams {
        w.write_object_streams()?;
        w.write_xref_stream(root, info)?;
    } else {
        w.write_classic_xref(root, info)?;
    }
    w.into_sink()
}

/// Writes the layers of a replaced page; returns content object and resources.
fn replacement<W: Write>(
    w: &mut PdfWriter<W>,
    r: &Replacement,
    ids: &BTreeMap<u32, u32>,
) -> Result<(u32, Dict), PdfError> {
    let (layers, mut resources) = w.layers(&r.page)?;
    let (pw, ph) = r.page.size_pt;
    let m = r.matrix.map(fmt_real).join(" ");
    let mut content = format!(
        "q {m} cm {} 0 0 {} 0 0 cm\n",
        fmt_real(1.0 / pw),
        fmt_real(1.0 / ph)
    )
    .into_bytes();
    content.extend_from_slice(&layers);
    content.extend_from_slice(b"Q\n");
    if let Some(t) = &r.text {
        for (category, v) in &t.resources {
            resources.set(&latin1(category), convert(v, ids));
        }
        content.extend_from_slice(&t.content);
    }
    let id = w.alloc();
    w.put_stream(
        id,
        Dict::new().with("Filter", name("FlateDecode")),
        &mrc_flate(&content),
    )?;
    Ok((id, resources))
}
