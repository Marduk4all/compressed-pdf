//! CCITT Group 4 (ITU-T T.6) encoder and decoder.
//!
//! Polarity: ink (bitmap 1) is coded as **black**. PDF decodes with
//! `/BlackIs1 false`, i.e. black → 0, and image masks paint 0, so the
//! default `/Decode [0 1]` paints ink (see ADR-0007).

mod bits;
mod decode;
mod encode;
pub mod tables;
#[cfg(test)]
mod tests;

pub use decode::decode_g4;
pub use encode::encode_g4;

use tiu_compressed_pdf_core::stage::*;
use tiu_compressed_pdf_core::{Bitmap, ConfigError, StageError};

/// Mask encoder `ccitt-g4`.
pub struct G4MaskEncoder;

impl G4MaskEncoder {
    pub fn factory(_: &serde_json::Value) -> Result<Box<dyn MaskEncoder>, ConfigError> {
        Ok(Box::new(G4MaskEncoder))
    }
}

impl Stage for G4MaskEncoder {
    fn name(&self) -> &'static str {
        "ccitt-g4"
    }
}

impl MaskEncoder for G4MaskEncoder {
    fn encode(&self, mask: &Bitmap, _: &mut StageCtx) -> Result<EncodedMask, StageError> {
        Ok(EncodedMask {
            data: encode_g4(mask),
            filter: MaskFilter::CcittG4 { black_is_1: false },
            size: mask.size(),
            one_is_ink: false,
        })
    }
}

/// Changing elements of a row: positions x where pixel(x) != pixel(x-1),
/// with an imaginary white pixel before the row. Element i changes to
/// black if i is even.
pub(crate) fn changing_elements(mask: &Bitmap, y: u32, out: &mut Vec<u32>) {
    out.clear();
    let w = mask.width();
    let row = mask.row_words(y);
    let mut prev = 0u8; // 0 = white
    let mut x = 0u32;
    for &byte in row {
        if x >= w {
            break;
        }
        // Fast skip of uniform bytes.
        let uniform = if prev == 0 { 0x00 } else { 0xFF };
        if byte == uniform && x + 8 <= w {
            x += 8;
            continue;
        }
        for bit in 0..8 {
            if x >= w {
                break;
            }
            let v = (byte >> (7 - bit)) & 1;
            if v != prev {
                out.push(x);
                prev = v;
            }
            x += 1;
        }
    }
}

/// Finds b1 and b2 on the reference line for position `a0` and color.
/// `ri` is a cursor into `refl` that only moves forward.
#[inline]
pub(crate) fn find_b1_b2(refl: &[u32], ri: &mut usize, a0: i64, black: bool, w: u32) -> (u32, u32) {
    while *ri < refl.len() && refl[*ri] as i64 <= a0 {
        *ri += 1;
    }
    // Element i has color black if i is even; b1 needs the opposite of `black`.
    let mut i = *ri;
    if i < refl.len() && i.is_multiple_of(2) == black {
        i += 1;
    }
    let b1 = refl.get(i).copied().unwrap_or(w);
    let b2 = refl.get(i + 1).copied().unwrap_or(w);
    (b1, b2)
}
