//! Run-length and mode code tables from ITU-T T.4 (Tables 2, 3 and 4).
//!
//! Codes are written as bit strings so they can be compared with the
//! standard by eye. They are parsed once into (bits, length) pairs.

use std::collections::HashMap;
use std::sync::OnceLock;

/// Terminating codes for white runs 0..=63.
pub const WHITE_TERM: [&str; 64] = [
    "00110101", "000111", "0111", "1000", "1011", "1100", "1110", "1111", "10011", "10100",
    "00111", "01000", "001000", "000011", "110100", "110101", "101010", "101011", "0100111",
    "0001100", "0001000", "0010111", "0000011", "0000100", "0101000", "0101011", "0010011",
    "0100100", "0011000", "00000010", "00000011", "00011010", "00011011", "00010010", "00010011",
    "00010100", "00010101", "00010110", "00010111", "00101000", "00101001", "00101010", "00101011",
    "00101100", "00101101", "00000100", "00000101", "00001010", "00001011", "01010010", "01010011",
    "01010100", "01010101", "00100100", "00100101", "01011000", "01011001", "01011010", "01011011",
    "01001010", "01001011", "00110010", "00110011", "00110100",
];

/// Terminating codes for black runs 0..=63.
pub const BLACK_TERM: [&str; 64] = [
    "0000110111",
    "010",
    "11",
    "10",
    "011",
    "0011",
    "0010",
    "00011",
    "000101",
    "000100",
    "0000100",
    "0000101",
    "0000111",
    "00000100",
    "00000111",
    "000011000",
    "0000010111",
    "0000011000",
    "0000001000",
    "00001100111",
    "00001101000",
    "00001101100",
    "00000110111",
    "00000101000",
    "00000010111",
    "00000011000",
    "000011001010",
    "000011001011",
    "000011001100",
    "000011001101",
    "000001101000",
    "000001101001",
    "000001101010",
    "000001101011",
    "000011010010",
    "000011010011",
    "000011010100",
    "000011010101",
    "000011010110",
    "000011010111",
    "000001101100",
    "000001101101",
    "000011011010",
    "000011011011",
    "000001010100",
    "000001010101",
    "000001010110",
    "000001010111",
    "000001100100",
    "000001100101",
    "000001010010",
    "000001010011",
    "000000100100",
    "000000110111",
    "000000111000",
    "000000100111",
    "000000101000",
    "000001011000",
    "000001011001",
    "000000101011",
    "000000101100",
    "000001011010",
    "000001100110",
    "000001100111",
];

/// Make-up codes for white runs 64, 128, …, 1728.
pub const WHITE_MAKEUP: [&str; 27] = [
    "11011",
    "10010",
    "010111",
    "0110111",
    "00110110",
    "00110111",
    "01100100",
    "01100101",
    "01101000",
    "01100111",
    "011001100",
    "011001101",
    "011010010",
    "011010011",
    "011010100",
    "011010101",
    "011010110",
    "011010111",
    "011011000",
    "011011001",
    "011011010",
    "011011011",
    "010011000",
    "010011001",
    "010011010",
    "011000",
    "010011011",
];

/// Make-up codes for black runs 64, 128, …, 1728.
pub const BLACK_MAKEUP: [&str; 27] = [
    "0000001111",
    "000011001000",
    "000011001001",
    "000001011011",
    "000000110011",
    "000000110100",
    "000000110101",
    "0000001101100",
    "0000001101101",
    "0000001001010",
    "0000001001011",
    "0000001001100",
    "0000001001101",
    "0000001110010",
    "0000001110011",
    "0000001110100",
    "0000001110101",
    "0000001110110",
    "0000001110111",
    "0000001010010",
    "0000001010011",
    "0000001010100",
    "0000001010101",
    "0000001011010",
    "0000001011011",
    "0000001100100",
    "0000001100101",
];

/// Extended make-up codes 1792, 1856, …, 2560 (both colors).
pub const EXT_MAKEUP: [&str; 13] = [
    "00000001000",
    "00000001100",
    "00000001101",
    "000000010010",
    "000000010011",
    "000000010100",
    "000000010101",
    "000000010110",
    "000000010111",
    "000000011100",
    "000000011101",
    "000000011110",
    "000000011111",
];

/// Mode codes (T.4 Table 4).
pub const PASS: &str = "0001";
pub const HORIZONTAL: &str = "001";
/// Vertical modes for offsets -3..=3 (index = offset + 3).
pub const VERTICAL: [&str; 7] = ["0000010", "000010", "010", "1", "011", "000011", "0000011"];
pub const EOL: &str = "000000000001";

/// A code as (bits right-aligned, length).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Code {
    pub bits: u32,
    pub len: u8,
}

pub fn code(s: &str) -> Code {
    let bits = s
        .bytes()
        .fold(0u32, |acc, b| (acc << 1) | (b == b'1') as u32);
    Code {
        bits,
        len: s.len() as u8,
    }
}

/// Parsed tables for one color.
pub struct ColorTables {
    pub term: [Code; 64],
    /// Make-up codes for 64..=2560 in steps of 64 (index = run / 64 - 1).
    pub makeup: [Code; 40],
    /// Decoding: code → run length.
    pub decode: HashMap<Code, u16>,
}

pub struct Tables {
    pub white: ColorTables,
    pub black: ColorTables,
}

fn build(term: &[&str; 64], makeup: &[&str; 27]) -> ColorTables {
    let term_c: [Code; 64] = std::array::from_fn(|i| code(term[i]));
    let makeup_c: [Code; 40] = std::array::from_fn(|i| {
        if i < 27 {
            code(makeup[i])
        } else {
            code(EXT_MAKEUP[i - 27])
        }
    });
    let mut decode = HashMap::new();
    for (i, c) in term_c.iter().enumerate() {
        decode.insert(*c, i as u16);
    }
    for (i, c) in makeup_c.iter().enumerate() {
        decode.insert(*c, (i as u16 + 1) * 64);
    }
    ColorTables {
        term: term_c,
        makeup: makeup_c,
        decode,
    }
}

/// Shared immutable tables (built once).
pub fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| Tables {
        white: build(&WHITE_TERM, &WHITE_MAKEUP),
        black: build(&BLACK_TERM, &BLACK_MAKEUP),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prefix_free(codes: &[&str]) {
        for (i, a) in codes.iter().enumerate() {
            assert!(a.bytes().all(|b| b == b'0' || b == b'1'), "{a}");
            for (j, b) in codes.iter().enumerate() {
                if i != j {
                    assert!(!b.starts_with(a), "code {a} is a prefix of {b}");
                }
            }
        }
    }

    #[test]
    fn code_sets_are_prefix_free() {
        let mut w: Vec<&str> = WHITE_TERM
            .iter()
            .chain(&WHITE_MAKEUP)
            .chain(&EXT_MAKEUP)
            .copied()
            .collect();
        w.push(EOL);
        prefix_free(&w);
        let mut b: Vec<&str> = BLACK_TERM
            .iter()
            .chain(&BLACK_MAKEUP)
            .chain(&EXT_MAKEUP)
            .copied()
            .collect();
        b.push(EOL);
        prefix_free(&b);
        let mut m: Vec<&str> = VERTICAL.to_vec();
        m.extend([PASS, HORIZONTAL, EOL]);
        prefix_free(&m);
    }

    /// The white and black code sets (with EOL) are complete prefix codes
    /// except for the unused all-zero branch: Kraft sum must be just below 1.
    #[test]
    fn kraft_sums() {
        let kraft = |v: &[&str]| v.iter().map(|c| 0.5f64.powi(c.len() as i32)).sum::<f64>();
        let w: Vec<&str> = WHITE_TERM
            .iter()
            .chain(&WHITE_MAKEUP)
            .chain(&EXT_MAKEUP)
            .copied()
            .collect();
        let b: Vec<&str> = BLACK_TERM
            .iter()
            .chain(&BLACK_MAKEUP)
            .chain(&EXT_MAKEUP)
            .copied()
            .collect();
        let (kw, kb) = (kraft(&w), kraft(&b));
        assert!(kw <= 1.0 && kw > 0.99, "white kraft {kw}");
        assert!(kb <= 1.0 && kb > 0.99, "black kraft {kb}");
    }
}
