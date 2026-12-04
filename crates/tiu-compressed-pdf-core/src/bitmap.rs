//! 1-bit bitmaps.

use crate::geom::Size;

/// 1 bit per pixel, MSB first, rows padded to a multiple of 8 bytes.
///
/// Convention everywhere in the program: **1 = foreground (ink)**.
/// Codecs translate to their own polarity (see ADR-0007).
/// Padding bits are always zero.
#[derive(Clone, PartialEq, Eq)]
pub struct Bitmap {
    data: Vec<u8>,
    size: Size,
    stride: usize,
}

impl std::fmt::Debug for Bitmap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Bitmap({}x{})", self.size.width, self.size.height)
    }
}

impl Bitmap {
    /// All-zero bitmap.
    pub fn new(size: Size) -> Self {
        let stride = (size.width as usize).div_ceil(64) * 8;
        Bitmap {
            data: vec![0; stride * size.height as usize],
            size,
            stride,
        }
    }

    /// Builds a bitmap from a predicate.
    pub fn from_fn(size: Size, mut f: impl FnMut(u32, u32) -> bool) -> Self {
        let mut b = Bitmap::new(size);
        for y in 0..size.height {
            for x in 0..size.width {
                if f(x, y) {
                    b.set(x, y, true);
                }
            }
        }
        b
    }

    pub fn size(&self) -> Size {
        self.size
    }
    pub fn width(&self) -> u32 {
        self.size.width
    }
    pub fn height(&self) -> u32 {
        self.size.height
    }
    pub fn stride(&self) -> usize {
        self.stride
    }

    #[inline]
    pub fn get(&self, x: u32, y: u32) -> bool {
        let i = y as usize * self.stride + (x as usize >> 3);
        self.data[i] & (0x80 >> (x & 7)) != 0
    }

    #[inline]
    pub fn set(&mut self, x: u32, y: u32, v: bool) {
        let i = y as usize * self.stride + (x as usize >> 3);
        let m = 0x80 >> (x & 7);
        if v {
            self.data[i] |= m;
        } else {
            self.data[i] &= !m;
        }
    }

    /// Row bytes including padding up to `stride`.
    pub fn row_words(&self, y: u32) -> &[u8] {
        let s = y as usize * self.stride;
        &self.data[s..s + self.stride]
    }

    pub fn row_words_mut(&mut self, y: u32) -> &mut [u8] {
        let s = y as usize * self.stride;
        &mut self.data[s..s + self.stride]
    }

    /// Row bytes trimmed to `ceil(width / 8)` (PDF/PNG packing).
    pub fn row_bytes(&self, y: u32) -> &[u8] {
        let s = y as usize * self.stride;
        &self.data[s..s + (self.size.width as usize).div_ceil(8)]
    }

    /// Number of set pixels.
    pub fn count_ones(&self) -> u64 {
        self.data.iter().map(|b| b.count_ones() as u64).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.data.iter().all(|&b| b == 0)
    }

    /// Packed rows of `ceil(width / 8)` bytes, MSB first, as PDF expects.
    pub fn to_packed(&self) -> Vec<u8> {
        let mut out =
            Vec::with_capacity((self.size.width as usize).div_ceil(8) * self.size.height as usize);
        for y in 0..self.size.height {
            out.extend_from_slice(self.row_bytes(y));
        }
        out
    }

    /// Bitwise inverse (padding stays zero).
    pub fn inverted(&self) -> Bitmap {
        let mut b = self.clone();
        for v in b.data.iter_mut() {
            *v = !*v;
        }
        b.clear_padding();
        b
    }

    fn clear_padding(&mut self) {
        let w = self.size.width as usize;
        let full = w / 8;
        let rem = w % 8;
        for y in 0..self.size.height {
            let row = self.row_words_mut(y);
            let mut start = full;
            if rem != 0 {
                row[full] &= 0xFFu8 << (8 - rem);
                start += 1;
            }
            row[start..].fill(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_get_count_invert() {
        let mut b = Bitmap::new(Size::new(13, 3));
        b.set(0, 0, true);
        b.set(12, 2, true);
        assert!(b.get(0, 0) && b.get(12, 2) && !b.get(1, 0));
        assert_eq!(b.count_ones(), 2);
        let inv = b.inverted();
        assert_eq!(inv.count_ones(), 13 * 3 - 2);
        assert_eq!(b.row_bytes(0), &[0x80, 0x00]);
        assert_eq!(b.to_packed().len(), 6);
    }
}
