use proptest::prelude::*;
use tiu_compressed_pdf_core::{Bitmap, Size};

use super::*;

/// Decodes with the independent hayro-jbig2 decoder (strict mode).
fn hayro_decode(data: &[u8]) -> Bitmap {
    struct Sink {
        out: Bitmap,
        x: u32,
        y: u32,
    }
    impl hayro_jbig2::Decoder for Sink {
        fn push_pixel(&mut self, black: bool) {
            if black {
                self.out.set(self.x, self.y, true);
            }
            self.x += 1;
        }
        fn push_pixel_chunk(&mut self, black: bool, n: u32) {
            for _ in 0..n * 8 {
                self.push_pixel(black);
            }
        }
        fn next_line(&mut self) {
            self.x = 0;
            self.y += 1;
        }
    }
    let settings = hayro_jbig2::DecodeSettings { strict: true };
    let page = hayro_jbig2::Page::new_embedded(data, None, &settings).expect("hayro parse");
    let mut s = Sink {
        out: Bitmap::new(Size::new(page.width(), page.height())),
        x: 0,
        y: 0,
    };
    page.decode(&mut s).expect("hayro decode");
    s.out
}

fn check(m: &Bitmap) {
    let enc = encode_generic(m);
    assert_eq!(
        &decode_generic(&enc, m.size()).unwrap(),
        m,
        "own decoder mismatch"
    );
    assert_eq!(&hayro_decode(&enc), m, "hayro decoder mismatch");
}

#[test]
fn edge_cases() {
    for (w, h) in [(1, 1), (3, 2), (8, 1), (9, 5), (64, 3), (65, 4), (300, 7)] {
        let s = Size::new(w, h);
        check(&Bitmap::new(s));
        check(&Bitmap::from_fn(s, |_, _| true));
        check(&Bitmap::from_fn(s, |x, y| (x + y) % 2 == 0));
        check(&Bitmap::from_fn(s, |x, _| x == w - 1));
        check(&Bitmap::from_fn(s, |_, y| y % 3 == 1));
    }
}

#[test]
fn text_like_blocks() {
    let s = Size::new(500, 300);
    check(&Bitmap::from_fn(s, |x, y| {
        let (cx, cy) = (x % 23, y % 31);
        (cy > 5 && cy < 25) && (cx < 3 || (cy % 9 < 2 && cx < 15) || (cx > 12 && cx < 15))
    }));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(150))]
    #[test]
    fn random_bitmaps(w in 1u32..200, h in 1u32..40, density in 0u32..100, seed: u64) {
        let mut st = seed | 1;
        let m = Bitmap::from_fn(Size::new(w, h), |_, _| {
            st ^= st << 13; st ^= st >> 7; st ^= st << 17;
            (st % 100) < density as u64
        });
        check(&m);
    }

    #[test]
    fn repeated_rows(w in 1u32..300, h in 2u32..30, seed: u64) {
        // Exercises TPGDON: many identical consecutive rows.
        let mut st = seed | 1;
        let rows: Vec<u64> = (0..h).map(|_| { st ^= st << 13; st ^= st >> 7; st ^= st << 17; st }).collect();
        let m = Bitmap::from_fn(Size::new(w, h), |x, y| (rows[(y / 4) as usize] >> (x % 64)) & 1 == 1);
        check(&m);
    }
}
