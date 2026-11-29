//! Image-PDF input: write single-image pages with our writer, read them back.
#![allow(clippy::unwrap_used)]

use compressed_pdf_core::page::{LayerRect, MrcPage, PageLayer, PageStats};
use compressed_pdf_core::stage::{ColorModel, EncodedImage, EncodedMask, ImageFilter, MaskFilter};
use compressed_pdf_core::{Bitmap, PageImage, Size};
use compressed_pdf_pdf::{DocumentMeta, PdfWriter, WriterOptions};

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
    let mut src = compressed_pdf_io::open(&path, 300.0).unwrap();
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
        data: compressed_pdf_codecs::ccitt::encode_g4(&m),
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
    let p = compressed_pdf_io::open(&path, 300.0)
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
    assert!(compressed_pdf_io::open(&path, 300.0).is_err());
}
