//! Every mask codec must survive the full path: pipeline → PDF semantics
//! (filter output, /Decode, paint-where-0) → reconstruction.
#![allow(clippy::unwrap_used)]

use tiu_compressed_pdf_core::config::StageConfig;
use tiu_compressed_pdf_core::page::PageInput;
use tiu_compressed_pdf_core::{CancelToken, Dpi, NoDebug, PageImage, RgbImage, Size};
use tiu_compressed_pdf_eval::metrics::compare;
use tiu_compressed_pdf_eval::reconstruct::reconstruct;

fn page() -> PageInput {
    let size = Size::new(400, 300);
    let mut img = RgbImage::new_filled(size, 240);
    for y in 40..260 {
        for x in 30..370 {
            if (y / 6) % 3 == 0 && (x / 9) % 4 != 0 {
                img.set_pixel(x, y, if y > 200 { [30, 40, 160] } else { [20, 20, 20] });
            }
        }
    }
    PageInput {
        image: PageImage::Rgb(img),
        dpi: Dpi::uniform(150.0),
        source_bilevel: false,
        dpi_assumed: false,
        text_layer: None,
    }
}

#[test]
fn all_mask_codecs_reconstruct_correctly() {
    for codec in ["flate", "ccitt-g4", "jbig2-generic", "auto"] {
        let mut cfg = tiu_compressed_pdf_engine::profile("standard").unwrap();
        cfg.mask_encoder = StageConfig::named(codec);
        let engine = tiu_compressed_pdf_engine::Engine::new(cfg).unwrap();
        let input = page();
        let orig = input.image.luma();
        let size = input.image.size();
        let out = engine
            .pipeline()
            .run_page(input, &mut NoDebug, &CancelToken::new())
            .unwrap();
        let rec = reconstruct(&out, size).unwrap();
        let ink = rec.ink.count_ones() as f64 / size.area() as f64;
        assert!(
            ink > 0.05 && ink < 0.4,
            "{codec}: ink fraction {ink:.3} (inverted mask?)"
        );
        let q = compare(&orig, &PageImage::Rgb(rec.image).luma(), &rec.ink);
        assert!(q.psnr > 25.0 && q.ssim_text > 0.8, "{codec}: {q:?}");
    }
}
