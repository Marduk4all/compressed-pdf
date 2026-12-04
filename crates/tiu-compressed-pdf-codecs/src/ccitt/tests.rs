use proptest::prelude::*;
use tiu_compressed_pdf_core::{Bitmap, Size};

use super::*;

/// Decodes with the independent `fax` crate and returns the bitmap.
fn fax_decode(data: &[u8], size: Size) -> Bitmap {
    let mut out = Bitmap::new(size);
    let mut y = 0;
    fax::decoder::decode_g4(
        data.iter().copied(),
        size.width,
        Some(size.height),
        |line| {
            for (x, c) in fax::decoder::pels(line, size.width).enumerate() {
                if c == fax::Color::Black {
                    out.set(x as u32, y, true);
                }
            }
            y += 1;
        },
    )
    .expect("fax decode failed");
    assert_eq!(y, size.height, "fax decoded wrong number of lines");
    out
}

fn check(m: &Bitmap) {
    let enc = encode_g4(m);
    assert_eq!(
        &decode_g4(&enc, m.size()).unwrap(),
        m,
        "own decoder mismatch"
    );
    assert_eq!(&fax_decode(&enc, m.size()), m, "fax decoder mismatch");
}

#[test]
fn edge_cases() {
    for (w, h) in [
        (1, 1),
        (7, 3),
        (8, 1),
        (9, 2),
        (64, 2),
        (65, 5),
        (2600, 2),
        (6000, 3),
    ] {
        let s = Size::new(w, h);
        check(&Bitmap::new(s));
        check(&Bitmap::from_fn(s, |_, _| true));
        check(&Bitmap::from_fn(s, |x, y| (x + y) % 2 == 0));
        check(&Bitmap::from_fn(s, |x, _| x == w - 1));
        check(&Bitmap::from_fn(s, |x, _| x == 0));
        check(&Bitmap::from_fn(s, |x, y| x > w / 3 && y % 2 == 1));
    }
}

#[test]
fn long_runs_use_makeup_codes() {
    // Runs > 2560 need repeated extended make-up codes.
    let s = Size::new(9000, 4);
    check(&Bitmap::from_fn(s, |x, y| {
        (x > 100 && x < 5800) == (y % 2 == 0)
    }));
}

#[test]
fn text_like_blocks() {
    let s = Size::new(400, 300);
    check(&Bitmap::from_fn(s, |x, y| {
        let (cx, cy) = (x % 23, y % 31);
        (cy > 5 && cy < 25) && (cx < 3 || (cy % 9 < 2 && cx < 15) || (cx > 12 && cx < 15))
    }));
}

#[test]
fn every_possible_pixel_pairing() {
    // Two rows over all 2^10 patterns of width 10: exercises all modes.
    let s = Size::new(10, 2);
    for a in 0u32..1024 {
        for b in [
            0u32,
            0x3FF,
            0x155,
            0x2AA,
            a.rotate_left(3) & 0x3FF,
            !a & 0x3FF,
        ] {
            check(&Bitmap::from_fn(s, |x, y| {
                ((if y == 0 { a } else { b }) >> x) & 1 == 1
            }));
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(300))]
    #[test]
    fn random_bitmaps(w in 1u32..300, h in 1u32..40, density in 0u32..100, seed: u64) {
        let mut st = seed | 1;
        let m = Bitmap::from_fn(Size::new(w, h), |_, _| {
            st ^= st << 13; st ^= st >> 7; st ^= st << 17;
            (st % 100) < density as u64
        });
        check(&m);
    }

    #[test]
    fn random_runs(w in 1u32..5000, h in 1u32..6, seed: u64) {
        // Long horizontal runs with random boundaries.
        let mut st = seed | 1;
        let mut next = || { st ^= st << 13; st ^= st >> 7; st ^= st << 17; st };
        let cuts: Vec<u32> = (0..8).map(|_| (next() % w as u64) as u32).collect();
        let m = Bitmap::from_fn(Size::new(w, h), |x, y| cuts.iter().filter(|&&c| x >= c).count() % 2 == (y as usize % 2));
        check(&m);
    }

    #[test]
    fn decoder_never_panics(data in proptest::collection::vec(any::<u8>(), 0..200), w in 1u32..100, h in 1u32..20) {
        let _ = decode_g4(&data, Size::new(w, h));
    }
}
