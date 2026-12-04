//! Vergleich für README und Website: TIU Compressed PDF (MRC) gegen das übliche
//! Standardverfahren „Auflösung reduzieren + JPEG“ bei GLEICHER Dateigröße.
//!
//! Aufruf:
//!   cargo run --release -p tiu-compressed-pdf-eval --example comparison -- docs/sample/sample-scan.jpg docs/images/comparison
//! Schreibt Ausschnitte (PNG, 1:1 bei 300 dpi) für Original, Standard und
//! TIU Compressed PDF sowie `comparison.json` mit Größen und Parametern.
//! `scripts/comparison-image.swift` setzt daraus das beschriftete Vergleichsbild.
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use tiu_compressed_pdf_core::page::{LayerRect, MrcPage, PageLayer, PageStats};
use tiu_compressed_pdf_core::stage::{ImageRole, StageCtx};
use tiu_compressed_pdf_core::{CancelToken, NoDebug, PageImage, RgbImage, ops};
use tiu_compressed_pdf_eval::metrics::compare;
use tiu_compressed_pdf_eval::reconstruct::reconstruct;
use tiu_compressed_pdf_pdf::{DocumentMeta, PdfWriter, WriterOptions};

fn pdf_bytes(page: &MrcPage) -> Vec<u8> {
    let mut w = PdfWriter::new(
        Vec::new(),
        WriterOptions {
            object_streams: true,
            keep_font_programs: false,
        },
    )
    .unwrap();
    w.add_page(page).unwrap();
    w.finish(&DocumentMeta {
        producer: "comparison".into(),
        config_json: None,
    })
    .unwrap()
}

fn to_rgb(img: &PageImage) -> RgbImage {
    match img {
        PageImage::Rgb(c) => c.clone(),
        PageImage::Gray(g) => RgbImage::from_packed(
            g.size(),
            &g.to_packed()
                .iter()
                .flat_map(|&v| [v, v, v])
                .collect::<Vec<_>>(),
        )
        .unwrap(),
    }
}

fn save_crop(img: &RgbImage, (x, y, w, h): (u32, u32, u32, u32), path: &Path) {
    let mut data = Vec::with_capacity((w * h * 3) as usize);
    for yy in y..y + h {
        data.extend_from_slice(&img.row(yy)[(x * 3) as usize..((x + w) * 3) as usize]);
    }
    let f = std::fs::File::create(path).unwrap();
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    e.set_color(png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(&data).unwrap();
}

/// Standardverfahren: auf `dpi` verkleinern, JPEG mit Qualität `q`, eine Bildebene.
fn standard_page(input: &PageImage, src_dpi: f32, dpi: f32, q: u8, size_pt: (f32, f32)) -> MrcPage {
    let small = ops::downscale_page(input, input.size().scaled(dpi / src_dpi));
    let enc =
        tiu_compressed_pdf_codecs::jpeg::JpegEncoder::factory(&serde_json::json!({ "quality": q }))
            .unwrap();
    let mut d = NoDebug;
    let c = CancelToken::new();
    let mut ctx = StageCtx {
        dpi: tiu_compressed_pdf_core::Dpi::uniform(dpi),
        debug: &mut d,
        cancel: &c,
    };
    let image = enc.encode(&small, ImageRole::Photo, &mut ctx).unwrap();
    let rect = LayerRect {
        x: 0.0,
        y: 0.0,
        width: size_pt.0,
        height: size_pt.1,
    };
    MrcPage {
        size_pt,
        layers: vec![PageLayer::Image { rect, image }],
        stats: PageStats::default(),
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let input = PathBuf::from(args.next().expect("Eingabebild angeben"));
    let out = PathBuf::from(
        args.next()
            .unwrap_or_else(|| "docs/images/comparison".into()),
    );
    std::fs::create_dir_all(&out).unwrap();

    let page = tiu_compressed_pdf_io::open(&input, 300.0)
        .unwrap()
        .page(0)
        .unwrap();
    let (orig, dpi, size) = (page.image.clone(), page.dpi.mean(), page.image.size());
    let input_bytes = std::fs::metadata(&input).unwrap().len();

    // 1. TIU Compressed PDF, Profil „standard“
    let engine = tiu_compressed_pdf_engine::Engine::new(
        tiu_compressed_pdf_engine::profile("standard").unwrap(),
    )
    .unwrap();
    let mrc = engine
        .pipeline()
        .run_page(page, &mut NoDebug, &CancelToken::new())
        .unwrap();
    let mrc_pdf = pdf_bytes(&mrc);
    std::fs::write(out.join("tiu-compressed-pdf.pdf"), &mrc_pdf).unwrap();
    let target = mrc_pdf.len();

    // 2. Standardverfahren bei gleicher Größe: höchste JPEG-Qualität, die passt.
    //    Erst 150 dpi (typische „Dateigröße reduzieren“-Voreinstellung), sonst weniger.
    let mut chosen = None;
    'outer: for sd in [150.0f32, 100.0, 75.0, 50.0] {
        for q in (5..=95u8).rev().step_by(1) {
            let p = standard_page(&orig, dpi, sd, q, mrc.size_pt);
            let b = pdf_bytes(&p);
            if b.len() <= target {
                chosen = Some((sd, q, p, b));
                break 'outer;
            }
        }
    }
    let (std_dpi, std_q, std_page, std_pdf) =
        chosen.expect("kein Standard-Ergebnis passt in die Zielgröße");
    std::fs::write(out.join("standard.pdf"), &std_pdf).unwrap();
    // Typische Voreinstellung (150 dpi, Qualität 60) zum Größenvergleich
    let typical = pdf_bytes(&standard_page(&orig, dpi, 150.0, 60, mrc.size_pt)).len();

    // 3. Rekonstruktion wie im PDF-Viewer und Qualitätsmaße
    let rec_mrc = reconstruct(&mrc, size).unwrap();
    let rec_std = reconstruct(&std_page, size).unwrap();
    let gray = orig.luma();
    let q_mrc = compare(
        &gray,
        &PageImage::Rgb(rec_mrc.image.clone()).luma(),
        &rec_mrc.ink,
    );
    let q_std = compare(
        &gray,
        &PageImage::Rgb(rec_std.image.clone()).luma(),
        &rec_mrc.ink,
    );

    // 4. Ausschnitte (Pixel bei 300 dpi)
    let crops = [
        ("text", (236, 1180, 640, 330)),
        ("table", (1620, 1610, 640, 400)),
        ("photo", (1560, 2160, 640, 300)),
        ("stamp", (1580, 2830, 640, 440)),
        ("signature", (236, 2860, 640, 300)),
    ];
    let o = to_rgb(&orig);
    for (name, r) in crops {
        save_crop(&o, r, &out.join(format!("{name}-original.png")));
        save_crop(&rec_std.image, r, &out.join(format!("{name}-standard.png")));
        save_crop(
            &rec_mrc.image,
            r,
            &out.join(format!("{name}-compressed.png")),
        );
    }
    let json = serde_json::json!({
        "input": input.file_name().unwrap().to_string_lossy(),
        "input_bytes": input_bytes,
        "tiu_compressed_pdf_bytes": mrc_pdf.len(),
        "standard_bytes": std_pdf.len(),
        "standard_dpi": std_dpi,
        "standard_jpeg_quality": std_q,
        "typical_150dpi_q60_bytes": typical,
        "ssim_text": { "tiu_compressed_pdf": q_mrc.ssim_text, "standard": q_std.ssim_text },
        "ssim_other": { "tiu_compressed_pdf": q_mrc.ssim_other, "standard": q_std.ssim_other },
        "psnr": { "tiu_compressed_pdf": q_mrc.psnr, "standard": q_std.psnr },
    });
    std::fs::write(
        out.join("comparison.json"),
        serde_json::to_string_pretty(&json).unwrap(),
    )
    .unwrap();
    println!("{}", serde_json::to_string_pretty(&json).unwrap());
}
