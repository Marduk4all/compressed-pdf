//! Streaming writer with object streams and a cross-reference stream.

use std::io::Write;

use sha2::{Digest, Sha256};
use thiserror::Error;
use tiu_compressed_pdf_core::page::{LayerColor, LayerRect, MrcPage, PageLayer};
use tiu_compressed_pdf_core::stage::{
    ColorModel, EncodedImage, EncodedMask, ImageFilter, MaskFilter,
};

use std::collections::BTreeMap;

use tiu_compressed_pdf_core::page::{PdfValue, TextLayer};

use crate::object::{Dict, Obj, fmt_real, name};

#[derive(Debug, Error)]
pub enum PdfError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("document has no pages")]
    NoPages,
}

/// Writer options (from `tiu_compressed_pdf_core::config::PdfConfig`).
#[derive(Clone, Debug)]
pub struct WriterOptions {
    /// Object streams + xref stream (PDF 1.5). Otherwise classic xref (1.4).
    pub object_streams: bool,
    /// Copy embedded font programs of carried-over text layers even where
    /// they could be dropped (`TextLayer::strippable_descriptors`).
    pub keep_font_programs: bool,
}

impl Default for WriterOptions {
    fn default() -> Self {
        WriterOptions {
            object_streams: true,
            keep_font_programs: false,
        }
    }
}

/// Document-level metadata written by [`PdfWriter::finish`].
#[derive(Clone, Debug, Default)]
pub struct DocumentMeta {
    pub producer: String,
    /// Configuration as JSON, stored in Catalog /PieceInfo /TIUCompressedPDF.
    pub config_json: Option<String>,
}

#[derive(Clone, Copy)]
pub(crate) enum Entry {
    Free,
    Offset(u64),
    InStream { stream: u32, index: u32 },
}

/// Max objects per object stream.
const OBJSTM_CHUNK: usize = 100;
const CATALOG: u32 = 1;
const PAGES: u32 = 2;

/// Streaming PDF writer. Pages are appended in order.
pub struct PdfWriter<W: Write> {
    out: W,
    pos: u64,
    hash: Sha256,
    pub(crate) opts: WriterOptions,
    pub(crate) entries: Vec<Entry>,
    /// Serialized non-stream objects waiting for an object stream.
    pending: Vec<(u32, Vec<u8>)>,
    page_ids: Vec<u32>,
    /// Source object number → output object number for copied text-layer
    /// objects. One writer serves one input document, so fonts shared by
    /// several pages are written once.
    copied: BTreeMap<u32, u32>,
}

impl<W: Write> PdfWriter<W> {
    pub fn new(out: W, opts: WriterOptions) -> Result<Self, PdfError> {
        let version = if opts.object_streams { "1.5" } else { "1.4" };
        Self::with_version(out, opts, version)
    }

    pub(crate) fn with_version(
        out: W,
        opts: WriterOptions,
        version: &str,
    ) -> Result<Self, PdfError> {
        let mut w = PdfWriter {
            out,
            pos: 0,
            hash: Sha256::new(),
            opts,
            // 0 = free head, 1 = catalog, 2 = pages (filled in `finish`).
            entries: vec![Entry::Free, Entry::Free, Entry::Free],
            pending: Vec::new(),
            page_ids: Vec::new(),
            copied: BTreeMap::new(),
        };
        w.emit(b"%PDF-")?;
        w.emit(version.as_bytes())?;
        w.emit(b"\n%\xE2\xE3\xCF\xD3\n")?;
        Ok(w)
    }

    pub(crate) fn emit(&mut self, b: &[u8]) -> Result<(), PdfError> {
        self.out.write_all(b)?;
        self.hash.update(b);
        self.pos += b.len() as u64;
        Ok(())
    }

    pub(crate) fn alloc(&mut self) -> u32 {
        self.entries.push(Entry::Free);
        (self.entries.len() - 1) as u32
    }

    /// Writes an indirect non-stream object (or queues it for an object stream).
    pub(crate) fn put(&mut self, id: u32, obj: &Obj) -> Result<(), PdfError> {
        if self.opts.object_streams {
            self.pending.push((id, obj.to_bytes()));
            Ok(())
        } else {
            self.entries[id as usize] = Entry::Offset(self.pos);
            let mut b = format!("{id} 0 obj\n").into_bytes();
            obj.write_to(&mut b);
            b.extend_from_slice(b"\nendobj\n");
            self.emit(&b)
        }
    }

    /// Writes a stream object directly.
    pub(crate) fn put_stream(
        &mut self,
        id: u32,
        mut dict: Dict,
        data: &[u8],
    ) -> Result<(), PdfError> {
        self.entries[id as usize] = Entry::Offset(self.pos);
        dict.set("Length", Obj::Int(data.len() as i64));
        let mut b = format!("{id} 0 obj\n").into_bytes();
        Obj::Dict(dict).write_to(&mut b);
        b.extend_from_slice(b"\nstream\n");
        self.emit(&b)?;
        self.emit(data)?;
        self.emit(b"\nendstream\nendobj\n")
    }

    fn mask_xobject(&mut self, m: &EncodedMask) -> Result<u32, PdfError> {
        let id = self.alloc();
        let mut d = Dict::new()
            .with("Type", name("XObject"))
            .with("Subtype", name("Image"))
            .with("Width", Obj::Int(m.size.width as i64))
            .with("Height", Obj::Int(m.size.height as i64))
            .with("ImageMask", Obj::Bool(true));
        // Image masks paint where the decoded sample is 0; invert if 1 = ink.
        if m.one_is_ink {
            d.set("Decode", Obj::Array(vec![Obj::Int(1), Obj::Int(0)]));
        }
        match &m.filter {
            MaskFilter::Flate => {
                d.set("Filter", name("FlateDecode"));
            }
            MaskFilter::CcittG4 { black_is_1 } => {
                d.set("Filter", name("CCITTFaxDecode"));
                d.set(
                    "DecodeParms",
                    Obj::Dict(
                        Dict::new()
                            .with("K", Obj::Int(-1))
                            .with("Columns", Obj::Int(m.size.width as i64))
                            .with("Rows", Obj::Int(m.size.height as i64))
                            .with("BlackIs1", Obj::Bool(*black_is_1)),
                    ),
                );
            }
            MaskFilter::Jbig2 { globals } => {
                d.set("Filter", name("JBIG2Decode"));
                if let Some(g) = globals {
                    let gid = self.alloc();
                    self.put_stream(gid, Dict::new(), g)?;
                    d.set(
                        "DecodeParms",
                        Obj::Dict(Dict::new().with("JBIG2Globals", Obj::Ref(gid))),
                    );
                }
            }
        }
        self.put_stream(id, d, &m.data)?;
        Ok(id)
    }

    fn image_xobject(&mut self, img: &EncodedImage, mask: Option<u32>) -> Result<u32, PdfError> {
        let id = self.alloc();
        let cs = match &img.color {
            ColorModel::Gray => name("DeviceGray"),
            ColorModel::Rgb => name("DeviceRGB"),
            ColorModel::Indexed(p) => Obj::Array(vec![
                name("Indexed"),
                name("DeviceRGB"),
                Obj::Int(p.len() as i64 - 1),
                Obj::Hex(p.iter().flatten().copied().collect()),
            ]),
        };
        let mut d = Dict::new()
            .with("Type", name("XObject"))
            .with("Subtype", name("Image"))
            .with("Width", Obj::Int(img.size.width as i64))
            .with("Height", Obj::Int(img.size.height as i64))
            .with("ColorSpace", cs)
            .with("BitsPerComponent", Obj::Int(img.bits_per_component as i64))
            .with("Interpolate", Obj::Bool(true));
        match img.filter {
            ImageFilter::Dct => {
                d.set("Filter", name("DCTDecode"));
            }
            ImageFilter::Flate { predictor } => {
                d.set("Filter", name("FlateDecode"));
                if predictor > 1 {
                    let colors = match img.color {
                        ColorModel::Rgb => 3,
                        _ => 1,
                    };
                    d.set(
                        "DecodeParms",
                        Obj::Dict(
                            Dict::new()
                                .with("Predictor", Obj::Int(predictor as i64))
                                .with("Colors", Obj::Int(colors))
                                .with("BitsPerComponent", Obj::Int(img.bits_per_component as i64))
                                .with("Columns", Obj::Int(img.size.width as i64)),
                        ),
                    );
                }
            }
        }
        if let Some(m) = mask {
            d.set("Mask", Obj::Ref(m));
        }
        self.put_stream(id, d, &img.data)?;
        Ok(id)
    }

    /// Writes the images of a page's layers; returns its content stream and
    /// resources.
    pub(crate) fn layers(&mut self, page: &MrcPage) -> Result<(Vec<u8>, Dict), PdfError> {
        let mut content = Vec::new();
        let mut xobjects = Dict::new();
        let mut n = 0;
        let mut draw = |content: &mut Vec<u8>,
                        xobjects: &mut Dict,
                        id: u32,
                        r: &LayerRect,
                        color: Option<LayerColor>| {
            n += 1;
            let key = format!("Im{n}");
            xobjects.set(&key, Obj::Ref(id));
            content.extend_from_slice(b"q ");
            if let Some(c) = color {
                content.extend_from_slice(rgb_op(c).as_bytes());
            }
            content.extend_from_slice(
                format!(
                    "{} 0 0 {} {} {} cm /{key} Do Q\n",
                    fmt_real(r.width),
                    fmt_real(r.height),
                    fmt_real(r.x),
                    fmt_real(r.y)
                )
                .as_bytes(),
            );
        };
        let mut extra_resources: Vec<(String, Obj)> = Vec::new();
        for layer in &page.layers {
            match layer {
                PageLayer::Fill { rect, color } => {
                    content.extend_from_slice(
                        format!(
                            "q {}{} {} {} {} re f Q\n",
                            rgb_op(*color),
                            fmt_real(rect.x),
                            fmt_real(rect.y),
                            fmt_real(rect.width),
                            fmt_real(rect.height)
                        )
                        .as_bytes(),
                    );
                }
                PageLayer::Image { rect, image } => {
                    let id = self.image_xobject(image, None)?;
                    draw(&mut content, &mut xobjects, id, rect, None);
                }
                PageLayer::MaskedImage { rect, image, mask } => {
                    let mid = self.mask_xobject(mask)?;
                    let id = self.image_xobject(image, Some(mid))?;
                    draw(&mut content, &mut xobjects, id, rect, None);
                }
                PageLayer::Stencil { rect, mask, color } => {
                    let id = self.mask_xobject(mask)?;
                    draw(&mut content, &mut xobjects, id, rect, Some(*color));
                }
                PageLayer::Text(t) => {
                    for (category, dict) in &t.resources {
                        let v = self.copy_value(dict, t)?;
                        extra_resources.push((latin1(category), v));
                    }
                    content.extend_from_slice(&t.content);
                }
            }
        }
        let mut res = Dict::new();
        if !xobjects.0.is_empty() {
            res.set("XObject", Obj::Dict(xobjects));
        }
        for (k, v) in extra_resources {
            res.set(&k, v);
        }
        Ok((content, res))
    }

    /// Writes one page (its images immediately, its dictionary later).
    pub fn add_page(&mut self, page: &MrcPage) -> Result<(), PdfError> {
        let (content, res) = self.layers(page)?;
        let cid = self.alloc();
        let data = mrc_flate(&content);
        self.put_stream(cid, Dict::new().with("Filter", name("FlateDecode")), &data)?;
        let pid = self.alloc();
        let pd = Dict::new()
            .with("Type", name("Page"))
            .with("Parent", Obj::Ref(PAGES))
            .with(
                "MediaBox",
                Obj::Array(vec![
                    Obj::Int(0),
                    Obj::Int(0),
                    Obj::Real(page.size_pt.0),
                    Obj::Real(page.size_pt.1),
                ]),
            )
            .with("Resources", Obj::Dict(res))
            .with("Contents", Obj::Ref(cid));
        self.put(pid, &Obj::Dict(pd))?;
        self.page_ids.push(pid);
        Ok(())
    }

    /// Converts a carried-over value, copying referenced objects on first use.
    fn copy_value(&mut self, v: &PdfValue, t: &TextLayer) -> Result<Obj, PdfError> {
        Ok(match v {
            PdfValue::Null => Obj::Null,
            PdfValue::Bool(b) => Obj::Bool(*b),
            PdfValue::Int(i) => Obj::Int(*i),
            PdfValue::Real(r) => Obj::Real(*r),
            PdfValue::Name(n) => Obj::Name(latin1(n)),
            PdfValue::Str(s) => Obj::Str(s.clone()),
            PdfValue::Array(a) => Obj::Array(
                a.iter()
                    .map(|x| self.copy_value(x, t))
                    .collect::<Result<_, _>>()?,
            ),
            PdfValue::Dict(d) => Obj::Dict(self.copy_dict(d, t, false)?),
            PdfValue::Ref(id) => Obj::Ref(self.copy_object(*id, t)?),
            // Streams only occur as indirect objects.
            PdfValue::Stream { .. } => Obj::Null,
        })
    }

    fn copy_dict(
        &mut self,
        d: &[(Vec<u8>, PdfValue)],
        t: &TextLayer,
        strip_programs: bool,
    ) -> Result<Dict, PdfError> {
        let mut out = Dict::new();
        for (k, v) in d {
            if strip_programs && matches!(k.as_slice(), b"FontFile" | b"FontFile2" | b"FontFile3") {
                continue;
            }
            let v = self.copy_value(v, t)?;
            out.set(&latin1(k), v);
        }
        Ok(out)
    }

    fn copy_object(&mut self, src: u32, t: &TextLayer) -> Result<u32, PdfError> {
        if let Some(&id) = self.copied.get(&src) {
            return Ok(id);
        }
        let id = self.alloc();
        self.copied.insert(src, id); // before recursing: cycles terminate
        let strip = !self.opts.keep_font_programs && t.strippable_descriptors.contains(&src);
        match t.objects.get(&src) {
            Some(PdfValue::Stream { dict, data }) => {
                let d: Vec<(Vec<u8>, PdfValue)> = dict
                    .iter()
                    .filter(|(k, _)| k.as_slice() != b"Length")
                    .cloned()
                    .collect();
                let d = self.copy_dict(&d, t, false)?;
                self.put_stream(id, d, data)?;
            }
            Some(PdfValue::Dict(d)) => {
                let d = self.copy_dict(d, t, strip)?;
                self.put(id, &Obj::Dict(d))?;
            }
            Some(other) => {
                let o = self.copy_value(other, t)?;
                self.put(id, &o)?;
            }
            None => self.put(id, &Obj::Null)?,
        }
        Ok(id)
    }

    /// Flushes and returns the sink.
    pub(crate) fn into_sink(mut self) -> Result<W, PdfError> {
        self.out.flush()?;
        Ok(self.out)
    }

    /// Writes catalog, page tree, info and cross-reference data. Returns the sink.
    pub fn finish(mut self, meta: &DocumentMeta) -> Result<W, PdfError> {
        if self.page_ids.is_empty() {
            return Err(PdfError::NoPages);
        }
        let mut catalog = Dict::new()
            .with("Type", name("Catalog"))
            .with("Pages", Obj::Ref(PAGES));
        if let Some(json) = &meta.config_json {
            let sid = self.alloc();
            self.put_stream(
                sid,
                Dict::new().with("Filter", name("FlateDecode")),
                &mrc_flate(json.as_bytes()),
            )?;
            let app = Dict::new()
                .with("LastModified", Obj::Str(b"D:19700101000000Z".to_vec()))
                .with("Private", Obj::Ref(sid));
            catalog.set(
                "PieceInfo",
                Obj::Dict(Dict::new().with("TIUCompressedPDF", Obj::Dict(app))),
            );
        }
        let kids = self.page_ids.iter().map(|&i| Obj::Ref(i)).collect();
        let pages = Dict::new()
            .with("Type", name("Pages"))
            .with("Kids", Obj::Array(kids))
            .with("Count", Obj::Int(self.page_ids.len() as i64));
        let info_id = self.alloc();
        let info = Dict::new().with("Producer", Obj::Str(meta.producer.as_bytes().to_vec()));
        self.put(CATALOG, &Obj::Dict(catalog))?;
        self.put(PAGES, &Obj::Dict(pages))?;
        self.put(info_id, &Obj::Dict(info))?;

        if self.opts.object_streams {
            self.write_object_streams()?;
            self.write_xref_stream(CATALOG, Some(info_id))?;
        } else {
            self.write_classic_xref(CATALOG, Some(info_id))?;
        }
        self.out.flush()?;
        Ok(self.out)
    }

    pub(crate) fn write_object_streams(&mut self) -> Result<(), PdfError> {
        let pending = std::mem::take(&mut self.pending);
        for chunk in pending.chunks(OBJSTM_CHUNK) {
            let sid = self.alloc();
            let mut header = Vec::new();
            let mut body = Vec::new();
            for (i, (id, bytes)) in chunk.iter().enumerate() {
                header.extend_from_slice(format!("{id} {} ", body.len()).as_bytes());
                body.extend_from_slice(bytes);
                body.push(b'\n');
                self.entries[*id as usize] = Entry::InStream {
                    stream: sid,
                    index: i as u32,
                };
            }
            let first = header.len();
            header.extend_from_slice(&body);
            let d = Dict::new()
                .with("Type", name("ObjStm"))
                .with("N", Obj::Int(chunk.len() as i64))
                .with("First", Obj::Int(first as i64))
                .with("Filter", name("FlateDecode"));
            self.put_stream(sid, d, &mrc_flate(&header))?;
        }
        Ok(())
    }

    fn doc_id(&self) -> Obj {
        let digest = self.hash.clone().finalize();
        let id = digest[..16].to_vec();
        Obj::Array(vec![Obj::Hex(id.clone()), Obj::Hex(id)])
    }

    pub(crate) fn write_xref_stream(
        &mut self,
        root: u32,
        info: Option<u32>,
    ) -> Result<(), PdfError> {
        let xid = self.alloc();
        let xpos = self.pos;
        self.entries[xid as usize] = Entry::Offset(xpos);
        // W [1 4 2]: type, offset/stream number, generation/index.
        let mut rows = Vec::with_capacity(self.entries.len() * 7);
        for e in &self.entries {
            let (t, a, b) = match *e {
                Entry::Free => (0u8, 0u32, 0xFFFFu16),
                Entry::Offset(o) => (1, o as u32, 0),
                Entry::InStream { stream, index } => (2, stream, index as u16),
            };
            rows.push(t);
            rows.extend_from_slice(&a.to_be_bytes());
            rows.extend_from_slice(&b.to_be_bytes());
        }
        let mut d = Dict::new()
            .with("Type", name("XRef"))
            .with("Size", Obj::Int(self.entries.len() as i64))
            .with("W", Obj::Array(vec![Obj::Int(1), Obj::Int(4), Obj::Int(2)]))
            .with("Root", Obj::Ref(root))
            .with("ID", self.doc_id())
            .with("Filter", name("FlateDecode"));
        if let Some(i) = info {
            d.set("Info", Obj::Ref(i));
        }
        self.put_stream(xid, d, &mrc_flate(&rows))?;
        self.emit(format!("startxref\n{xpos}\n%%EOF\n").as_bytes())
    }

    pub(crate) fn write_classic_xref(
        &mut self,
        root: u32,
        info: Option<u32>,
    ) -> Result<(), PdfError> {
        let xpos = self.pos;
        let mut t = format!("xref\n0 {}\n", self.entries.len());
        for e in &self.entries {
            match e {
                Entry::Offset(o) => t.push_str(&format!("{o:010} 00000 n \n")),
                _ => t.push_str("0000000000 65535 f \n"),
            }
        }
        let mut trailer = Dict::new()
            .with("Size", Obj::Int(self.entries.len() as i64))
            .with("Root", Obj::Ref(root))
            .with("ID", self.doc_id());
        if let Some(i) = info {
            trailer.set("Info", Obj::Ref(i));
        }
        let mut b = t.into_bytes();
        b.extend_from_slice(b"trailer\n");
        Obj::Dict(trailer).write_to(&mut b);
        b.extend_from_slice(format!("\nstartxref\n{xpos}\n%%EOF\n").as_bytes());
        self.emit(&b)
    }
}

fn rgb_op(c: LayerColor) -> String {
    let f = |v: u8| fmt_real(v as f32 / 255.0);
    format!("{} {} {} rg ", f(c[0]), f(c[1]), f(c[2]))
}

pub(crate) fn mrc_flate(data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(data, 9)
}

/// Bytes to a `String` with one char per byte (names keep arbitrary bytes;
/// the serializer escapes everything outside printable ASCII).
pub(crate) fn latin1(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}
