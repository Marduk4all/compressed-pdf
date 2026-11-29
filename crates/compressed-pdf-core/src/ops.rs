//! Deterministic image operations shared by several stages.
//!
//! All arithmetic is integer so results are bit-identical on every platform.

use crate::bitmap::Bitmap;
use crate::geom::Size;
use crate::image::{Image8, PageImage};

/// Area-average downscale to `target` (must not exceed the source size).
/// Target pixel `x` averages source columns `[x*W/w, (x+1)*W/w)`.
pub fn downscale_area<const C: usize>(src: &Image8<C>, target: Size) -> Image8<C> {
    let (sw, sh) = (src.width() as u64, src.height() as u64);
    let (tw, th) = (
        target.width.min(src.width()).max(1),
        target.height.min(src.height()).max(1),
    );
    let mut out = Image8::<C>::new(Size::new(tw, th));
    let xs: Vec<(usize, usize)> = (0..tw as u64)
        .map(|x| {
            (
                (x * sw / tw as u64) as usize,
                ((x + 1) * sw / tw as u64) as usize,
            )
        })
        .collect();
    let mut acc = vec![0u32; tw as usize * C];
    for ty in 0..th as u64 {
        let y0 = (ty * sh / th as u64) as u32;
        let y1 = ((ty + 1) * sh / th as u64) as u32;
        acc.fill(0);
        for y in y0..y1 {
            let row = src.row(y);
            for (tx, &(x0, x1)) in xs.iter().enumerate() {
                for x in x0..x1 {
                    for c in 0..C {
                        acc[tx * C + c] += row[x * C + c] as u32;
                    }
                }
            }
        }
        let rows = y1 - y0;
        let dst = out.row_mut(ty as u32);
        for (tx, &(x0, x1)) in xs.iter().enumerate() {
            let n = rows * (x1 - x0) as u32;
            for c in 0..C {
                dst[tx * C + c] = ((acc[tx * C + c] + n / 2) / n) as u8;
            }
        }
    }
    out
}

/// Downscales either variant of [`PageImage`].
pub fn downscale_page(img: &PageImage, target: Size) -> PageImage {
    match img {
        PageImage::Gray(g) => PageImage::Gray(downscale_area(g, target)),
        PageImage::Rgb(c) => PageImage::Rgb(downscale_area(c, target)),
    }
}

/// Square dilation with radius `r` (window `2r+1`), separable.
pub fn dilate(mask: &Bitmap, r: u32) -> Bitmap {
    if r == 0 {
        return mask.clone();
    }
    let size = mask.size();
    let (w, h) = (size.width as i64, size.height as i64);
    let r = r as i64;
    // Horizontal pass via running count of set pixels.
    let mut tmp = Bitmap::new(size);
    for y in 0..size.height {
        let mut count = 0i64;
        for x in 0..r.min(w) {
            count += mask.get(x as u32, y) as i64;
        }
        for x in 0..w {
            if x + r < w {
                count += mask.get((x + r) as u32, y) as i64;
            }
            if x - r > 0 {
                count -= mask.get((x - r - 1) as u32, y) as i64;
            }
            if count > 0 {
                tmp.set(x as u32, y, true);
            }
        }
    }
    // Vertical pass.
    let mut out = Bitmap::new(size);
    for x in 0..size.width {
        let mut count = 0i64;
        for y in 0..r.min(h) {
            count += tmp.get(x, y as u32) as i64;
        }
        for y in 0..h {
            if y + r < h {
                count += tmp.get(x, (y + r) as u32) as i64;
            }
            if y - r > 0 {
                count -= tmp.get(x, (y - r - 1) as u32) as i64;
            }
            if count > 0 {
                out.set(x, y as u32, true);
            }
        }
    }
    out
}

/// Push-pull hole filling: pixels where `known` is 0 are replaced by a smooth
/// interpolation of known pixels (weighted image pyramid). O(n).
/// If no pixel is known the image is filled with white.
pub fn push_pull_fill<const C: usize>(img: &Image8<C>, known: &Bitmap) -> Image8<C> {
    let size = img.size();
    // Level 0: values (scaled by 256 for precision) and weights 0/1.
    let mut levels: Vec<(Size, Vec<u32>, Vec<u32>)> = Vec::new();
    let mut val = vec![0u32; size.area() as usize * C];
    let mut wgt = vec![0u32; size.area() as usize];
    for y in 0..size.height {
        let row = img.row(y);
        for x in 0..size.width {
            if known.get(x, y) {
                let i = (y * size.width + x) as usize;
                wgt[i] = 1;
                for c in 0..C {
                    val[i * C + c] = (row[x as usize * C + c] as u32) << 8;
                }
            }
        }
    }
    levels.push((size, val, wgt));
    // Push: average known values in 2x2 blocks until 1x1.
    loop {
        let (s, v, w) = levels.last().map(|l| (l.0, &l.1, &l.2)).expect("non-empty");
        if s.width == 1 && s.height == 1 {
            break;
        }
        let ns = Size::new(s.width.div_ceil(2), s.height.div_ceil(2));
        let mut nv = vec![0u32; ns.area() as usize * C];
        let mut nw = vec![0u32; ns.area() as usize];
        for y in 0..ns.height {
            for x in 0..ns.width {
                let mut sum = [0u64; C];
                let mut ws = 0u64;
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (sx, sy) = (2 * x + dx, 2 * y + dy);
                    if sx < s.width && sy < s.height {
                        let i = (sy * s.width + sx) as usize;
                        let wi = w[i] as u64;
                        ws += wi;
                        for c in 0..C {
                            sum[c] += v[i * C + c] as u64 * wi;
                        }
                    }
                }
                let i = (y * ns.width + x) as usize;
                for c in 0..C {
                    nv[i * C + c] = (sum[c] + ws / 2).checked_div(ws).unwrap_or(0) as u32;
                }
                if ws > 0 {
                    // Cap weights so a coarse level never dominates fine data.
                    nw[i] = ws.min(4) as u32;
                }
            }
        }
        levels.push((ns, nv, nw));
    }
    // Top level without any weight: fill white.
    if let Some(top) = levels.last_mut()
        && top.2[0] == 0
    {
        top.1.iter_mut().for_each(|v| *v = 255 << 8);
        top.2[0] = 1;
    }
    // Pull: fill unknown pixels from the bilinearly sampled coarser level.
    for li in (0..levels.len() - 1).rev() {
        let (lo, hi) = levels.split_at_mut(li + 1);
        let (cs, cv, _) = &hi[0];
        let (fs, fv, fw) = &mut lo[li];
        let fsz = *fs;
        for y in 0..fsz.height {
            for x in 0..fsz.width {
                let i = (y * fsz.width + x) as usize;
                if fw[i] >= 4 {
                    continue;
                }
                let s = sample_bilinear::<C>(cv, *cs, x, y);
                // Blend: weight w of 4 from fine data, rest from coarse.
                let w = fw[i];
                for c in 0..C {
                    fv[i * C + c] = (fv[i * C + c] * w + s[c] * (4 - w) + 2) / 4;
                }
                fw[i] = 4;
            }
        }
    }
    let (_, v0, _) = &levels[0];
    let mut out = Image8::<C>::new(size);
    for y in 0..size.height {
        let row = out.row_mut(y);
        for x in 0..size.width {
            let i = (y * size.width + x) as usize;
            for c in 0..C {
                row[x as usize * C + c] = if known.get(x, y) {
                    img.row(y)[x as usize * C + c]
                } else {
                    ((v0[i * C + c] + 128) >> 8).min(255) as u8
                };
            }
        }
    }
    out
}

/// Samples the coarse level at the position of fine pixel (x, y), bilinear,
/// fixed-point with 2 fractional bits per axis.
fn sample_bilinear<const C: usize>(v: &[u32], s: Size, x: u32, y: u32) -> [u32; C] {
    // Fine pixel centre in coarse coordinates: (x - 0.5) / 2, in quarters.
    let fx = (2 * x as i64 - 1).max(0); // quarters: (2x-1)/4 * 4
    let fy = (2 * y as i64 - 1).max(0);
    let (x0, y0) = ((fx / 4) as u32, (fy / 4) as u32);
    let (ax, ay) = ((fx % 4) as u32, (fy % 4) as u32);
    let x1 = (x0 + 1).min(s.width - 1);
    let y1 = (y0 + 1).min(s.height - 1);
    let x0 = x0.min(s.width - 1);
    let y0 = y0.min(s.height - 1);
    let at = |xx: u32, yy: u32, c: usize| v[(yy * s.width + xx) as usize * C + c];
    let mut out = [0u32; C];
    for (c, o) in out.iter_mut().enumerate() {
        let top = at(x0, y0, c) * (4 - ax) + at(x1, y0, c) * ax;
        let bot = at(x0, y1, c) * (4 - ax) + at(x1, y1, c) * ax;
        *o = (top * (4 - ay) + bot * ay + 8) / 16;
    }
    out
}

/// Push-pull fill for either variant of [`PageImage`].
pub fn push_pull_page(img: &PageImage, known: &Bitmap) -> PageImage {
    match img {
        PageImage::Gray(g) => PageImage::Gray(push_pull_fill(g, known)),
        PageImage::Rgb(c) => PageImage::Rgb(push_pull_fill(c, known)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::GrayImage;

    #[test]
    fn downscale_averages() {
        let img =
            GrayImage::from_packed(Size::new(4, 2), &[0, 255, 100, 100, 0, 255, 100, 100]).unwrap();
        let d = downscale_area(&img, Size::new(2, 1));
        assert_eq!(d.row(0), &[128, 100]);
    }

    #[test]
    fn dilate_grows() {
        let mut m = Bitmap::new(Size::new(5, 5));
        m.set(2, 2, true);
        assert_eq!(dilate(&m, 1).count_ones(), 9);
    }

    #[test]
    fn push_pull_fills_from_known() {
        let img = GrayImage::new_filled(Size::new(8, 8), 200);
        let mut known = Bitmap::from_fn(Size::new(8, 8), |_, _| true);
        known.set(3, 3, false);
        let mut holed = img.clone();
        holed.set_pixel(3, 3, [0]);
        let out = push_pull_fill(&holed, &known);
        assert_eq!(out.pixel(3, 3), [200]);
    }
}
