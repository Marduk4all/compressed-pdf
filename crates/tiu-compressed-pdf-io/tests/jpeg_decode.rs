//! JPEG decoding must match the encoder output for all sizes and
//! subsampling modes (guards against decoder upsampling bugs).
#![allow(clippy::unwrap_used)]

use jpeg_encoder::{ColorType, Encoder, SamplingFactor};
use tiu_compressed_pdf_core::PageImage;

fn psnr(a: &[u8], b: &[u8]) -> f64 {
    let se: f64 = a
        .iter()
        .zip(b)
        .map(|(x, y)| (*x as f64 - *y as f64).powi(2))
        .sum();
    let mse = se / a.len() as f64;
    if mse == 0.0 {
        99.0
    } else {
        10.0 * (255.0 * 255.0 / mse).log10()
    }
}

#[test]
fn roundtrip_sizes_and_subsampling() {
    let mut failures = Vec::new();
    for (w, h) in [
        (16u16, 16u16),
        (17, 9),
        (618, 884),
        (824, 1179),
        (413, 588),
        (1001, 7),
    ] {
        let rgb: Vec<u8> = (0..w as u32 * h as u32)
            .flat_map(|i| {
                let (x, y) = (i % w as u32, i / w as u32);
                [(x * 255 / w as u32) as u8, (y * 255 / h as u32) as u8, 128]
            })
            .collect();
        for sf in [
            SamplingFactor::R_4_4_4,
            SamplingFactor::R_4_2_0,
            SamplingFactor::R_4_2_2,
        ] {
            for opt in [false, true] {
                let mut out = Vec::new();
                let mut e = Encoder::new(&mut out, 60);
                e.set_sampling_factor(sf);
                e.set_optimized_huffman_tables(opt);
                e.encode(&rgb, w, h, ColorType::Rgb).unwrap();
                match tiu_compressed_pdf_io::decode_jpeg(&out) {
                    Ok(PageImage::Rgb(img)) => {
                        let p = psnr(&img.to_packed(), &rgb);
                        // Tiny/odd sizes lose a little more at chroma edges.
                        if p < 25.0 {
                            failures.push(format!("{w}x{h} {sf:?} opt={opt}: PSNR {p:.1}"));
                        }
                    }
                    Ok(_) => failures.push(format!("{w}x{h} {sf:?} opt={opt}: not RGB")),
                    Err(e) => failures.push(format!("{w}x{h} {sf:?} opt={opt}: {e}")),
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
