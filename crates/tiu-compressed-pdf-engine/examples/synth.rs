#![allow(clippy::unwrap_used)]
//! Writes synthetic test pages into the given directory (default `out/synth`).
//! Usage: cargo run --release -p tiu-compressed-pdf-engine --example synth -- [dir]

use std::path::Path;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) as u32
    }
    fn range(&mut self, n: u32) -> u32 {
        self.next() % n
    }
}

const W: u32 = 2480;
const H: u32 = 3508;

fn put(img: &mut [u8], x: u32, y: u32, c: [u8; 3]) {
    if x < W && y < H {
        let i = ((y * W + x) * 3) as usize;
        img[i..i + 3].copy_from_slice(&c);
    }
}

fn rect(img: &mut [u8], x: u32, y: u32, w: u32, h: u32, c: [u8; 3]) {
    for yy in y..y + h {
        for xx in x..x + w {
            put(img, xx, yy, c);
        }
    }
}

/// Glyph-like blobs: random strokes in a cell.
fn text_line(img: &mut [u8], rng: &mut Rng, x0: u32, y: u32, len: u32, size: u32, c: [u8; 3]) {
    let mut x = x0;
    while x < x0 + len {
        let word = 2 + rng.range(8);
        for _ in 0..word {
            let gw = size * 6 / 10;
            let stroke = (size / 8).max(2);
            // vertical stem, top bar, bowl/bar variants
            rect(img, x, y, stroke, size, c);
            match rng.range(4) {
                0 => rect(img, x, y, gw, stroke, c),
                1 => rect(img, x, y + size / 2, gw, stroke, c),
                2 => {
                    rect(img, x + gw - stroke, y + size / 3, stroke, size * 2 / 3, c);
                    rect(img, x, y + size - stroke, gw, stroke, c)
                }
                _ => rect(img, x + gw / 2, y + size / 4, stroke, size * 3 / 4, c),
            }
            x += gw + stroke + 3;
        }
        x += size;
    }
}

fn paper(rng: &mut Rng) -> Vec<u8> {
    let mut img = vec![0u8; (W * H * 3) as usize];
    for y in 0..H {
        for x in 0..W {
            let shade = 248 - (y * 10 / H) as i32 - (x * 6 / W) as i32;
            let n = rng.range(5) as i32 - 2;
            let v = (shade + n).clamp(0, 255) as u8;
            put(
                &mut img,
                x,
                y,
                [v, v.saturating_sub(2), v.saturating_sub(8)],
            );
        }
    }
    img
}

fn photo(img: &mut [u8], x0: u32, y0: u32, w: u32, h: u32) {
    for y in 0..h {
        for x in 0..w {
            let r = (128.0 + 100.0 * ((x as f32) / 70.0).sin()) as u8;
            let g = (128.0 + 90.0 * ((y as f32) / 50.0).cos()) as u8;
            let b = (((x + y) * 255) / (w + h)) as u8;
            put(img, x0 + x, y0 + y, [r, g, b]);
        }
    }
}

fn save_png(path: &Path, data: &[u8], color: png::ColorType, depth: png::BitDepth) {
    let f = std::io::BufWriter::new(std::fs::File::create(path).expect("create"));
    let mut e = png::Encoder::new(f, W, H);
    e.set_color(color);
    e.set_depth(depth);
    e.set_pixel_dims(Some(png::PixelDimensions {
        xppu: 11811,
        yppu: 11811,
        unit: png::Unit::Meter,
    }));
    e.write_header()
        .expect("header")
        .write_image_data(data)
        .expect("data");
}

fn main() {
    let dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "out/synth".into());
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).expect("mkdir");
    let mut rng = Rng(42);

    // 1. Letter: dark text, blue signature-ish lines, red stamp, logo photo.
    let mut img = paper(&mut rng);
    photo(&mut img, 200, 200, 500, 300);
    for i in 0..45 {
        text_line(
            &mut img,
            &mut rng,
            200,
            700 + i * 60,
            2000,
            34,
            [20, 20, 25],
        );
    }
    text_line(&mut img, &mut rng, 200, 3500 - 400, 600, 50, [30, 40, 160]);
    for t in 0..10 {
        for a in 0..2000 {
            let ang = a as f32 / 2000.0 * std::f32::consts::TAU;
            let r = 150.0 + t as f32;
            put(
                &mut img,
                (1900.0 + r * ang.cos()) as u32,
                (3100.0 + r * ang.sin()) as u32,
                [200, 30, 30],
            );
        }
    }
    save_png(
        &dir.join("letter_color.png"),
        &img,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
    );

    // 2. Grayscale form.
    let gray: Vec<u8> = img
        .as_chunks::<3>()
        .0
        .iter()
        .map(|p| ((p[0] as u32 + p[1] as u32 + p[2] as u32) / 3) as u8)
        .collect();
    save_png(
        &dir.join("letter_gray.png"),
        &gray,
        png::ColorType::Grayscale,
        png::BitDepth::Eight,
    );

    // 3. Bilevel 1-bit page.
    let mut bits = vec![0xFFu8; (W.div_ceil(8) * H) as usize];
    let stride = W.div_ceil(8) as usize;
    for (i, p) in gray.as_chunks::<1>().0.iter().enumerate() {
        if p[0] < 128 {
            let (x, y) = (i % W as usize, i / W as usize);
            bits[y * stride + x / 8] &= !(0x80 >> (x % 8));
        }
    }
    save_png(
        &dir.join("bw.png"),
        &bits,
        png::ColorType::Grayscale,
        png::BitDepth::One,
    );

    // 4. Blank page, 5. photo-only page.
    let blank = paper(&mut rng);
    save_png(
        &dir.join("blank.png"),
        &blank,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
    );
    let mut ph = vec![0u8; (W * H * 3) as usize];
    photo(&mut ph, 0, 0, W, H);
    save_png(
        &dir.join("photo.png"),
        &ph,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
    );

    // 6. Multi-page TIFF (color + gray pages).
    let f = std::fs::File::create(dir.join("multipage.tif")).expect("create");
    let mut enc = tiff::encoder::TiffEncoder::new(f).expect("tiff");
    enc.write_image::<tiff::encoder::colortype::RGB8>(W, H, &img)
        .expect("p1");
    enc.write_image::<tiff::encoder::colortype::Gray8>(W, H, &gray)
        .expect("p2");
    println!("wrote test pages to {}", dir.display());
}
