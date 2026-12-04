//! Foreground builders.

use serde::Deserialize;
use tiu_compressed_pdf_core::config::parse_params;
use tiu_compressed_pdf_core::page::PageAnalysis;
use tiu_compressed_pdf_core::stage::*;
use tiu_compressed_pdf_core::{ConfigError, PageImage, StageError, ops};

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LowResParams {
    /// Foreground resolution relative to the mask.
    pub scale: f32,
}

impl Default for LowResParams {
    fn default() -> Self {
        LowResParams { scale: 0.25 }
    }
}

/// Ink colors spread into the surrounding area ("bleed", so JPEG sees no
/// edges), then downscaled. Used with the full-resolution mask.
pub struct LowResImage {
    p: LowResParams,
}
crate::stage_name!(LowResImage, "lowres_image");

impl LowResImage {
    pub fn factory(v: &serde_json::Value) -> Result<Box<dyn ForegroundBuilder>, ConfigError> {
        let p: LowResParams = parse_params("lowres_image", v)?;
        if !(0.01..=1.0).contains(&p.scale) {
            return Err(ConfigError::Params {
                stage: "lowres_image".into(),
                message: "scale must be in 0.01–1".into(),
            });
        }
        Ok(Box::new(LowResImage { p }))
    }
}

impl ForegroundBuilder for LowResImage {
    fn build(
        &self,
        img: &PageImage,
        a: &PageAnalysis,
        _: &mut StageCtx,
    ) -> Result<Foreground, StageError> {
        let bled = ops::push_pull_page(img, &a.mask);
        Ok(Foreground::Image(ops::downscale_page(
            &bled,
            img.size().scaled(self.p.scale),
        )))
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PaletteParams {
    /// Max number of stencil colors.
    pub max_colors: usize,
    /// Max RGB distance between a component's color and its stencil color.
    pub max_delta: u32,
    /// Components smaller than this (mm²) may be 1.5 × `max_delta` away from
    /// their stencil color (their color estimate is unreliable).
    pub small_area_mm2: f32,
    /// Resolution of the residual color image relative to the mask.
    pub residual_scale: f32,
}

impl Default for PaletteParams {
    fn default() -> Self {
        PaletteParams {
            max_colors: 4,
            max_delta: 48,
            small_area_mm2: 0.3,
            residual_scale: 0.25,
        }
    }
}

/// Ink colors clustered into a few stencil colors; ink that fits none goes
/// into a low-resolution residual image. Uniform black text then costs only
/// its mask.
pub struct PaletteStencil {
    p: PaletteParams,
}
crate::stage_name!(PaletteStencil, "palette_stencil");

impl PaletteStencil {
    pub fn factory(v: &serde_json::Value) -> Result<Box<dyn ForegroundBuilder>, ConfigError> {
        let p: PaletteParams = parse_params("palette_stencil", v)?;
        if p.max_colors == 0 || !(0.01..=1.0).contains(&p.residual_scale) {
            return Err(ConfigError::Params {
                stage: "palette_stencil".into(),
                message: "max_colors ≥ 1, residual_scale in 0.01–1".into(),
            });
        }
        Ok(Box::new(PaletteStencil { p }))
    }
}

fn dist2(a: [u8; 3], b: [u8; 3]) -> u32 {
    (0..3)
        .map(|c| (a[c] as i32 - b[c] as i32).pow(2) as u32)
        .sum()
}

/// Median color of a component's interior pixels (pixels whose 4 neighbours
/// are ink); edge pixels mix with the paper. Falls back to all pixels.
fn component_color(
    img: &PageImage,
    mask: &tiu_compressed_pdf_core::Bitmap,
    runs: &[tiu_compressed_pdf_core::page::Run],
) -> [u8; 3] {
    let (w, h) = (mask.width(), mask.height());
    let inner = |x: u32, y: u32| {
        x > 0
            && y > 0
            && x + 1 < w
            && y + 1 < h
            && mask.get(x - 1, y)
            && mask.get(x + 1, y)
            && mask.get(x, y - 1)
            && mask.get(x, y + 1)
    };
    let mut hist = [[0u32; 256]; 3];
    let mut n = 0u32;
    for pass in 0..2 {
        for r in runs {
            for x in r.x0..r.x1 {
                if pass == 1 || inner(x, r.y) {
                    let p = img.rgb_at(x, r.y);
                    for c in 0..3 {
                        hist[c][p[c] as usize] += 1;
                    }
                    n += 1;
                }
            }
        }
        if n > 0 {
            break;
        }
    }
    std::array::from_fn(|c| {
        let mut acc = 0;
        for (v, &k) in hist[c].iter().enumerate() {
            acc += k;
            if acc * 2 >= n {
                return v as u8;
            }
        }
        0
    })
}

impl ForegroundBuilder for PaletteStencil {
    fn build(
        &self,
        img: &PageImage,
        a: &PageAnalysis,
        ctx: &mut StageCtx,
    ) -> Result<Foreground, StageError> {
        use tiu_compressed_pdf_core::page::ComponentClass;
        let comps = &a.components;
        let size = img.size();
        // No component information (e.g. extractor "none"): plain low-res image.
        if comps.components.is_empty() {
            let bled = ops::push_pull_page(img, &a.mask);
            return Ok(Foreground::Layers {
                stencils: Vec::new(),
                image: Some((
                    ops::downscale_page(&bled, size.scaled(self.p.residual_scale)),
                    a.mask.clone(),
                )),
            });
        }
        // Runs grouped by component (runs are row-ordered, so stable).
        let n = comps.components.len();
        let mut by_comp: Vec<Vec<tiu_compressed_pdf_core::page::Run>> = vec![Vec::new(); n];
        for r in &comps.runs {
            by_comp[r.label as usize].push(*r);
        }
        let ink = |c: &tiu_compressed_pdf_core::page::Component| {
            matches!(c.class, ComponentClass::Text | ComponentClass::LineArt)
        };
        let mut colors = vec![[0u8; 3]; n];
        let mut weight = vec![0u64; n];
        for c in comps.components.iter().filter(|c| ink(c)) {
            colors[c.id as usize] = component_color(img, &a.mask, &by_comp[c.id as usize]);
            weight[c.id as usize] = c.area as u64;
        }
        ctx.check_cancel()?;

        // Seeds: area-weighted histogram of colors quantized to 16 levels,
        // heaviest first; a bin becomes a center if far from existing ones.
        let mut bins: std::collections::BTreeMap<[u8; 3], u64> = std::collections::BTreeMap::new();
        for i in 0..n {
            if weight[i] > 0 {
                let q = colors[i].map(|v| (v / 16) * 16 + 8);
                *bins.entry(q).or_default() += weight[i];
            }
        }
        let mut order: Vec<([u8; 3], u64)> = bins.into_iter().collect();
        order.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(&y.0)));
        let md2 = self.p.max_delta * self.p.max_delta;
        let mut centers: Vec<[u8; 3]> = Vec::new();
        for (c, _) in &order {
            if centers.len() >= self.p.max_colors {
                break;
            }
            if centers.iter().all(|z| dist2(*z, *c) > md2) {
                centers.push(*c);
            }
        }
        // Three k-means refinements (area-weighted, integer). Only colors a
        // center can stand for move it: ink that ends up in the residual image
        // would otherwise pull the stencil color away from its own ink.
        let nearest = |cs: &[[u8; 3]], c: [u8; 3]| {
            (0..cs.len())
                .min_by_key(|&k| (dist2(cs[k], c), k))
                .unwrap_or(0)
        };
        for _ in 0..3 {
            let mut sum = vec![[0u64; 3]; centers.len()];
            let mut wsum = vec![0u64; centers.len()];
            for i in 0..n {
                if weight[i] > 0 {
                    let k = nearest(&centers, colors[i]);
                    if dist2(centers[k], colors[i]) <= md2 {
                        for ch in 0..3 {
                            sum[k][ch] += colors[i][ch] as u64 * weight[i];
                        }
                        wsum[k] += weight[i];
                    }
                }
            }
            for k in 0..centers.len() {
                if wsum[k] > 0 {
                    centers[k] =
                        std::array::from_fn(|ch| ((sum[k][ch] + wsum[k] / 2) / wsum[k]) as u8);
                }
            }
        }
        // Assign: fitting components → stencil k, others → residual. Tiny ones
        // get more slack, but never an unrelated color (specks in gray text).
        let small = (ctx.dpi.mean() / 25.4).powi(2) * self.p.small_area_mm2;
        let mut assign = vec![usize::MAX; n]; // MAX = not ink, centers.len() = residual
        for c in comps.components.iter().filter(|c| ink(c)) {
            let i = c.id as usize;
            let k = nearest(&centers, colors[i]);
            let limit = if (c.area as f32) < small {
                md2 * 9 / 4
            } else {
                md2
            };
            assign[i] = if centers.is_empty() || dist2(centers[k], colors[i]) > limit {
                centers.len()
            } else {
                k
            };
        }
        let mut stencils = Vec::new();
        for (k, &color) in centers.iter().enumerate() {
            let m = comps.render(size, |c| assign[c.id as usize] == k);
            if !m.is_empty() {
                stencils.push((m, color));
            }
        }
        let residual = comps.render(size, |c| assign[c.id as usize] == centers.len());
        let image = if residual.is_empty() {
            None
        } else {
            let bled = ops::push_pull_page(img, &residual);
            Some((
                ops::downscale_page(&bled, size.scaled(self.p.residual_scale)),
                residual,
            ))
        };
        if ctx.debug.enabled() {
            ctx.debug.stats(
                "foreground",
                "palette",
                serde_json::json!({
                    "centers": centers,
                    "residual_components": assign.iter().filter(|&&k| k == centers.len()).count(),
                }),
            );
        }
        Ok(Foreground::Layers { stencils, image })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiu_compressed_pdf_core::page::{ComponentClass, PageKind};
    use tiu_compressed_pdf_core::{Bitmap, CancelToken, Dpi, NoDebug, RgbImage, Size};

    const RED: [u8; 3] = [199, 68, 75];
    const ORANGE: [u8; 3] = [226, 117, 39];
    const GRAY: [u8; 3] = [109, 106, 111];

    #[test]
    fn unfitting_ink_neither_moves_nor_takes_a_stencil_color() {
        let size = Size::new(400, 400);
        // (x, y, side, color): four heavy colors fill all stencils.
        let mut blocks = Vec::new();
        for (row, color) in [RED, [28, 26, 29], [30, 57, 153], [17, 98, 112]]
            .into_iter()
            .enumerate()
        {
            for i in 0..4 {
                blocks.push((10 + i * 60, 10 + row as u32 * 60, 40, color));
            }
        }
        blocks.push((300, 10, 30, ORANGE)); // large, nearest to red, too far
        blocks.push((300, 100, 4, GRAY)); // tiny, far from every color
        blocks.push((300, 200, 4, [150, 68, 75])); // tiny, near enough to red
        let mut img = RgbImage::new_filled(size, 255);
        let mut mask = Bitmap::new(size);
        for &(x0, y0, side, color) in &blocks {
            for y in y0..y0 + side {
                for x in x0..x0 + side {
                    img.set_pixel(x, y, color);
                    mask.set(x, y, true);
                }
            }
        }
        let img = PageImage::Rgb(img);
        let mut debug = NoDebug;
        let cancel = CancelToken::new();
        let mut ctx = StageCtx {
            dpi: Dpi::uniform(300.0),
            debug: &mut debug,
            cancel: &cancel,
        };
        let mut components = crate::cc::RunComponents
            .extract(&mask, &img, &mut ctx)
            .unwrap();
        for c in &mut components.components {
            c.class = ComponentClass::Text;
        }
        let analysis = PageAnalysis {
            kind: PageKind::Mixed,
            mask,
            image_regions: Vec::new(),
            components,
        };
        let builder = PaletteStencil {
            p: PaletteParams::default(),
        };
        let Foreground::Layers { stencils, image } =
            builder.build(&img, &analysis, &mut ctx).unwrap()
        else {
            panic!("palette_stencil returns layers");
        };
        let (red, _) = stencils
            .iter()
            .find(|(_, color)| *color == RED)
            .expect("red stencil keeps the color of its ink");
        let (_, residual) = image.expect("residual layer");
        assert!(residual.get(310, 20), "orange keeps its own color");
        assert!(residual.get(301, 101), "gray speck keeps its own color");
        assert!(red.get(301, 201), "reddish speck joins red");
    }
}
