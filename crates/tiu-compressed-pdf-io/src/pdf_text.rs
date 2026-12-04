//! Carries the text layer (typically invisible OCR text) of an input PDF
//! page over to the output.
//!
//! The page's content stream is tokenized and reduced to text operators
//! (`BT … ET` with positioning, font and showing operators) plus `q`/`Q`/`cm`.
//! Images, paths, colors, graphics states and marked content are dropped:
//! the MRC layers replace the visible page, and invisible text needs none of
//! them. Text is forced invisible (`3 Tr`). Used fonts and every object they
//! reference are copied as neutral [`PdfValue`]s.

use std::collections::{BTreeMap, BTreeSet};

use lopdf::{Dictionary, Document, Object, ObjectId};
use tiu_compressed_pdf_core::page::{PdfValue, TextLayer};

fn is_ws(b: u8) -> bool {
    matches!(b, 0 | 9 | 10 | 12 | 13 | 32)
}
fn is_delim(b: u8) -> bool {
    matches!(
        b,
        b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%'
    )
}

/// One instruction: operand bytes span and the operator.
pub(crate) struct Instr<'a> {
    span: &'a [u8],
    pub(crate) operands: Vec<&'a [u8]>,
    pub(crate) op: &'a [u8],
}

/// Splits a content stream into instructions. Inline images (`BI … ID … EI`)
/// become a single instruction with operator `BI`.
pub(crate) fn instructions(d: &[u8]) -> Vec<Instr<'_>> {
    let mut out = Vec::new();
    let mut operands: Vec<&[u8]> = Vec::new();
    let mut start: Option<usize> = None;
    let mut i = 0;
    let n = d.len();
    while i < n {
        let b = d[i];
        if is_ws(b) {
            i += 1;
            continue;
        }
        if b == b'%' {
            while i < n && d[i] != b'\n' && d[i] != b'\r' {
                i += 1;
            }
            continue;
        }
        let s = i;
        match b {
            b'(' => {
                let mut depth = 0i32;
                while i < n {
                    match d[i] {
                        b'\\' => i += 1,
                        b'(' => depth += 1,
                        b')' => {
                            depth -= 1;
                            if depth == 0 {
                                i += 1;
                                break;
                            }
                        }
                        _ => {}
                    }
                    i += 1;
                }
            }
            b'<' if d.get(i + 1) == Some(&b'<') => i += 2,
            b'>' if d.get(i + 1) == Some(&b'>') => i += 2,
            b'<' => {
                while i < n && d[i] != b'>' {
                    i += 1;
                }
                i += 1;
            }
            b'[' | b']' | b'{' | b'}' => i += 1,
            b'/' => {
                i += 1;
                while i < n && !is_ws(d[i]) && !is_delim(d[i]) {
                    i += 1;
                }
            }
            _ => {
                while i < n && !is_ws(d[i]) && !is_delim(d[i]) {
                    i += 1;
                }
                if i == s {
                    i += 1; // stray delimiter
                }
            }
        }
        let tok = &d[s..i.min(n)];
        start.get_or_insert(s);
        let first = tok[0];
        let is_operand = matches!(
            first,
            b'(' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'+' | b'-' | b'.'
        ) || first.is_ascii_digit()
            || matches!(tok, b"true" | b"false" | b"null");
        if is_operand {
            operands.push(tok);
            continue;
        }
        if tok == b"BI" {
            // Skip to "ID", then binary data up to whitespace "EI" whitespace/end.
            while i + 1 < n && !(d[i] == b'I' && d[i + 1] == b'D' && (i == 0 || is_ws(d[i - 1]))) {
                i += 1;
            }
            i += 3;
            while i + 1 < n
                && !(is_ws(d[i - 1])
                    && d[i] == b'E'
                    && d[i + 1] == b'I'
                    && (i + 2 >= n || is_ws(d[i + 2])))
            {
                i += 1;
            }
            i = (i + 2).min(n);
        }
        let st = start.take().unwrap_or(s);
        out.push(Instr {
            span: &d[st..i.min(n)],
            operands: std::mem::take(&mut operands),
            op: tok,
        });
    }
    out
}

/// Decodes `#xx` escapes of a name token (without the slash).
pub(crate) fn name_bytes(tok: &[u8]) -> Vec<u8> {
    let t = tok.strip_prefix(b"/").unwrap_or(tok);
    let mut out = Vec::with_capacity(t.len());
    let mut i = 0;
    while i < t.len() {
        if t[i] == b'#'
            && i + 2 < t.len()
            && let Ok(v) =
                u8::from_str_radix(std::str::from_utf8(&t[i + 1..i + 3]).unwrap_or("zz"), 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(t[i]);
        i += 1;
    }
    out
}

const TEXT_OPS: &[&[u8]] = &[
    b"Td", b"TD", b"Tm", b"T*", b"Tj", b"TJ", b"'", b"\"", b"Tc", b"Tw", b"Tz", b"TL", b"Tf", b"Ts",
];
const SHOW_OPS: &[&[u8]] = &[b"Tj", b"TJ", b"'", b"\""];

/// Reduces a content stream to invisible text. Returns the new content and
/// the font resource names used, or `None` if no text is shown.
pub(crate) fn filter_content(d: &[u8]) -> Option<(Vec<u8>, BTreeSet<Vec<u8>>)> {
    let mut out = Vec::with_capacity(d.len() / 2);
    let mut fonts = BTreeSet::new();
    let (mut depth, mut in_bt, mut shown) = (0usize, false, false);
    for ins in instructions(d) {
        let op = ins.op;
        let keep = match op {
            b"BT" => {
                in_bt = true;
                true
            }
            b"ET" => {
                let k = in_bt;
                in_bt = false;
                k
            }
            b"q" => {
                depth += 1;
                true
            }
            b"Q" => {
                if depth > 0 {
                    depth -= 1;
                    true
                } else {
                    false
                }
            }
            b"cm" => true,
            b"Tr" => {
                out.extend_from_slice(b"3 Tr\n");
                false
            }
            _ if TEXT_OPS.contains(&op) => {
                if op == b"Tf"
                    && let Some(n) = ins.operands.first().filter(|o| o.starts_with(b"/"))
                {
                    fonts.insert(name_bytes(n));
                }
                if SHOW_OPS.contains(&op) && in_bt {
                    shown = true;
                }
                true
            }
            _ => false,
        };
        if keep {
            out.extend_from_slice(ins.span);
            out.push(b'\n');
        }
    }
    if in_bt {
        out.extend_from_slice(b"ET\n");
    }
    for _ in 0..depth {
        out.extend_from_slice(b"Q\n");
    }
    shown.then_some((out, fonts))
}

fn deref<'a>(doc: &'a Document, o: &'a Object) -> &'a Object {
    doc.dereference(o).map(|(_, o)| o).unwrap_or(o)
}

pub(crate) struct Collector<'a> {
    doc: &'a Document,
    objects: BTreeMap<u32, PdfValue>,
    follow: bool,
}

impl<'a> Collector<'a> {
    /// Converts one object without following its references.
    pub(crate) fn shallow(doc: &'a Document, o: &Object) -> PdfValue {
        Collector {
            doc,
            objects: BTreeMap::new(),
            follow: false,
        }
        .value(o)
    }

    fn dict(&mut self, d: &Dictionary) -> Vec<(Vec<u8>, PdfValue)> {
        d.iter().map(|(k, v)| (k.clone(), self.value(v))).collect()
    }

    fn value(&mut self, o: &Object) -> PdfValue {
        match o {
            Object::Null => PdfValue::Null,
            Object::Boolean(b) => PdfValue::Bool(*b),
            Object::Integer(i) => PdfValue::Int(*i),
            Object::Real(r) => PdfValue::Real(*r),
            Object::Name(n) => PdfValue::Name(n.clone()),
            Object::String(s, _) => PdfValue::Str(s.clone()),
            Object::Array(a) => PdfValue::Array(a.iter().map(|x| self.value(x)).collect()),
            Object::Dictionary(d) => PdfValue::Dict(self.dict(d)),
            Object::Stream(s) => PdfValue::Stream {
                dict: self.dict(&s.dict),
                data: s.content.clone(),
            },
            Object::Reference(id) => {
                if self.follow {
                    self.object(*id);
                }
                PdfValue::Ref(id.0)
            }
        }
    }

    fn object(&mut self, id: ObjectId) {
        if self.objects.contains_key(&id.0) {
            return;
        }
        self.objects.insert(id.0, PdfValue::Null); // cycle guard
        if let Ok(o) = self.doc.get_object(id) {
            let v = self.value(o);
            self.objects.insert(id.0, v);
        }
    }
}

/// Font descriptor of a font dict, if the font can do without its program.
fn strippable_descriptor(doc: &Document, font: &Dictionary) -> Option<u32> {
    let has_map = font.has(b"ToUnicode") || font.has(b"Encoding");
    if !has_map {
        return None;
    }
    let fd = if font.get(b"Subtype").ok().and_then(|s| s.as_name().ok()) == Some(b"Type0") {
        let desc = font
            .get(b"DescendantFonts")
            .ok()
            .map(|o| deref(doc, o))?
            .as_array()
            .ok()?
            .first()?;
        deref(doc, desc)
            .as_dict()
            .ok()?
            .get(b"FontDescriptor")
            .ok()?
    } else {
        font.get(b"FontDescriptor").ok()?
    };
    fd.as_reference().ok().map(|id| id.0)
}

/// Extracts the text layer of `page_id`. `origin` is the MediaBox lower-left
/// corner, moved to (0, 0) in the output.
pub(crate) fn extract(
    doc: &Document,
    page_id: ObjectId,
    resources: Option<&Dictionary>,
    origin: (f32, f32),
) -> Option<TextLayer> {
    let content = doc.get_page_content(page_id);
    let (body, used) = filter_content(&content)?;
    let fonts = resources?
        .get(b"Font")
        .ok()
        .map(|o| deref(doc, o))?
        .as_dict()
        .ok()?;
    let mut c = Collector {
        doc,
        objects: BTreeMap::new(),
        follow: true,
    };
    let mut font_dict = Vec::new();
    let mut strippable = BTreeSet::new();
    for (name, v) in fonts.iter() {
        if !used.contains(name) {
            continue;
        }
        if let Ok(fd) = deref(doc, v).as_dict()
            && let Some(id) = strippable_descriptor(doc, fd)
        {
            strippable.insert(id);
        }
        font_dict.push((name.clone(), c.value(v)));
    }
    if font_dict.is_empty() {
        return None;
    }
    let mut content = b"q\n3 Tr\n".to_vec();
    if origin != (0.0, 0.0) {
        content.extend_from_slice(format!("1 0 0 1 {} {} cm\n", -origin.0, -origin.1).as_bytes());
    }
    content.extend_from_slice(&body);
    content.extend_from_slice(b"Q\n");
    Some(TextLayer {
        content,
        resources: vec![(b"Font".to_vec(), PdfValue::Dict(font_dict))],
        objects: c.objects,
        strippable_descriptors: strippable,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_invisible_text() {
        let src = b"q Q q 0 0 594 849 re W n 0 Tr q 1 0 0 1 0 -0.36 cm BT 9.4 0 0 9 352 689 Tm /TT2 1 Tf (S\\)o) Tj ET Q \
                    q 594 0 0 849 0 0 cm /Im3 Do Q 0.5 g BI /W 2 /H 1 /BPC 8 /CS /G ID \x00\x01 EI BT /F#31 9 Tf [(a) -20 (b)] TJ ET";
        let (out, fonts) = filter_content(src).unwrap();
        let s = String::from_utf8_lossy(&out);
        assert!(s.contains("3 Tr") && !s.contains("0 Tr"), "{s}");
        assert!(
            !s.contains("Do") && !s.contains(" re") && !s.contains("ID") && !s.contains(" g"),
            "{s}"
        );
        assert!(
            s.contains("(S\\)o) Tj") && s.contains("[(a) -20 (b)] TJ"),
            "{s}"
        );
        assert_eq!(s.matches('q').count(), s.matches('Q').count(), "{s}");
        assert_eq!(
            fonts.into_iter().collect::<Vec<_>>(),
            vec![b"F1".to_vec(), b"TT2".to_vec()]
        );
    }

    #[test]
    fn no_text_no_layer() {
        assert!(filter_content(b"q 100 0 0 100 0 0 cm /Im1 Do Q").is_none());
        assert!(filter_content(b"BT /F1 12 Tf ET").is_none());
    }

    #[test]
    fn unbalanced_q_is_repaired() {
        let (out, _) = filter_content(b"Q Q q q BT /F1 1 Tf (x) Tj ET").unwrap();
        let s = String::from_utf8_lossy(&out);
        assert_eq!(s.matches('q').count(), 2);
        assert_eq!(s.matches('Q').count(), 2);
    }
}
