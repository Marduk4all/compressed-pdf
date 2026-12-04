//! Connected components (8-connected) via runs + union-find, with features.

use tiu_compressed_pdf_core::page::{
    Component, ComponentClass, ComponentFeatures, ComponentSet, Run,
};
use tiu_compressed_pdf_core::stage::*;
use tiu_compressed_pdf_core::{Bitmap, ConfigError, GrayImage, PageImage, Rect, StageError};

/// Extractor `runs`.
pub struct RunComponents;
crate::stage_name!(RunComponents, "runs");

impl RunComponents {
    pub fn factory(_: &serde_json::Value) -> Result<Box<dyn ComponentExtractor>, ConfigError> {
        Ok(Box::new(RunComponents))
    }
}

fn find(parent: &mut [u32], mut i: u32) -> u32 {
    while parent[i as usize] != i {
        let p = parent[i as usize];
        parent[i as usize] = parent[p as usize];
        i = p;
    }
    i
}

fn union(parent: &mut [u32], a: u32, b: u32) {
    let (ra, rb) = (find(parent, a), find(parent, b));
    // Smaller index becomes root: deterministic, keeps first-seen order.
    if ra < rb {
        parent[rb as usize] = ra;
    } else if rb < ra {
        parent[ra as usize] = rb;
    }
}

/// Extracts runs of each row.
fn row_runs(bin: &Bitmap, y: u32, out: &mut Vec<Run>) {
    let w = bin.width();
    let row = bin.row_words(y);
    let mut x = 0u32;
    let mut start: Option<u32> = None;
    for &byte in row {
        if x >= w {
            break;
        }
        if start.is_none() && byte == 0 {
            x += 8;
            continue;
        }
        if start.is_some() && byte == 0xFF && x + 8 <= w {
            x += 8;
            continue;
        }
        for bit in 0..8 {
            if x >= w {
                break;
            }
            let on = (byte >> (7 - bit)) & 1 == 1;
            match (on, start) {
                (true, None) => start = Some(x),
                (false, Some(s)) => {
                    out.push(Run {
                        y,
                        x0: s,
                        x1: x,
                        label: 0,
                    });
                    start = None;
                }
                _ => {}
            }
            x += 1;
        }
    }
    if let Some(s) = start {
        out.push(Run {
            y,
            x0: s,
            x1: w,
            label: 0,
        });
    }
}

/// Labels all runs. Returns runs (label = compact component index, in order
/// of first appearance) and per-run boundary edge counts.
pub fn label_runs(bin: &Bitmap) -> (Vec<Run>, Vec<u32>, u32) {
    let mut runs = Vec::new();
    let mut row_start = Vec::with_capacity(bin.height() as usize + 1);
    for y in 0..bin.height() {
        row_start.push(runs.len());
        row_runs(bin, y, &mut runs);
    }
    row_start.push(runs.len());
    let mut parent: Vec<u32> = (0..runs.len() as u32).collect();
    // Covered pixels above/below (4-connected overlap) for perimeter.
    let mut cover = vec![0u32; runs.len() * 2];
    for y in 1..bin.height() as usize {
        let (prev, cur) = (
            row_start[y - 1]..row_start[y],
            row_start[y]..row_start[y + 1],
        );
        let mut j = prev.start;
        for i in cur.clone() {
            let r = runs[i];
            // Skip previous runs ending left of the 8-neighbourhood.
            while j < prev.end && runs[j].x1 < r.x0 {
                j += 1;
            }
            let mut k = j;
            while k < prev.end && runs[k].x0 <= r.x1 {
                union(&mut parent, i as u32, k as u32);
                let ov = r.x1.min(runs[k].x1).saturating_sub(r.x0.max(runs[k].x0));
                cover[i * 2] += ov;
                cover[k * 2 + 1] += ov;
                k += 1;
            }
        }
    }
    let mut compact = vec![u32::MAX; runs.len()];
    let mut n = 0u32;
    for (i, run) in runs.iter_mut().enumerate() {
        let root = find(&mut parent, i as u32) as usize;
        if compact[root] == u32::MAX {
            compact[root] = n;
            n += 1;
        }
        run.label = compact[root];
    }
    let edges = runs
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let len = r.x1 - r.x0;
            2 + (len - cover[i * 2].min(len)) + (len - cover[i * 2 + 1].min(len))
        })
        .collect();
    (runs, edges, n)
}

#[derive(Clone, Copy, Default)]
struct Acc {
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    area: u64,
    edges: u64,
    sum: [u64; 3],
    sq: u64,
    luma: u64,
}

/// Mean luminance of the paper (non-ink) pixels in a 2-pixel frame just
/// outside `r`. Ink of neighbouring glyphs is ignored so tightly set text
/// keeps its contrast. Returns `None` if the frame is all ink.
fn frame_luma(g: &GrayImage, bin: &Bitmap, r: Rect) -> Option<f32> {
    let (w, h) = (g.width() as i64, g.height() as i64);
    let (mut s, mut n) = (0u64, 0u64);
    let mut add = |x: i64, y: i64| {
        if x >= 0 && y >= 0 && x < w && y < h && !bin.get(x as u32, y as u32) {
            s += g.row(y as u32)[x as usize] as u64;
            n += 1;
        }
    };
    for d in 1..=2i64 {
        let (x0, y0) = (r.x as i64 - d, r.y as i64 - d);
        let (x1, y1) = (
            r.x as i64 + r.width as i64 - 1 + d,
            r.y as i64 + r.height as i64 - 1 + d,
        );
        for x in x0..=x1 {
            add(x, y0);
            add(x, y1);
        }
        for y in y0 + 1..y1 {
            add(x0, y);
            add(x1, y);
        }
    }
    (n > 0).then(|| s as f32 / n as f32)
}

impl ComponentExtractor for RunComponents {
    fn extract(
        &self,
        bin: &Bitmap,
        img: &PageImage,
        ctx: &mut StageCtx,
    ) -> Result<ComponentSet, StageError> {
        let (runs, edges, n) = label_runs(bin);
        ctx.check_cancel()?;
        let mut acc = vec![
            Acc {
                x0: u32::MAX,
                y0: u32::MAX,
                ..Acc::default()
            };
            n as usize
        ];
        let luma = img.luma();
        for (r, &e) in runs.iter().zip(&edges) {
            let a = &mut acc[r.label as usize];
            a.x0 = a.x0.min(r.x0);
            a.x1 = a.x1.max(r.x1);
            a.y0 = a.y0.min(r.y);
            a.y1 = a.y1.max(r.y + 1);
            a.area += (r.x1 - r.x0) as u64;
            a.edges += e as u64;
            let lrow = luma.row(r.y);
            for x in r.x0..r.x1 {
                let p = img.rgb_at(x, r.y);
                for c in 0..3 {
                    a.sum[c] += p[c] as u64;
                }
                let l = lrow[x as usize] as u64;
                a.luma += l;
                a.sq += l * l;
            }
        }
        let components = acc
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let bbox = Rect {
                    x: a.x0,
                    y: a.y0,
                    width: a.x1 - a.x0,
                    height: a.y1 - a.y0,
                };
                let area = a.area as f32;
                let mean_l = a.luma as f32 / area;
                let var = (a.sq as f32 / area - mean_l * mean_l).max(0.0);
                Component {
                    id: i as u32,
                    bbox,
                    area: a.area as u32,
                    features: ComponentFeatures {
                        fill_ratio: area / (bbox.width as f32 * bbox.height as f32),
                        aspect: bbox.width as f32 / bbox.height as f32,
                        stroke_width: 2.0 * area / a.edges.max(1) as f32,
                        mean_rgb: std::array::from_fn(|c| (a.sum[c] / a.area.max(1)) as u8),
                        color_stddev: var.sqrt(),
                        // All-ink frame (component enclosed by others): assume paper white.
                        contrast: frame_luma(&luma, bin, bbox).unwrap_or(255.0) - mean_l,
                        holes: 0,
                    },
                    class: ComponentClass::Text,
                }
            })
            .collect();
        Ok(ComponentSet { components, runs })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiu_compressed_pdf_core::Size;

    #[test]
    fn labels_8_connected() {
        // Two diagonal pixels are one component; a separate block is another.
        let b = Bitmap::from_fn(Size::new(10, 4), |x, y| {
            (x == 0 && y == 0) || (x == 1 && y == 1) || (x >= 6 && y >= 2)
        });
        let (runs, _, n) = label_runs(&b);
        assert_eq!(n, 2);
        assert_eq!(runs[0].label, runs[1].label);
        assert_ne!(runs[0].label, runs.last().unwrap().label);
    }

    #[test]
    fn u_shape_merges() {
        let b = Bitmap::from_fn(Size::new(5, 3), |x, y| x == 0 || x == 4 || y == 2);
        assert_eq!(label_runs(&b).2, 1);
    }

    #[test]
    fn stroke_width_of_bar() {
        // 100x6 bar: area 600, perimeter 212 → 2A/P ≈ 5.7.
        let b = Bitmap::from_fn(Size::new(120, 20), |x, y| {
            (10..110).contains(&x) && (5..11).contains(&y)
        });
        let img = PageImage::Gray(GrayImage::new_filled(Size::new(120, 20), 0));
        let mut d = tiu_compressed_pdf_core::NoDebug;
        let c = tiu_compressed_pdf_core::CancelToken::new();
        let mut ctx = StageCtx {
            dpi: tiu_compressed_pdf_core::Dpi::uniform(300.0),
            debug: &mut d,
            cancel: &c,
        };
        let set = RunComponents.extract(&b, &img, &mut ctx).unwrap();
        assert_eq!(set.components.len(), 1);
        let sw = set.components[0].features.stroke_width;
        assert!((5.0..6.5).contains(&sw), "{sw}");
    }
}
