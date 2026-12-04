//! Binarizers. 1 = ink (dark).

use serde::Deserialize;
use tiu_compressed_pdf_core::config::parse_params;
use tiu_compressed_pdf_core::stage::*;
use tiu_compressed_pdf_core::{Bitmap, ConfigError, GrayImage, StageError};

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OtsuParams {
    /// If the two class means differ by less than this, the page has no ink.
    pub min_contrast: u8,
}

impl Default for OtsuParams {
    fn default() -> Self {
        OtsuParams { min_contrast: 40 }
    }
}

/// Global Otsu threshold. Fast; fails on shadows and gradients (see Sauvola, M2).
pub struct Otsu {
    p: OtsuParams,
}
crate::stage_name!(Otsu, "otsu");

impl Otsu {
    pub fn factory(v: &serde_json::Value) -> Result<Box<dyn Binarizer>, ConfigError> {
        Ok(Box::new(Otsu {
            p: parse_params("otsu", v)?,
        }))
    }
}

/// Returns (threshold, mean below-or-equal, mean above).
pub fn otsu_threshold(hist: &[u64; 256]) -> (u8, f64, f64) {
    let total: u64 = hist.iter().sum();
    let sum_all: u64 = hist.iter().enumerate().map(|(i, &n)| i as u64 * n).sum();
    let (mut w0, mut sum0) = (0u64, 0u64);
    let (mut best, mut best_t) = (-1.0f64, 0u8);
    let (mut m0b, mut m1b) = (0.0, 0.0);
    for (t, &n) in hist.iter().enumerate() {
        w0 += n;
        sum0 += t as u64 * n;
        let w1 = total - w0;
        if w0 == 0 || w1 == 0 {
            continue;
        }
        let m0 = sum0 as f64 / w0 as f64;
        let m1 = (sum_all - sum0) as f64 / w1 as f64;
        let between = w0 as f64 * w1 as f64 * (m0 - m1) * (m0 - m1);
        if between > best {
            best = between;
            best_t = t as u8;
            m0b = m0;
            m1b = m1;
        }
    }
    (best_t, m0b, m1b)
}

impl Binarizer for Otsu {
    fn binarize(&self, gray: &GrayImage, ctx: &mut StageCtx) -> Result<Bitmap, StageError> {
        let mut hist = [0u64; 256];
        for y in 0..gray.height() {
            for &v in gray.row(y) {
                hist[v as usize] += 1;
            }
        }
        let (t, m0, m1) = otsu_threshold(&hist);
        if ctx.debug.enabled() {
            ctx.debug.stats(
                "binarizer",
                "otsu",
                serde_json::json!({ "threshold": t, "mean_dark": m0, "mean_light": m1 }),
            );
        }
        let mut out = Bitmap::new(gray.size());
        if m1 - m0 < self.p.min_contrast as f64 {
            return Ok(out);
        }
        for y in 0..gray.height() {
            for (x, &v) in gray.row(y).iter().enumerate() {
                if v <= t {
                    out.set(x as u32, y, true);
                }
            }
        }
        Ok(out)
    }
}

pub mod local;
