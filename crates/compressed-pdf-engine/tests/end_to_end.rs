//! End-to-end tests: image → PDF, checked with an independent parser (lopdf).
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use compressed_pdf_core::{CancelToken, Config};
use compressed_pdf_engine::{Engine, compressed_path};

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
    let mut cfg = compressed_pdf_engine::profile("standard").unwrap();
    cfg.mask_encoder = compressed_pdf_core::config::StageConfig::named("ccitt-g4");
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
    let (_, a) = compress(compressed_pdf_engine::profile("standard").unwrap(), &input);
    let (_, b) = compress(compressed_pdf_engine::profile("standard").unwrap(), &input);
    assert_eq!(a, b);
}

#[test]
fn classic_xref_and_all_profiles_parse() {
    let dir = tmp("profiles");
    let input = dir.join("page.png");
    write_png(&input, &test_page());
    for p in compressed_pdf_engine::PROFILES {
        let mut cfg = compressed_pdf_engine::profile(p).unwrap();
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
    let cfg = compressed_pdf_engine::profile("smallest").unwrap();
    let (_, bytes) = compress(cfg.clone(), &input);
    let doc = lopdf::Document::load_mem(&bytes).unwrap();
    let cat = doc.catalog().unwrap();
    let pi = cat.get(b"PieceInfo").unwrap().as_dict().unwrap();
    let app = pi.get(b"CompressedPDF").unwrap().as_dict().unwrap();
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
