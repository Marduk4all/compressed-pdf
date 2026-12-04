//! Generic region coding, template 0 with TPGDON (T.88 §6.2).

use tiu_compressed_pdf_core::{Bitmap, Size};

use super::mq::{Cx, Decoder, Encoder};

/// Default adaptive template pixels for template 0 (T.88 §6.2.5.3).
pub const AT: [(i8, i8); 4] = [(3, -1), (-3, -1), (2, -2), (-2, -2)];
/// TPGDON "SLTP" context for template 0.
const SLTP_CX: usize = 0x9B25;
const PAD: usize = 4;

/// Unpacks row `y` into `out[PAD..PAD + w]` (0/1), padding stays 0.
fn unpack(b: &Bitmap, y: u32, out: &mut [u8]) {
    let w = b.width() as usize;
    let row = b.row_bytes(y);
    for x in 0..w {
        out[PAD + x] = (row[x >> 3] >> (7 - (x & 7))) & 1;
    }
}

/// Template-0 context of pixel `x` (rows: r2 = y-2, r1 = y-1, r0 = y).
#[inline]
fn context(r2: &[u8], r1: &[u8], r0: &[u8], x: usize) -> usize {
    let i = x + PAD;
    (r0[i - 1] as usize)
        | (r0[i - 2] as usize) << 1
        | (r0[i - 3] as usize) << 2
        | (r0[i - 4] as usize) << 3
        | (r1[i + 3] as usize) << 4
        | (r1[i + 2] as usize) << 5
        | (r1[i + 1] as usize) << 6
        | (r1[i] as usize) << 7
        | (r1[i - 1] as usize) << 8
        | (r1[i - 2] as usize) << 9
        | (r1[i - 3] as usize) << 10
        | (r2[i + 2] as usize) << 11
        | (r2[i + 1] as usize) << 12
        | (r2[i] as usize) << 13
        | (r2[i - 1] as usize) << 14
        | (r2[i - 2] as usize) << 15
}

/// Arithmetic-codes `b` (1 = black) with template 0 and TPGDON.
pub fn encode(b: &Bitmap) -> Vec<u8> {
    let w = b.width() as usize;
    let mut cx = vec![Cx::default(); 1 << 16];
    let mut enc = Encoder::default();
    let mut r2 = vec![0u8; w + 2 * PAD];
    let mut r1 = vec![0u8; w + 2 * PAD];
    let mut r0 = vec![0u8; w + 2 * PAD];
    let mut ltp = 0u8;
    for y in 0..b.height() {
        unpack(b, y, &mut r0);
        let same = r0 == r1; // row -1 is all white
        let sltp = (same as u8) ^ ltp;
        enc.encode(&mut cx[SLTP_CX], sltp);
        ltp ^= sltp;
        if ltp == 0 {
            for x in 0..w {
                let c = context(&r2, &r1, &r0, x);
                enc.encode(&mut cx[c], r0[PAD + x]);
            }
        }
        // Rotate: r2 <- r1 <- r0.
        std::mem::swap(&mut r2, &mut r1);
        std::mem::swap(&mut r1, &mut r0);
    }
    enc.finish()
}

/// Inverse of [`encode`].
pub fn decode(data: &[u8], size: Size) -> Bitmap {
    let w = size.width as usize;
    let mut cx = vec![Cx::default(); 1 << 16];
    let mut dec = Decoder::new(data);
    let mut out = Bitmap::new(size);
    let mut r2 = vec![0u8; w + 2 * PAD];
    let mut r1 = vec![0u8; w + 2 * PAD];
    let mut r0 = vec![0u8; w + 2 * PAD];
    let mut ltp = 0u8;
    for y in 0..size.height {
        ltp ^= dec.decode(&mut cx[SLTP_CX]);
        if ltp == 1 {
            r0.copy_from_slice(&r1);
        } else {
            for x in 0..w {
                let c = context(&r2, &r1, &r0, x);
                r0[PAD + x] = dec.decode(&mut cx[c]);
            }
        }
        for x in 0..w {
            if r0[PAD + x] == 1 {
                out.set(x as u32, y, true);
            }
        }
        std::mem::swap(&mut r2, &mut r1);
        std::mem::swap(&mut r1, &mut r0);
        r0.fill(0);
    }
    out
}
