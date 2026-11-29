//! MQ arithmetic coder (ITU-T T.88 Annex E; identical to JPEG 2000's).

/// (Qe, NMPS, NLPS, SWITCH) for the 47 probability states (Table E.1).
const QE: [(u32, u8, u8, bool); 47] = [
    (0x5601, 1, 1, true),
    (0x3401, 2, 6, false),
    (0x1801, 3, 9, false),
    (0x0AC1, 4, 12, false),
    (0x0521, 5, 29, false),
    (0x0221, 38, 33, false),
    (0x5601, 7, 6, true),
    (0x5401, 8, 14, false),
    (0x4801, 9, 14, false),
    (0x3801, 10, 14, false),
    (0x3001, 11, 17, false),
    (0x2401, 12, 18, false),
    (0x1C01, 13, 20, false),
    (0x1601, 29, 21, false),
    (0x5601, 15, 14, true),
    (0x5401, 16, 14, false),
    (0x5101, 17, 15, false),
    (0x4801, 18, 16, false),
    (0x3801, 19, 17, false),
    (0x3401, 20, 18, false),
    (0x3001, 21, 19, false),
    (0x2801, 22, 19, false),
    (0x2401, 23, 20, false),
    (0x2201, 24, 21, false),
    (0x1C01, 25, 22, false),
    (0x1801, 26, 23, false),
    (0x1601, 27, 24, false),
    (0x1401, 28, 25, false),
    (0x1201, 29, 26, false),
    (0x1101, 30, 27, false),
    (0x0AC1, 31, 28, false),
    (0x09C1, 32, 29, false),
    (0x08A1, 33, 30, false),
    (0x0521, 34, 31, false),
    (0x0441, 35, 32, false),
    (0x02A1, 36, 33, false),
    (0x0221, 37, 34, false),
    (0x0141, 38, 35, false),
    (0x0111, 39, 36, false),
    (0x0085, 40, 37, false),
    (0x0049, 41, 38, false),
    (0x0025, 42, 39, false),
    (0x0015, 43, 40, false),
    (0x0009, 44, 41, false),
    (0x0005, 45, 42, false),
    (0x0001, 45, 43, false),
    (0x5601, 46, 46, false),
];

/// Adaptive context: state index and MPS value.
#[derive(Clone, Copy, Default)]
pub struct Cx {
    i: u8,
    mps: u8,
}

pub struct Encoder {
    a: u32,
    c: u32,
    ct: u32,
    /// buf[0] is a dummy byte before the real output (BPST - 1).
    buf: Vec<u8>,
}

impl Default for Encoder {
    fn default() -> Self {
        Encoder {
            a: 0x8000,
            c: 0,
            ct: 12,
            buf: vec![0],
        }
    }
}

impl Encoder {
    fn byte_out(&mut self) {
        let last = self.buf.len() - 1;
        if self.buf[last] == 0xFF {
            self.buf.push((self.c >> 20) as u8);
            self.c &= 0xFFFFF;
            self.ct = 7;
        } else if self.c < 0x800_0000 {
            self.buf.push((self.c >> 19) as u8);
            self.c &= 0x7FFFF;
            self.ct = 8;
        } else {
            self.buf[last] = self.buf[last].wrapping_add(1);
            if self.buf[last] == 0xFF {
                self.c &= 0x7FF_FFFF;
                self.buf.push((self.c >> 20) as u8);
                self.c &= 0xFFFFF;
                self.ct = 7;
            } else {
                self.buf.push((self.c >> 19) as u8);
                self.c &= 0x7FFFF;
                self.ct = 8;
            }
        }
    }

    fn renorm(&mut self) {
        loop {
            self.a <<= 1;
            self.c <<= 1;
            self.ct -= 1;
            if self.ct == 0 {
                self.byte_out();
            }
            if self.a & 0x8000 != 0 {
                break;
            }
        }
    }

    #[inline]
    pub fn encode(&mut self, cx: &mut Cx, d: u8) {
        let (qe, nmps, nlps, switch) = QE[cx.i as usize];
        self.a -= qe;
        if d == cx.mps {
            if self.a & 0x8000 == 0 {
                if self.a < qe {
                    self.a = qe;
                } else {
                    self.c += qe;
                }
                cx.i = nmps;
                self.renorm();
            } else {
                self.c += qe;
            }
        } else {
            if self.a < qe {
                self.c += qe;
            } else {
                self.a = qe;
            }
            if switch {
                cx.mps ^= 1;
            }
            cx.i = nlps;
            self.renorm();
        }
    }

    /// FLUSH (E.2.9) plus the 0xFF 0xAC end marker used by JBIG2 encoders.
    pub fn finish(mut self) -> Vec<u8> {
        let temp = self.c + self.a;
        self.c |= 0xFFFF;
        if self.c >= temp {
            self.c -= 0x8000;
        }
        self.c <<= self.ct;
        self.byte_out();
        self.c <<= self.ct;
        self.byte_out();
        let mut out = self.buf.split_off(1);
        if out.last() != Some(&0xFF) {
            out.push(0xFF);
        }
        out.push(0xAC);
        out
    }
}

/// Decoder (software convention of JPEG 2000 / OpenJPEG). Bytes past the
/// end read as 0xFF.
pub struct Decoder<'a> {
    data: &'a [u8],
    bp: usize,
    a: u32,
    c: u32,
    ct: u32,
}

impl<'a> Decoder<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        let mut d = Decoder {
            data,
            bp: 0,
            a: 0x8000,
            c: 0,
            ct: 0,
        };
        d.c = (d.byte(0) as u32) << 16;
        d.byte_in();
        d.c <<= 7;
        d.ct -= 7;
        d.a = 0x8000;
        d
    }

    fn byte(&self, i: usize) -> u8 {
        self.data.get(i).copied().unwrap_or(0xFF)
    }

    fn byte_in(&mut self) {
        if self.byte(self.bp) == 0xFF {
            if self.byte(self.bp + 1) > 0x8F {
                self.c += 0xFF00;
                self.ct = 8;
            } else {
                self.bp += 1;
                self.c += (self.byte(self.bp) as u32) << 9;
                self.ct = 7;
            }
        } else {
            self.bp += 1;
            self.c += (self.byte(self.bp) as u32) << 8;
            self.ct = 8;
        }
    }

    fn renorm(&mut self) {
        loop {
            if self.ct == 0 {
                self.byte_in();
            }
            self.a <<= 1;
            self.c <<= 1;
            self.ct -= 1;
            if self.a >= 0x8000 {
                break;
            }
        }
    }

    #[inline]
    pub fn decode(&mut self, cx: &mut Cx) -> u8 {
        let (qe, nmps, nlps, switch) = QE[cx.i as usize];
        self.a -= qe;
        let d;
        if (self.c >> 16) < qe {
            // LPS exchange
            if self.a < qe {
                self.a = qe;
                d = cx.mps;
                cx.i = nmps;
            } else {
                self.a = qe;
                d = 1 - cx.mps;
                if switch {
                    cx.mps ^= 1;
                }
                cx.i = nlps;
            }
            self.renorm();
        } else {
            self.c -= qe << 16;
            if self.a & 0x8000 == 0 {
                // MPS exchange
                if self.a < qe {
                    d = 1 - cx.mps;
                    if switch {
                        cx.mps ^= 1;
                    }
                    cx.i = nlps;
                } else {
                    d = cx.mps;
                    cx.i = nmps;
                }
                self.renorm();
            } else {
                d = cx.mps;
            }
        }
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_random_bits_and_contexts() {
        let mut st = 0x1234_5678_9abc_def1u64;
        let mut next = || {
            st ^= st << 13;
            st ^= st >> 7;
            st ^= st << 17;
            st
        };
        // Skewed bits in 4 contexts.
        let data: Vec<(usize, u8)> = (0..200_000)
            .map(|_| {
                let r = next();
                let cx = (r % 4) as usize;
                let p = [2, 30, 50, 97][cx];
                (cx, ((r >> 8) % 100 < p) as u8)
            })
            .collect();
        let mut enc = Encoder::default();
        let mut cxs = [Cx::default(); 4];
        for &(c, d) in &data {
            enc.encode(&mut cxs[c], d);
        }
        let bytes = enc.finish();
        let mut dec = Decoder::new(&bytes);
        let mut cxs = [Cx::default(); 4];
        for (i, &(c, d)) in data.iter().enumerate() {
            assert_eq!(dec.decode(&mut cxs[c]), d, "bit {i}");
        }
        assert!(bytes.len() < 200_000 / 8, "no compression: {}", bytes.len());
    }
}
