//! Image-PDF input: write single-image pages with our writer, read them back.
#![allow(clippy::unwrap_used)]

use tiu_compressed_pdf_core::page::{LayerRect, MrcPage, PageLayer, PageStats};
use tiu_compressed_pdf_core::stage::{
    ColorModel, EncodedImage, EncodedMask, ImageFilter, MaskFilter,
};
use tiu_compressed_pdf_core::{Bitmap, PageImage, Size};
use tiu_compressed_pdf_pdf::{DocumentMeta, PdfWriter, WriterOptions};

const W: u32 = 150;
const H: u32 = 100; // drawn at 72 pt/inch × (150/100 dpi) → 100 dpi

fn write_pdf(layer: PageLayer, path: &std::path::Path) {
    let page = MrcPage {
        size_pt: (W as f32 * 0.72, H as f32 * 0.72),
        layers: vec![layer],
        stats: PageStats::default(),
    };
    let mut w = PdfWriter::new(
        Vec::new(),
        WriterOptions {
            object_streams: true,
            keep_font_programs: false,
        },
    )
    .unwrap();
    w.add_page(&page).unwrap();
    std::fs::write(path, w.finish(&DocumentMeta::default()).unwrap()).unwrap();
}

fn rect() -> LayerRect {
    LayerRect {
        x: 0.0,
        y: 0.0,
        width: W as f32 * 0.72,
        height: H as f32 * 0.72,
    }
}

fn tmp(name: &str) -> std::path::PathBuf {
    let d = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("pdf_input");
    std::fs::create_dir_all(&d).unwrap();
    d.join(name)
}

#[test]
fn flate_rgb_roundtrip() {
    let raw: Vec<u8> = (0..W * H)
        .flat_map(|i| [(i % 251) as u8, (i / 7 % 256) as u8, (i * 3 % 256) as u8])
        .collect();
    let image = EncodedImage {
        data: miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6),
        filter: ImageFilter::Flate { predictor: 1 },
        color: ColorModel::Rgb,
        bits_per_component: 8,
        size: Size::new(W, H),
    };
    let path = tmp("rgb.pdf");
    write_pdf(
        PageLayer::Image {
            rect: rect(),
            image,
        },
        &path,
    );
    let mut src = tiu_compressed_pdf_io::open(&path, 300.0).unwrap();
    assert_eq!(src.page_count(), 1);
    let p = src.page(0).unwrap();
    assert!((p.dpi.x - 100.0).abs() < 0.5 && !p.dpi_assumed);
    match p.image {
        PageImage::Rgb(img) => assert_eq!(img.to_packed(), raw),
        other => panic!("expected RGB, got {other:?}"),
    }
}

#[test]
fn g4_stencil_roundtrip() {
    let m = Bitmap::from_fn(Size::new(W, H), |x, y| (x / 5 + y / 7) % 3 == 0);
    let mask = EncodedMask {
        data: tiu_compressed_pdf_codecs::ccitt::encode_g4(&m),
        filter: MaskFilter::CcittG4 { black_is_1: false },
        size: m.size(),
        one_is_ink: false,
    };
    let path = tmp("g4.pdf");
    write_pdf(
        PageLayer::Stencil {
            rect: rect(),
            mask,
            color: [0, 0, 0],
        },
        &path,
    );
    let p = tiu_compressed_pdf_io::open(&path, 300.0)
        .unwrap()
        .page(0)
        .unwrap();
    assert!(p.source_bilevel);
    let PageImage::Gray(g) = p.image else {
        panic!("expected gray")
    };
    for y in 0..H {
        for x in 0..W {
            assert_eq!(g.pixel(x, y)[0] == 0, m.get(x, y), "pixel {x},{y}");
        }
    }
}

#[test]
fn garbage_is_an_error() {
    let path = tmp("bad.pdf");
    std::fs::write(&path, b"%PDF-1.4\nnot really a pdf").unwrap();
    assert!(tiu_compressed_pdf_io::open(&path, 300.0).is_err());
}

/// One-page A4 PDF with a 2×2 gray image `/Im` and a font `/F`.
fn page_with_content(content: &str, name: &str) -> std::path::PathBuf {
    use lopdf::{Document, Object, Stream, dictionary};
    let mut d = Document::with_version("1.5");
    let pages = d.new_object_id();
    let image = d.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Image", "Width" => 2, "Height" => 2,
            "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8,
        },
        vec![0, 255, 255, 0],
    ));
    let font = d.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
    });
    let form = d.add_object(Stream::new(
        dictionary! { "Type" => "XObject", "Subtype" => "Form" },
        b"BT /F 12 Tf (in a form) Tj ET".to_vec(),
    ));
    let content = d.add_object(Stream::new(dictionary! {}, content.as_bytes().to_vec()));
    let page = d.add_object(dictionary! {
        "Type" => "Page", "Parent" => pages, "Contents" => content,
        "Resources" => dictionary! {
            "XObject" => dictionary! { "Im" => image, "Fm" => form },
            "Font" => dictionary! { "F" => font },
        },
    });
    d.objects.insert(
        pages,
        Object::Dictionary(dictionary! {
            "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        }),
    );
    let root = d.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    d.trailer.set("Root", root);
    let path = tmp(name);
    d.save(&path).unwrap();
    path
}

fn read_first(content: &str, name: &str) -> Result<(), String> {
    tiu_compressed_pdf_io::open(&page_with_content(content, name), 300.0)
        .unwrap()
        .page(0)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

const FULL: &str = "q 595 0 0 842 0 0 cm /Im Do Q";

#[test]
fn scan_pages_are_accepted() {
    let text = "BT /F 12 Tf (ocr) Tj ET";
    for (i, content) in [
        FULL.to_string(),
        // small margin around the scan
        "q 560 0 0 800 17 21 cm /Im Do Q".to_string(),
        // rotated placement
        "q 0 842 -595 0 595 0 cm /Im Do Q".to_string(),
        // invisible OCR text over the scan, visible text hidden under it
        format!("{FULL} 3 Tr {text}"),
        format!("{text} {FULL}"),
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(
            read_first(content, &format!("ok{i}.pdf")),
            Ok(()),
            "{content}"
        );
    }
}

#[test]
fn digital_pages_are_rejected() {
    for (i, (content, why)) in [
        // a logo on a page of text
        (
            "q 130 0 0 60 410 765 cm /Im Do Q BT /F 12 Tf (Letter) Tj ET".to_string(),
            "covers",
        ),
        ("q 130 0 0 60 410 765 cm /Im Do Q".to_string(), "covers"),
        (format!("{FULL} BT /F 12 Tf (stamp) Tj ET"), "visible text"),
        // `q`/`Q` restore the render mode
        (
            format!("{FULL} q 3 Tr Q BT /F 12 Tf (x) Tj ET"),
            "visible text",
        ),
        (format!("{FULL} /Fm Do"), "visible text"),
        (
            "BT /F 12 Tf (no image drawn) Tj ET".to_string(),
            "not drawn",
        ),
    ]
    .iter()
    .enumerate()
    {
        let err = read_first(content, &format!("bad{i}.pdf")).unwrap_err();
        assert!(err.contains(why), "{content}: {err}");
    }
}
