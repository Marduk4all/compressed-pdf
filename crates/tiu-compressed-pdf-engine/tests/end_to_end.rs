//! End-to-end tests: image → PDF, checked with an independent parser (lopdf).
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use tiu_compressed_pdf_core::{CancelToken, Config};
use tiu_compressed_pdf_engine::{Engine, compressed_path};

const W: u32 = 620;
const H: u32 = 877; // A4 at 75 dpi

fn tmp(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("e2e")
        .join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Light paper, dark "text" bars, blue bars, a colored photo block.
fn test_page() -> Vec<u8> {
    let mut img = vec![0u8; (W * H * 3) as usize];
    for y in 0..H {
        for x in 0..W {
            let v = (245 - (y * 8 / H)) as u8;
            let c = if (60..140).contains(&x) && (40..100).contains(&y) {
                [(x * 3) as u8, (y * 2) as u8, 128]
            } else if y > 150
                && y < 700
                && (y / 6) % 3 == 0
                && x > 50
                && x < 570
                && (x / 9) % 4 != 0
            {
                if y > 600 { [30, 40, 160] } else { [20, 20, 20] }
            } else {
                [v, v, v - 6]
            };
            let i = ((y * W + x) * 3) as usize;
            img[i..i + 3].copy_from_slice(&c);
        }
    }
    img
}

fn write_png(path: &Path, rgb: &[u8]) {
    let f = std::fs::File::create(path).unwrap();
    let mut e = png::Encoder::new(f, W, H);
    e.set_color(png::ColorType::Rgb);
    e.set_pixel_dims(Some(png::PixelDimensions {
        xppu: 2953,
        yppu: 2953,
        unit: png::Unit::Meter,
    }));
    e.write_header().unwrap().write_image_data(rgb).unwrap();
}

fn compress(cfg: Config, input: &Path) -> (PathBuf, Vec<u8>) {
    let engine = Engine::new(cfg).unwrap();
    let out = compressed_path(input);
    let r = engine
        .compress_file(input, &out, &|_| {}, &CancelToken::new())
        .unwrap();
    assert!(r.failed.is_empty());
    let bytes = std::fs::read(&out).unwrap();
    (out, bytes)
}

/// Text dump of all objects without binary stream data (golden structure).
fn structure(bytes: &[u8]) -> String {
    let doc = lopdf::Document::load_mem(bytes).unwrap();
    let mut s = String::new();
    for (id, obj) in &doc.objects {
        let line = match obj {
            lopdf::Object::Stream(st) => {
                let mut d = st.dict.clone();
                d.remove(b"Length");
                format!("stream {d:?}")
            }
            other => format!("{other:?}"),
        };
        // Hashes change with any byte; keep them out of the snapshot.
        if !line.contains("XRef") {
            s.push_str(&format!("{} {}\n", id.0, line));
        }
    }
    s
}

#[test]
fn color_page_structure_and_naming() {
    let dir = tmp("color");
    let input = dir.join("page.png");
    write_png(&input, &test_page());
    // Pin the mask codec so the snapshot always covers the G4 path.
    let mut cfg = tiu_compressed_pdf_engine::profile("standard").unwrap();
    cfg.mask_encoder = tiu_compressed_pdf_core::config::StageConfig::named("ccitt-g4");
    let (out, bytes) = compress(cfg, &input);
    assert_eq!(out.file_name().unwrap(), "page-compressed.pdf");
    assert_eq!(
        compressed_path(&input).file_name().unwrap(),
        "page-compressed-2.pdf"
    );

    let doc = lopdf::Document::load_mem(&bytes).unwrap();
    assert_eq!(doc.get_pages().len(), 1);
    assert!(bytes.starts_with(b"%PDF-1.5"));
    let s = structure(&bytes);
    let raw = String::from_utf8_lossy(&bytes);
    assert!(raw.contains("/Type /ObjStm") && raw.contains("/Type /XRef"));
    assert!(
        !raw.contains("/Type /Page"),
        "page dictionaries must live in object streams"
    );
    assert!(
        s.contains("Mask"),
        "foreground with explicit mask expected:\n{s}"
    );
    assert!(s.contains("DCTDecode"));
    insta::assert_snapshot!("color_page_structure", s);
}

#[test]
fn deterministic_output() {
    let dir = tmp("det");
    let input = dir.join("page.png");
    write_png(&input, &test_page());
    let (_, a) = compress(
        tiu_compressed_pdf_engine::profile("standard").unwrap(),
        &input,
    );
    let (_, b) = compress(
        tiu_compressed_pdf_engine::profile("standard").unwrap(),
        &input,
    );
    assert_eq!(a, b);
}

#[test]
fn classic_xref_and_all_profiles_parse() {
    let dir = tmp("profiles");
    let input = dir.join("page.png");
    write_png(&input, &test_page());
    for p in tiu_compressed_pdf_engine::PROFILES {
        let mut cfg = tiu_compressed_pdf_engine::profile(p).unwrap();
        for object_streams in [true, false] {
            cfg.pdf.object_streams = object_streams;
            let (_, bytes) = compress(cfg.clone(), &input);
            let doc = lopdf::Document::load_mem(&bytes).unwrap();
            assert_eq!(
                doc.get_pages().len(),
                1,
                "profile {p}, objstm {object_streams}"
            );
        }
    }
}

#[test]
fn embedded_config_roundtrips() {
    let dir = tmp("cfg");
    let input = dir.join("page.png");
    write_png(&input, &test_page());
    let cfg = tiu_compressed_pdf_engine::profile("smallest").unwrap();
    let (_, bytes) = compress(cfg.clone(), &input);
    let doc = lopdf::Document::load_mem(&bytes).unwrap();
    let cat = doc.catalog().unwrap();
    let pi = cat.get(b"PieceInfo").unwrap().as_dict().unwrap();
    let app = pi.get(b"TIUCompressedPDF").unwrap().as_dict().unwrap();
    let id = app.get(b"Private").unwrap().as_reference().unwrap();
    let st = doc.get_object(id).unwrap().as_stream().unwrap();
    let json = String::from_utf8(st.decompressed_content().unwrap()).unwrap();
    assert_eq!(Config::from_json(&json).unwrap(), cfg);
}

#[test]
fn bad_input_is_an_error_not_a_panic() {
    let dir = tmp("bad");
    let input = dir.join("broken.png");
    std::fs::write(&input, b"\x89PNG garbage").unwrap();
    let engine = Engine::new(Config::default()).unwrap();
    assert!(
        engine
            .compress_file(&input, &dir.join("o.pdf"), &|_| {}, &CancelToken::new())
            .is_err()
    );
    assert!(!dir.join("o.pdf").exists());
}

/// Scanned PDF with an invisible OCR text layer: the text must survive
/// compression (searchable, copyable), drawn invisibly over the MRC layers.
#[test]
fn text_layer_of_input_pdf_is_kept() {
    use tiu_compressed_pdf_core::page::{
        LayerRect, MrcPage, PageLayer, PageStats, PdfValue, TextLayer,
    };
    use tiu_compressed_pdf_core::stage::{ColorModel, EncodedImage, ImageFilter};
    use tiu_compressed_pdf_pdf::{DocumentMeta, PdfWriter, WriterOptions};

    let dir = tmp("textlayer");
    let input = dir.join("ocr-scan.pdf");
    let rgb = test_page();
    let size_pt = (W as f32 * 72.0 / 75.0, H as f32 * 72.0 / 75.0);
    let rect = LayerRect {
        x: 0.0,
        y: 0.0,
        width: size_pt.0,
        height: size_pt.1,
    };
    let image = EncodedImage {
        data: miniz_oxide::deflate::compress_to_vec_zlib(&rgb, 6),
        filter: ImageFilter::Flate { predictor: 1 },
        color: ColorModel::Rgb,
        bits_per_component: 8,
        size: tiu_compressed_pdf_core::Size::new(W, H),
    };
    // OCR-style layer: invisible, standard font, written with a page-origin offset.
    let font = PdfValue::Dict(vec![
        (b"Type".to_vec(), PdfValue::Name(b"Font".to_vec())),
        (b"Subtype".to_vec(), PdfValue::Name(b"Type1".to_vec())),
        (b"BaseFont".to_vec(), PdfValue::Name(b"Helvetica".to_vec())),
        (
            b"Encoding".to_vec(),
            PdfValue::Name(b"WinAnsiEncoding".to_vec()),
        ),
    ]);
    let mut objects = std::collections::BTreeMap::new();
    objects.insert(7, font);
    let text = TextLayer {
        content: b"q 3 Tr BT /F1 12 Tf 72 700 Td (Invoice 2026-118 total 16,895.00) Tj ET Q 0 0 1 rg 0 0 10 10 re f".to_vec(),
        resources: vec![(b"Font".to_vec(), PdfValue::Dict(vec![(b"F1".to_vec(), PdfValue::Ref(7))]))],
        objects,
        strippable_descriptors: Default::default(),
    };
    let page = MrcPage {
        size_pt,
        layers: vec![PageLayer::Image { rect, image }, PageLayer::Text(text)],
        stats: PageStats::default(),
    };
    let mut w = PdfWriter::new(Vec::new(), WriterOptions::default()).unwrap();
    w.add_page(&page).unwrap();
    std::fs::write(&input, w.finish(&DocumentMeta::default()).unwrap()).unwrap();

    for (mode, expect) in [("keep", true), ("drop", false)] {
        let mut cfg = mrc_profile();
        cfg.pdf.text_layer = if mode == "keep" {
            tiu_compressed_pdf_core::config::TextLayerMode::Keep
        } else {
            tiu_compressed_pdf_core::config::TextLayerMode::Drop
        };
        let (_, bytes) = compress(cfg, &input);
        let doc = lopdf::Document::load_mem(&bytes).unwrap();
        let text = doc.extract_text(&[1]).unwrap_or_default();
        assert_eq!(
            text.contains("Invoice 2026-118 total 16,895.00"),
            expect,
            "mode {mode}: {text:?}"
        );
        let content = doc.get_page_content(*doc.get_pages().get(&1).unwrap());
        let raw = String::from_utf8_lossy(&content);
        assert!(
            !raw.contains(" re f"),
            "paths of the source must not be copied"
        );
        let _ = std::fs::remove_file(dir.join("ocr-scan-compressed.pdf"));
    }
}

fn mrc_profile() -> Config {
    mrc_engine_profile("standard")
}

fn mrc_engine_profile(p: &str) -> Config {
    tiu_compressed_pdf_engine::profile(p).unwrap()
}
