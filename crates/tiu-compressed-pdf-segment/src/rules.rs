//! Rule-based component classifier (`rules`).
//!
//! All size thresholds are in millimetres and scaled with the page DPI.
//! Text and line art go into the mask; image parts, faint marks and
//! noise stay in the background. See ALGORITHMS.md for the rationale.

use serde::Deserialize;
use tiu_compressed_pdf_core::config::parse_params;
use tiu_compressed_pdf_core::page::{ComponentClass, ComponentSet, PageAnalysis, PageKind};
use tiu_compressed_pdf_core::stage::*;
use tiu_compressed_pdf_core::{Bitmap, ConfigError, PageImage, Rect, StageError};

#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RulesParams {
    /// Components smaller than this (mm²) are noise.
    pub noise_area_mm2: f32,
    /// Larger than this (mm, either side) cannot be a glyph.
    pub text_max_mm: f32,
    /// Max stroke width (mm) for text.
    pub text_max_stroke_mm: f32,
    /// Line art: longer than this (mm) …
    pub line_min_length_mm: f32,
    /// … and thinner than this (mm).
    pub line_max_stroke_mm: f32,
    /// Ink must be at least this much darker than its surroundings (luma).
    pub min_contrast: f32,
    /// Components above this luma stddev and `color_area_mm2` are image parts.
    pub max_color_stddev: f32,
    pub color_area_mm2: f32,
    /// Halftone detection tile size (mm) and the number of tiny components
    /// per tile above which the tile counts as image.
    pub halftone_tile_mm: f32,
    pub halftone_min_count: u32,
    pub halftone_max_area_mm2: f32,
    /// Image regions are grown by this (mm); glyphs inside are dropped.
    pub region_margin_mm: f32,
    /// Only image components at least this large (mm²) open an image region;
    /// small faint marks just stay in the background without affecting
    /// their neighbours.
    pub region_min_area_mm2: f32,
    /// Luma stddev below which an ink-free page is blank.
    pub blank_stddev: f32,
    /// Image-region share of the page above which it is photo-only.
    pub photo_fraction: f32,
}

impl Default for RulesParams {
    fn default() -> Self {
        RulesParams {
            noise_area_mm2: 0.02,
            text_max_mm: 25.0,
            text_max_stroke_mm: 2.0,
            line_min_length_mm: 15.0,
            line_max_stroke_mm: 0.8,
            min_contrast: 40.0,
            max_color_stddev: 70.0,
            color_area_mm2: 25.0,
            halftone_tile_mm: 4.0,
            halftone_min_count: 40,
            halftone_max_area_mm2: 0.05,
            region_margin_mm: 1.0,
            region_min_area_mm2: 25.0,
            blank_stddev: 3.0,
            photo_fraction: 0.85,
        }
    }
}

pub struct RulesClassifier {
    p: RulesParams,
}
crate::stage_name!(RulesClassifier, "rules");

impl RulesClassifier {
    pub fn factory(v: &serde_json::Value) -> Result<Box<dyn ComponentClassifier>, ConfigError> {
        Ok(Box::new(RulesClassifier {
            p: parse_params("rules", v)?,
        }))
    }
}

fn grow(r: Rect, m: u32, w: u32, h: u32) -> Rect {
    let x = r.x.saturating_sub(m);
    let y = r.y.saturating_sub(m);
    Rect {
        x,
        y,
        width: (r.x + r.width + m).min(w) - x,
        height: (r.y + r.height + m).min(h) - y,
    }
}

fn overlaps(a: &Rect, b: &Rect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

fn contains_center(r: &Rect, c: &Rect) -> bool {
    let (cx, cy) = (c.x + c.width / 2, c.y + c.height / 2);
    cx >= r.x && cx < r.x + r.width && cy >= r.y && cy < r.y + r.height
}

/// Merges overlapping rectangles until stable (deterministic order).
fn merge_rects(mut v: Vec<Rect>) -> Vec<Rect> {
    loop {
        let mut merged = false;
        let mut out: Vec<Rect> = Vec::with_capacity(v.len());
        for r in v {
            if let Some(o) = out.iter_mut().find(|o| overlaps(o, &r)) {
                let x0 = o.x.min(r.x);
                let y0 = o.y.min(r.y);
                let x1 = (o.x + o.width).max(r.x + r.width);
                let y1 = (o.y + o.height).max(r.y + r.height);
                *o = Rect {
                    x: x0,
                    y: y0,
                    width: x1 - x0,
                    height: y1 - y0,
                };
                merged = true;
            } else {
                out.push(r);
            }
        }
        v = out;
        if !merged {
            return v;
        }
    }
}

impl ComponentClassifier for RulesClassifier {
    fn classify(
        &self,
        bin: Bitmap,
        mut comps: ComponentSet,
        img: &PageImage,
        source_bilevel: bool,
        ctx: &mut StageCtx,
    ) -> Result<PageAnalysis, StageError> {
        let p = &self.p;
        let size = img.size();
        let dpi = ctx.dpi;
        let mm = |v: f32| v / 25.4 * dpi.mean();
        let mm2 = |v: f32| mm(1.0) * mm(1.0) * v;

        if source_bilevel {
            // Keep every pixel of a bilevel source: it is already the mask.
            return Ok(PageAnalysis {
                kind: PageKind::Bilevel,
                mask: bin,
                image_regions: Vec::new(),
                components: comps,
            });
        }
        drop(bin);

        // 1. Per-component rules.
        for c in comps.components.iter_mut() {
            let f = &c.features;
            let long = c.bbox.width.max(c.bbox.height) as f32;
            c.class = if (c.area as f32) < mm2(p.noise_area_mm2) {
                ComponentClass::Noise
            } else if f.contrast < p.min_contrast {
                ComponentClass::Image
            } else if long > mm(p.line_min_length_mm) && f.stroke_width < mm(p.line_max_stroke_mm) {
                ComponentClass::LineArt
            } else if long > mm(p.text_max_mm)
                || f.stroke_width > mm(p.text_max_stroke_mm)
                || (f.color_stddev > p.max_color_stddev && (c.area as f32) > mm2(p.color_area_mm2))
            {
                ComponentClass::Image
            } else {
                ComponentClass::Text
            };
        }

        // 2. Image regions: image components + halftone tiles.
        let margin = mm(p.region_margin_mm) as u32;
        let mut regions: Vec<Rect> = comps
            .components
            .iter()
            .filter(|c| {
                c.class == ComponentClass::Image
                    && (c.bbox.width as f32 * c.bbox.height as f32) >= mm2(p.region_min_area_mm2)
            })
            .map(|c| grow(c.bbox, margin, size.width, size.height))
            .collect();
        let tile = mm(p.halftone_tile_mm).max(8.0) as u32;
        let (tw, th) = (size.width.div_ceil(tile), size.height.div_ceil(tile));
        let mut counts = vec![0u32; (tw * th) as usize];
        let tiny = mm2(p.halftone_max_area_mm2);
        for c in &comps.components {
            if (c.area as f32) < tiny {
                let (cx, cy) = (c.bbox.x + c.bbox.width / 2, c.bbox.y + c.bbox.height / 2);
                counts[((cy / tile) * tw + cx / tile) as usize] += 1;
            }
        }
        for ty in 0..th {
            for tx in 0..tw {
                if counts[(ty * tw + tx) as usize] >= p.halftone_min_count {
                    regions.push(grow(
                        Rect {
                            x: tx * tile,
                            y: ty * tile,
                            width: tile,
                            height: tile,
                        },
                        1,
                        size.width,
                        size.height,
                    ));
                }
            }
        }
        let regions = merge_rects(regions);

        // 3. Glyphs inside image regions belong to the image.
        if !regions.is_empty() {
            for c in comps.components.iter_mut() {
                if matches!(c.class, ComponentClass::Text | ComponentClass::Noise)
                    && regions.iter().any(|r| contains_center(r, &c.bbox))
                {
                    c.class = ComponentClass::Image;
                }
            }
        }

        let mask = comps.render(size, |c| {
            matches!(c.class, ComponentClass::Text | ComponentClass::LineArt)
        });
        let ink = mask.count_ones();
        let region_area: u64 = regions
            .iter()
            .map(|r| r.width as u64 * r.height as u64)
            .sum();
        let kind = if ink == 0 && regions.is_empty() && luma_stddev(img) < p.blank_stddev as f64 {
            PageKind::Blank
        } else if region_area as f64 > size.area() as f64 * p.photo_fraction as f64 {
            PageKind::PhotoOnly
        } else {
            PageKind::Mixed
        };
        if ctx.debug.enabled() {
            let mut n = [0u32; 4];
            for c in &comps.components {
                n[c.class as usize] += 1;
            }
            ctx.debug.stats(
                "classifier",
                "rules",
                serde_json::json!({
                    "kind": kind, "text": n[0], "line_art": n[1], "image": n[2], "noise": n[3], "regions": regions.len(),
                    "image_samples": largest_images(&comps).into_iter().take(40)
                        .map(|c| serde_json::json!([c.bbox.x, c.bbox.y, c.bbox.width, c.bbox.height, c.area,
                            c.features.contrast as i32, c.features.stroke_width as i32, c.features.color_stddev as i32]))
                        .collect::<Vec<_>>(),
                }),
            );
        }
        Ok(PageAnalysis {
            kind,
            mask,
            image_regions: regions,
            components: comps,
        })
    }
}

fn luma_stddev(img: &PageImage) -> f64 {
    let l = img.luma();
    let n = l.size().area() as f64;
    let (mut s, mut q) = (0u64, 0u64);
    for y in 0..l.height() {
        for &v in l.row(y) {
            s += v as u64;
            q += v as u64 * v as u64;
        }
    }
    let m = s as f64 / n;
    (q as f64 / n - m * m).max(0.0).sqrt()
}

/// Image components sorted by area, largest first (debug output).
fn largest_images(comps: &ComponentSet) -> Vec<&tiu_compressed_pdf_core::page::Component> {
    let mut v: Vec<_> = comps
        .components
        .iter()
        .filter(|c| c.class == ComponentClass::Image)
        .collect();
    v.sort_by_key(|c| std::cmp::Reverse(c.area));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cc::RunComponents;
    use tiu_compressed_pdf_core::{CancelToken, Dpi, NoDebug, RgbImage, Size};

    /// Glyph-like bars stay in the mask; a large colorful photo block and a
    /// faint mark go to the background; neighbours of the faint mark survive.
    #[test]
    fn separates_text_from_photo() {
        let size = Size::new(600, 400);
        let mut img = RgbImage::new_filled(size, 245);
        let glyph = |x: u32, y: u32| (50..250).contains(&x) && (50..80).contains(&y) && x % 12 < 3;
        for y in 0..400 {
            for x in 0..600 {
                if glyph(x, y) {
                    img.set_pixel(x, y, [20, 20, 20]);
                } else if (320..580).contains(&x) && (150..380).contains(&y) {
                    img.set_pixel(x, y, [((x * 7) % 256) as u8, ((y * 5) % 256) as u8, 60]);
                } else if (260..264).contains(&x) && (60..70).contains(&y) {
                    img.set_pixel(x, y, [215, 215, 215]); // faint mark
                }
            }
        }
        let img = PageImage::Rgb(img);
        let luma = img.luma();
        let bin = Bitmap::from_fn(size, |x, y| luma.pixel(x, y)[0] < 230);
        let mut d = NoDebug;
        let c = CancelToken::new();
        let mut ctx = StageCtx {
            dpi: Dpi::uniform(300.0),
            debug: &mut d,
            cancel: &c,
        };
        let comps = RunComponents.extract(&bin, &img, &mut ctx).unwrap();
        let a = RulesClassifier {
            p: RulesParams::default(),
        }
        .classify(bin, comps, &img, false, &mut ctx)
        .unwrap();
        assert_eq!(a.kind, PageKind::Mixed);
        for y in 0..400 {
            for x in 0..600 {
                if glyph(x, y) {
                    assert!(a.mask.get(x, y), "glyph pixel {x},{y} missing");
                }
            }
        }
        assert!(!a.mask.get(450, 250), "photo must not be in the mask");
        assert!(!a.mask.get(261, 65), "faint mark must not be in the mask");
        assert!(!a.image_regions.is_empty());
    }
}
