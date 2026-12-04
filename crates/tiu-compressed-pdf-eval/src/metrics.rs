//! Quality metrics on luma.
//!
//! SSIM uses non-overlapping 8×8 blocks (fast, adequate for A/B
//! comparisons; not identical to the Gaussian-window reference SSIM).
//! A block counts as "text" if it contains any ink pixel of the output.

use serde::Serialize;
use tiu_compressed_pdf_core::{Bitmap, GrayImage};

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Quality {
    pub psnr: f64,
    pub ssim: f64,
    pub ssim_text: f64,
    pub ssim_other: f64,
    pub text_blocks: u64,
}

const C1: f64 = (0.01 * 255.0) * (0.01 * 255.0);
const C2: f64 = (0.03 * 255.0) * (0.03 * 255.0);

pub fn compare(orig: &GrayImage, test: &GrayImage, ink: &Bitmap) -> Quality {
    let (w, h) = (
        orig.width().min(test.width()),
        orig.height().min(test.height()),
    );
    let mut se = 0f64;
    for y in 0..h {
        let (a, b) = (orig.row(y), test.row(y));
        for x in 0..w as usize {
            let d = a[x] as f64 - b[x] as f64;
            se += d * d;
        }
    }
    let mse = se / (w as f64 * h as f64);
    let psnr = if mse == 0.0 {
        99.0
    } else {
        10.0 * (255.0 * 255.0 / mse).log10()
    };
    let (mut s_all, mut n_all, mut s_t, mut n_t, mut s_o, mut n_o) =
        (0f64, 0u64, 0f64, 0u64, 0f64, 0u64);
    for by in 0..h / 8 {
        for bx in 0..w / 8 {
            let (mut sa, mut sb, mut saa, mut sbb, mut sab) = (0f64, 0f64, 0f64, 0f64, 0f64);
            let mut has_ink = false;
            for y in by * 8..by * 8 + 8 {
                let (ra, rb) = (orig.row(y), test.row(y));
                for x in bx * 8..bx * 8 + 8 {
                    let (a, b) = (ra[x as usize] as f64, rb[x as usize] as f64);
                    sa += a;
                    sb += b;
                    saa += a * a;
                    sbb += b * b;
                    sab += a * b;
                    has_ink |= ink.get(x, y);
                }
            }
            let n = 64.0;
            let (ma, mb) = (sa / n, sb / n);
            let (va, vb, cov) = (saa / n - ma * ma, sbb / n - mb * mb, sab / n - ma * mb);
            let s = ((2.0 * ma * mb + C1) * (2.0 * cov + C2))
                / ((ma * ma + mb * mb + C1) * (va + vb + C2));
            s_all += s;
            n_all += 1;
            if has_ink {
                s_t += s;
                n_t += 1;
            } else {
                s_o += s;
                n_o += 1;
            }
        }
    }
    let avg = |s: f64, n: u64| if n == 0 { 1.0 } else { s / n as f64 };
    Quality {
        psnr,
        ssim: avg(s_all, n_all),
        ssim_text: avg(s_t, n_t),
        ssim_other: avg(s_o, n_o),
        text_blocks: n_t,
    }
}
