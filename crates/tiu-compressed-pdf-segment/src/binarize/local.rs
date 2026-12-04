//! Local (adaptive) thresholding: Niblack, Sauvola, Wolf-Jolion.
//!
//! Window statistics come from sliding column sums, O(1) per pixel and only
//! O(width) extra memory. Sums are integers; the threshold formula uses f64
//! with IEEE-exact operations only (deterministic on every platform).

use serde::Deserialize;
use tiu_compressed_pdf_core::config::parse_params;
use tiu_compressed_pdf_core::stage::*;
use tiu_compressed_pdf_core::{Bitmap, ConfigError, GrayImage, StageError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Niblack,
    Sauvola,
    Wolf,
}

#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LocalParams {
    /// Window side length in millimetres (converted with the page DPI).
    pub window_mm: f32,
    /// Method constant k.
    pub k: f64,
    /// Sauvola dynamic range of the standard deviation.
    pub r: f64,
    /// Pixels whose local standard deviation is below this are background.
    pub min_stddev: f64,
    /// Pixels brighter than this are never ink.
    pub max_ink_value: u8,
}

impl LocalParams {
    fn defaults(m: Method) -> Self {
        let k = match m {
            Method::Niblack => -0.2,
            Method::Sauvola => 0.3,
            Method::Wolf => 0.5,
        };
        LocalParams {
            window_mm: 5.0,
            k,
            r: 128.0,
            min_stddev: 8.0,
            max_ink_value: 230,
        }
    }
}

impl Default for LocalParams {
    fn default() -> Self {
        Self::defaults(Method::Sauvola)
    }
}

pub struct LocalThreshold {
    method: Method,
    p: LocalParams,
}

impl LocalThreshold {
    fn build(
        method: Method,
        name: &str,
        v: &serde_json::Value,
    ) -> Result<Box<dyn Binarizer>, ConfigError> {
        let mut base = serde_json::to_value(LocalParamsSer::from(LocalParams::defaults(method)))
            .map_err(|e| ConfigError::Params {
                stage: name.into(),
                message: e.to_string(),
            })?;
        if let (Some(b), Some(o)) = (base.as_object_mut(), v.as_object()) {
            for (k, val) in o {
                b.insert(k.clone(), val.clone());
            }
        }
        let p: LocalParams = parse_params(name, &base)?;
        if p.window_mm <= 0.0 {
            return Err(ConfigError::Params {
                stage: name.into(),
                message: "window_mm must be > 0".into(),
            });
        }
        Ok(Box::new(LocalThreshold { method, p }))
    }
    pub fn sauvola(v: &serde_json::Value) -> Result<Box<dyn Binarizer>, ConfigError> {
        Self::build(Method::Sauvola, "sauvola", v)
    }
    pub fn niblack(v: &serde_json::Value) -> Result<Box<dyn Binarizer>, ConfigError> {
        Self::build(Method::Niblack, "niblack", v)
    }
    pub fn wolf(v: &serde_json::Value) -> Result<Box<dyn Binarizer>, ConfigError> {
        Self::build(Method::Wolf, "wolf", v)
    }
}

/// Serializable mirror used to merge user params over method defaults.
#[derive(serde::Serialize)]
struct LocalParamsSer {
    window_mm: f32,
    k: f64,
    r: f64,
    min_stddev: f64,
    max_ink_value: u8,
}

impl From<LocalParams> for LocalParamsSer {
    fn from(p: LocalParams) -> Self {
        LocalParamsSer {
            window_mm: p.window_mm,
            k: p.k,
            r: p.r,
            min_stddev: p.min_stddev,
            max_ink_value: p.max_ink_value,
        }
    }
}

impl Stage for LocalThreshold {
    fn name(&self) -> &'static str {
        match self.method {
            Method::Niblack => "niblack",
            Method::Sauvola => "sauvola",
            Method::Wolf => "wolf",
        }
    }
}

/// Calls `f(y, means_and_stddevs)` for every row with local mean and stddev.
fn for_each_row_stats(
    gray: &GrayImage,
    radius: u32,
    cancel: &tiu_compressed_pdf_core::CancelToken,
    mut f: impl FnMut(u32, &[(f64, f64)]),
) -> Result<(), StageError> {
    let (w, h) = (gray.width() as usize, gray.height());
    let r = radius as i64;
    let mut col_s = vec![0u64; w];
    let mut col_q = vec![0u64; w];
    let add_row = |y: u32, sign: i64, s: &mut [u64], q: &mut [u64]| {
        for (x, &v) in gray.row(y).iter().enumerate() {
            let v = v as u64;
            if sign > 0 {
                s[x] += v;
                q[x] += v * v;
            } else {
                s[x] -= v;
                q[x] -= v * v;
            }
        }
    };
    // Initial window rows [0, r).
    for y in 0..(r.min(h as i64)) as u32 {
        add_row(y, 1, &mut col_s, &mut col_q);
    }
    let mut stats = vec![(0.0f64, 0.0f64); w];
    for y in 0..h as i64 {
        if y % 256 == 0 && cancel.is_cancelled() {
            return Err(StageError::Cancelled);
        }
        if y + r < h as i64 {
            add_row((y + r) as u32, 1, &mut col_s, &mut col_q);
        }
        if y - r > 0 {
            add_row((y - r - 1) as u32, -1, &mut col_s, &mut col_q);
        }
        let rows = ((y + r).min(h as i64 - 1) - (y - r).max(0) + 1) as u64;
        let (mut s, mut q) = (0u64, 0u64);
        for x in 0..(r.min(w as i64)) as usize {
            s += col_s[x];
            q += col_q[x];
        }
        for x in 0..w as i64 {
            if x + r < w as i64 {
                s += col_s[(x + r) as usize];
                q += col_q[(x + r) as usize];
            }
            if x - r > 0 {
                s -= col_s[(x - r - 1) as usize];
                q -= col_q[(x - r - 1) as usize];
            }
            let cols = ((x + r).min(w as i64 - 1) - (x - r).max(0) + 1) as u64;
            let n = (rows * cols) as f64;
            let mean = s as f64 / n;
            let var = (q as f64 / n - mean * mean).max(0.0);
            stats[x as usize] = (mean, var.sqrt());
        }
        f(y as u32, &stats);
    }
    Ok(())
}

impl Binarizer for LocalThreshold {
    fn binarize(&self, gray: &GrayImage, ctx: &mut StageCtx) -> Result<Bitmap, StageError> {
        let radius = (ctx.dpi.mm_to_px(self.p.window_mm) / 2).max(1);
        let p = &self.p;
        // Wolf needs global min gray and max local stddev first.
        let (min_gray, max_s) = if self.method == Method::Wolf {
            let mut mn = 255u8;
            for y in 0..gray.height() {
                mn = mn.min(gray.row(y).iter().copied().min().unwrap_or(255));
            }
            let mut ms = 0.0f64;
            for_each_row_stats(gray, radius, ctx.cancel, |_, st| {
                for &(_, s) in st {
                    if s > ms {
                        ms = s;
                    }
                }
            })?;
            (mn as f64, ms.max(1.0))
        } else {
            (0.0, 1.0)
        };
        let mut out = Bitmap::new(gray.size());
        for_each_row_stats(gray, radius, ctx.cancel, |y, st| {
            let row = gray.row(y);
            for (x, &(m, s)) in st.iter().enumerate() {
                let v = row[x];
                if s < p.min_stddev || v > p.max_ink_value {
                    continue;
                }
                let t = match self.method {
                    Method::Niblack => m + p.k * s,
                    Method::Sauvola => m * (1.0 + p.k * (s / p.r - 1.0)),
                    Method::Wolf => {
                        (1.0 - p.k) * m + p.k * min_gray + p.k * (s / max_s) * (m - min_gray)
                    }
                };
                if (v as f64) < t {
                    out.set(x as u32, y, true);
                }
            }
        })?;
        if ctx.debug.enabled() {
            ctx.debug.stats(
                self.name(),
                "params",
                serde_json::json!({ "radius_px": radius, "ink_pixels": out.count_ones() }),
            );
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiu_compressed_pdf_core::{CancelToken, Dpi, NoDebug, Size};

    fn run(b: &dyn Binarizer, g: &GrayImage) -> Bitmap {
        let mut d = NoDebug;
        let c = CancelToken::new();
        let mut ctx = StageCtx {
            dpi: Dpi::uniform(300.0),
            debug: &mut d,
            cancel: &c,
        };
        b.binarize(g, &mut ctx).unwrap()
    }

    /// Dark text on a strong left-to-right gradient: global Otsu fails,
    /// local methods must find exactly the text.
    #[test]
    fn handles_gradient_background() {
        let size = Size::new(400, 120);
        let mut g = GrayImage::new(size);
        let text = |x: u32, y: u32| y > 40 && y < 80 && x % 20 < 4;
        for y in 0..120 {
            for x in 0..400 {
                let bg = 120 + (x * 130 / 400) as u8;
                g.set_pixel(x, y, [if text(x, y) { bg - 90 } else { bg }]);
            }
        }
        let expected = Bitmap::from_fn(size, text);
        for f in [LocalThreshold::sauvola, LocalThreshold::wolf] {
            let b = f(&serde_json::Value::Null).unwrap();
            let m = run(b.as_ref(), &g);
            let wrong = (0..120)
                .flat_map(|y| (0..400).map(move |x| (x, y)))
                .filter(|&(x, y)| m.get(x, y) != expected.get(x, y))
                .count();
            assert!(wrong < 200, "{}: {wrong} wrong pixels", b.name());
        }
    }

    #[test]
    fn flat_page_has_no_ink() {
        let g = GrayImage::new_filled(Size::new(200, 200), 240);
        for f in [
            LocalThreshold::sauvola,
            LocalThreshold::niblack,
            LocalThreshold::wolf,
        ] {
            assert!(run(f(&serde_json::Value::Null).unwrap().as_ref(), &g).is_empty());
        }
    }

    #[test]
    fn params_override_defaults() {
        let b = LocalThreshold::niblack(&serde_json::json!({ "window_mm": 3.0 })).unwrap();
        assert_eq!(b.name(), "niblack");
        assert!(LocalThreshold::sauvola(&serde_json::json!({ "bogus": 1 })).is_err());
    }
}
