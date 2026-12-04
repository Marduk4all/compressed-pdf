//! Cross-check JPEG encoder output with an external decoder.
//! `jpegcheck write DIR` writes gradient.raw + opt/std JPEGs;
//! decode them externally to DIR/<name>.png, then `jpegcheck compare DIR`.
#![allow(clippy::unwrap_used)]
use jpeg_encoder::{ColorType, Encoder, SamplingFactor};

const W: u16 = 618;
const H: u16 = 884;

fn raw() -> Vec<u8> {
    (0..W as u32 * H as u32)
        .flat_map(|i| {
            let (x, y) = (i % W as u32, i / W as u32);
            [
                (x * 255 / W as u32) as u8,
                (y * 255 / H as u32) as u8,
                ((x ^ y) & 0xFF) as u8 / 4 + 100,
            ]
        })
        .collect()
}

fn psnr(a: &[u8], b: &[u8]) -> f64 {
    let se: f64 = a
        .iter()
        .zip(b)
        .map(|(x, y)| (*x as f64 - *y as f64).powi(2))
        .sum();
    10.0 * (255.0f64 * 255.0 / (se / a.len() as f64)).log10()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = std::path::Path::new(&args[2]);
    let rgb = raw();
    if args[1] == "write" {
        for opt in [false, true] {
            let mut out = Vec::new();
            let mut e = Encoder::new(&mut out, 40);
            e.set_sampling_factor(SamplingFactor::R_4_2_0);
            e.set_optimized_huffman_tables(opt);
            e.encode(&rgb, W, H, ColorType::Rgb).unwrap();
            std::fs::write(dir.join(if opt { "opt.jpg" } else { "std.jpg" }), &out).unwrap();
            println!("opt={opt}: {} bytes", out.len());
        }
    } else if args[1] == "crates" {
        for name in ["opt", "std"] {
            let data = std::fs::read(dir.join(format!("{name}.jpg"))).unwrap();
            let mut d = jpeg_decoder::Decoder::new(std::io::Cursor::new(&data));
            let px = d.decode().unwrap();
            println!("{name}: jpeg-decoder PSNR {:.1} dB", psnr(&px, &rgb));
            match tiu_compressed_pdf_io::decode_jpeg(&data).unwrap() {
                tiu_compressed_pdf_core::PageImage::Rgb(i) => println!(
                    "{name}: zune-jpeg PSNR {:.1} dB",
                    psnr(&i.to_packed(), &rgb)
                ),
                _ => println!("{name}: zune gray?"),
            }
        }
    } else {
        for name in ["opt", "std"] {
            let f = std::fs::File::open(dir.join(format!("{name}.png"))).unwrap();
            let mut d = png::Decoder::new(std::io::BufReader::new(f));
            d.set_transformations(png::Transformations::normalize_to_color8());
            let mut r = d.read_info().unwrap();
            let mut buf = vec![0; r.output_buffer_size().unwrap()];
            let info = r.next_frame(&mut buf).unwrap();
            let ch = info.color_type.samples();
            let px: Vec<u8> = buf
                .chunks(ch)
                .take(W as usize * H as usize)
                .flat_map(|p| [p[0], p[1], p[2]])
                .collect();
            println!("{name}: external decoder PSNR {:.1} dB", psnr(&px, &rgb));
        }
    }
}
