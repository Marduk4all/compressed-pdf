//! Digitally created and mixed PDFs are rewritten, keeping their content.
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use lopdf::{Document, Object, Stream, dictionary};
use tiu_compressed_pdf_core::CancelToken;
use tiu_compressed_pdf_engine::{Engine, EngineError, FileReport, compressed_path, profile};

const W: u32 = 620;
const H: u32 = 877; // A4 at 75 dpi

fn tmp(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("digital")
        .join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn image(d: &mut Document, w: u32, h: u32, cs: &str, data: Vec<u8>) -> lopdf::ObjectId {
    d.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Image",
            "Width" => i64::from(w), "Height" => i64::from(h),
            "ColorSpace" => cs, "BitsPerComponent" => 8,
        },
        data,
    ))
}

/// A black and white "signature", stored as uncompressed gray.
fn signature(d: &mut Document) -> lopdf::ObjectId {
    let data = (0..80u32)
        .flat_map(|y| (0..300u32).map(move |x| (x, y)))
        .map(|(x, y)| {
            let stroke = 40 + ((x * x / 97 + x / 3) % 50).abs_diff(25) - 12;
            if y.abs_diff(stroke) < 3 { 0 } else { 255 }
        })
        .collect();
    image(d, 300, 80, "DeviceGray", data)
}

/// Paper with dark bars, the whole page.
fn scan(d: &mut Document) -> lopdf::ObjectId {
    let mut data = Vec::new();
    for y in 0..H {
        for x in 0..W {
            let ink = y > 150 && y < 700 && (y / 6) % 3 == 0 && x > 50 && x < 570;
            let v = if ink { 20 } else { 240 + ((x + y) % 5) as u8 };
            data.extend_from_slice(&[v, v, v]);
        }
    }
    image(d, W, H, "DeviceRGB", data)
}

type MakeImage = fn(&mut Document) -> lopdf::ObjectId;

/// Builds a PDF from pages of (content, image).
fn document(
    path: &Path,
    pages: &[(&str, MakeImage)],
    extra: impl FnOnce(&mut Document, &mut lopdf::Dictionary),
) {
    let mut d = Document::with_version("1.6");
    let tree = d.new_object_id();
    let font = d.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
    });
    let mut kids: Vec<Object> = Vec::new();
    for (content, make) in pages {
        let im = make(&mut d);
        let c = d.add_object(Stream::new(dictionary! {}, content.as_bytes().to_vec()));
        let page = d.add_object(dictionary! {
            "Type" => "Page", "Parent" => tree, "Contents" => c,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Resources" => dictionary! {
                "XObject" => dictionary! { "Im" => im },
                "Font" => dictionary! { "F" => font },
            },
        });
        kids.push(page.into());
    }
    let count = kids.len() as i64;
    d.objects.insert(
        tree,
        dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }.into(),
    );
    let mut catalog = dictionary! { "Type" => "Catalog", "Pages" => tree };
    extra(&mut d, &mut catalog);
    let root = d.add_object(catalog);
    d.trailer.set("Root", root);
    d.save(path).unwrap();
}

fn compress(input: &Path) -> Result<FileReport, EngineError> {
    Engine::new(profile("standard").unwrap())
        .unwrap()
        .compress_file(input, &compressed_path(input), &|_| {}, &CancelToken::new())
}

fn page_content(d: &Document, n: u32) -> String {
    String::from_utf8_lossy(&d.get_page_content(d.get_pages()[&n])).into_owned()
}

fn images(d: &Document) -> Vec<(i64, i64)> {
    d.objects
        .values()
        .filter_map(|o| o.as_stream().ok())
        .filter(|s| s.dict.get(b"Width").is_ok())
        .map(|s| {
            let int = |k: &[u8]| s.dict.get(k).and_then(Object::as_i64).unwrap_or(1);
            (int(b"Width"), int(b"BitsPerComponent"))
        })
        .collect()
}

const LETTER: &str = "q 150 0 0 40 60 300 cm /Im Do Q BT /F 12 Tf 60 700 Td (Dear reader) Tj ET";
const SCAN: &str = "q 595 0 0 842 0 0 cm /Im Do Q";

#[test]
fn digital_document_keeps_its_content() {
    let input = tmp("letter").join("letter.pdf");
    document(&input, &[(LETTER, signature)], |d, catalog| {
        // An outline-like extra the rewrite must not lose.
        let o = d.add_object(dictionary! { "Type" => "Outlines", "Count" => 0 });
        catalog.set("Outlines", o);
    });
    let report = compress(&input).unwrap();
    assert!(report.output_bytes < report.input_bytes);
    let out = Document::load(&report.output).unwrap();
    assert_eq!(out.get_pages().len(), 1);
    assert_eq!(page_content(&out, 1).trim(), LETTER);
    assert!(out.catalog().unwrap().has(b"Outlines"));
    assert_eq!(images(&out), vec![(300, 1)]);
    // Deterministic.
    let again = compress(&input).unwrap();
    assert_eq!(
        std::fs::read(&report.output).unwrap(),
        std::fs::read(&again.output).unwrap()
    );
}

#[test]
fn mixed_document_rebuilds_scans_and_loses_no_page() {
    let input = tmp("mixed").join("mixed.pdf");
    document(&input, &[(LETTER, signature), (SCAN, scan)], |_, _| {});
    let report = compress(&input).unwrap();
    assert!(report.failed.is_empty());
    assert!(report.pages[0].kind.is_none() && report.pages[1].kind.is_some());
    assert!(report.factor() > 5.0, "{}", report.factor());
    let out = Document::load(&report.output).unwrap();
    assert_eq!(out.get_pages().len(), 2);
    assert!(page_content(&out, 1).contains("(Dear reader) Tj"));
    assert!(page_content(&out, 2).starts_with("q 595 0 0 842 0 0 cm"));
    // The original page-sized color raster is gone.
    assert!(!images(&out).contains(&(i64::from(W), 8)));
}

/// A scan that is rotated, inset, annotated or bookmarked keeps all of that.
#[test]
fn scans_that_are_more_than_a_raster_keep_it() {
    type Edit = fn(&mut Document);
    const INSET: &str = "q 559 0 0 794 18 24 cm /Im Do Q";
    fn first_page(d: &mut Document) -> &mut lopdf::Dictionary {
        let id = d.get_pages()[&1];
        d.get_dictionary_mut(id).unwrap()
    }
    let cases: [(&str, &str, Edit); 4] = [
        ("rotated", SCAN, |d| first_page(d).set("Rotate", 90)),
        ("inset", INSET, |_| {}),
        ("annotated", SCAN, |d| {
            let note = d.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Square" });
            first_page(d).set("Annots", vec![note.into()]);
        }),
        ("bookmarked", SCAN, |d| {
            let item = d.add_object(dictionary! { "Title" => Object::string_literal("A") });
            let o = d.add_object(dictionary! { "Type" => "Outlines", "First" => item });
            d.catalog_mut().unwrap().set("Outlines", o);
        }),
    ];
    for (name, content, edit) in cases {
        let input = tmp(name).join("s.pdf");
        document(&input, &[(content, scan)], |_, _| {});
        let mut d = Document::load(&input).unwrap();
        edit(&mut d);
        d.save(&input).unwrap();
        let report = compress(&input).unwrap();
        assert!(report.factor() > 5.0, "{name}");
        let out = Document::load(&report.output).unwrap();
        let page = out.get_dictionary(out.get_pages()[&1]).unwrap();
        match name {
            "rotated" => assert_eq!(page.get(b"Rotate").unwrap().as_i64().unwrap(), 90),
            "inset" => assert!(page_content(&out, 1).starts_with("q 559 0 0 794 18 24 cm")),
            "annotated" => assert!(page.has(b"Annots")),
            _ => assert!(out.catalog().unwrap().has(b"Outlines")),
        }
    }
}

/// Font programs go only where nothing but invisible text needs the font.
#[test]
fn font_programs_stay_where_text_is_visible() {
    const OCR: &str = "q 595 0 0 842 0 0 cm /Im Do Q BT 3 Tr /F 12 Tf 60 700 Td (ocr) Tj ET";
    let embed = |d: &mut Document| {
        let program = d.add_object(Stream::new(dictionary! {}, vec![7; 4000]));
        let descriptor = d.add_object(dictionary! {
            "Type" => "FontDescriptor", "FontFile2" => program,
        });
        for o in d.objects.values_mut() {
            if let Ok(f) = o.as_dict_mut()
                && f.get(b"Type").and_then(Object::as_name).ok() == Some(b"Font".as_slice())
            {
                f.set("FontDescriptor", descriptor);
                f.set("Encoding", "WinAnsiEncoding");
            }
        }
    };
    let has_program = |path: &Path| {
        let d = Document::load(path).unwrap();
        d.objects
            .values()
            .any(|o| o.as_dict().is_ok_and(|d| d.has(b"FontFile2")))
    };
    // The second page forces the document route; its text is visible or not.
    for (name, second, kept) in [("visible", Some(LETTER), true), ("hidden", None, false)] {
        let input = tmp(&format!("fonts-{name}")).join("f.pdf");
        let mut pages: Vec<(&str, MakeImage)> = vec![(OCR, scan)];
        pages.extend(second.map(|c| (c, signature as MakeImage)));
        document(&input, &pages, |_, catalog| {
            catalog.set("Outlines", dictionary! { "First" => dictionary! {} });
        });
        let mut d = Document::load(&input).unwrap();
        embed(&mut d);
        d.save(&input).unwrap();
        assert_eq!(
            has_program(&compress(&input).unwrap().output),
            kept,
            "{name}"
        );
    }
}

/// A smooth color picture of 1200 × 900 pixels, stored losslessly.
fn photo(d: &mut Document) -> lopdf::ObjectId {
    let data = (0..900u32)
        .flat_map(|y| (0..1200u32).map(move |x| (x, y)))
        .flat_map(|(x, y)| [(x / 5) as u8, (y / 4) as u8, ((x * y) / 4300) as u8])
        .collect();
    image(d, 1200, 900, "DeviceRGB", data)
}

fn widths(path: &Path) -> Vec<i64> {
    let out = Document::load(path).unwrap();
    images(&out).into_iter().map(|i| i.0).collect()
}

#[test]
fn pictures_are_reduced_to_the_profile_resolution() {
    // 1200 px on 288 pt = 4 inches: 300 dpi.
    const SHOWN: &str = "q 288 0 0 216 60 300 cm /Im Do Q BT /F 12 Tf 60 700 Td (x) Tj ET";
    // Drawn a second time, larger: the larger use counts (150 dpi).
    const TWICE: &str = "q 288 0 0 216 0 0 cm /Im Do Q q 576 0 0 432 0 300 cm /Im Do Q \
                         BT /F 12 Tf 60 800 Td (x) Tj ET";
    for (name, content, profile_name, width) in [
        ("extreme", SHOWN, "extreme", 400),
        ("standard", SHOWN, "standard", 800),
        ("archive", SHOWN, "archive", 1200),
        ("twice", TWICE, "extreme", 800),
    ] {
        let input = tmp(name).join("p.pdf");
        document(&input, &[(content, photo)], |_, _| {});
        let report = Engine::new(profile(profile_name).unwrap())
            .unwrap()
            .compress_file(
                &input,
                &compressed_path(&input),
                &|_| {},
                &CancelToken::new(),
            )
            .unwrap();
        assert_eq!(widths(&report.output), vec![width], "{name}");
    }
}

#[test]
fn pictures_with_unknown_uses_keep_their_size() {
    const SHOWN: &str = "q 288 0 0 216 60 300 cm /Im Do Q BT /F 12 Tf 60 700 Td (x) Tj ET";
    let input = tmp("pattern").join("p.pdf");
    document(&input, &[(SHOWN, photo)], |d, catalog| {
        // Something else (a pattern, say) also names the picture.
        let im = d
            .objects
            .iter()
            .find(|(_, o)| o.as_stream().is_ok_and(|s| s.dict.has(b"Width")))
            .map(|(id, _)| *id)
            .unwrap();
        catalog.set(
            "Elsewhere",
            dictionary! { "XObject" => dictionary! { "P" => im } },
        );
    });
    let report = Engine::new(profile("extreme").unwrap())
        .unwrap()
        .compress_file(
            &input,
            &compressed_path(&input),
            &|_| {},
            &CancelToken::new(),
        )
        .unwrap();
    assert_eq!(widths(&report.output), vec![1200]);
}

#[test]
fn signed_and_compact_documents_are_left_alone() {
    let dir = tmp("refused");
    let signed = dir.join("signed.pdf");
    document(&signed, &[(LETTER, signature)], |d, catalog| {
        let sig = d.add_object(dictionary! {
            "Type" => "Sig", "ByteRange" => vec![0.into(), 1.into(), 2.into(), 3.into()],
        });
        catalog.set("Perms", dictionary! { "DocMDP" => sig });
    });
    let err = compress(&signed).unwrap_err().to_string();
    assert!(err.contains("signed"), "{err}");

    // Compressing a result again cannot gain anything.
    let input = dir.join("letter.pdf");
    document(&input, &[(LETTER, signature)], |_, _| {});
    let first = compress(&input).unwrap().output;
    assert!(matches!(compress(&first), Err(EngineError::NotSmaller)));
    assert!(!compressed_path(&first).exists());
    assert!(!compressed_path(&first).with_extension("pdf.part").exists());
}
