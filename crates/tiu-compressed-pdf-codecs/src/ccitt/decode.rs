use tiu_compressed_pdf_core::{Bitmap, Size, StageError};

use super::bits::BitReader;
use super::find_b1_b2;
use super::tables::{Code, ColorTables, tables};

fn err(m: &str) -> StageError {
    StageError::InvalidInput(format!("G4: {m}"))
}

fn read_code_in(r: &mut BitReader, t: &ColorTables) -> Result<u16, StageError> {
    let mut c = Code { bits: 0, len: 0 };
    while c.len < 13 {
        let b = r.bit().ok_or_else(|| err("unexpected end of data"))?;
        c = Code {
            bits: (c.bits << 1) | b,
            len: c.len + 1,
        };
        if let Some(&run) = t.decode.get(&c) {
            return Ok(run);
        }
    }
    Err(err("invalid run-length code"))
}

fn read_run(r: &mut BitReader, t: &ColorTables) -> Result<u32, StageError> {
    let mut total = 0u32;
    loop {
        let run = read_code_in(r, t)? as u32;
        total += run;
        if run < 64 {
            return Ok(total);
        }
    }
}

enum Mode {
    Pass,
    Horizontal,
    Vertical(i64),
}

fn read_mode(r: &mut BitReader) -> Result<Mode, StageError> {
    // Count leading zeros (max 6 for valid mode codes), then decide.
    let mut zeros = 0;
    loop {
        match r.bit().ok_or_else(|| err("unexpected end of data"))? {
            1 => break,
            _ => zeros += 1,
        }
        if zeros > 6 {
            return Err(err("invalid mode code (EOL inside data?)"));
        }
    }
    let mut next = || r.bit().ok_or_else(|| err("unexpected end of data"));
    Ok(match zeros {
        0 => Mode::Vertical(0),
        1 => {
            if next()? == 1 {
                Mode::Vertical(1)
            } else {
                Mode::Vertical(-1)
            }
        }
        2 => Mode::Horizontal,
        3 => Mode::Pass,
        4 => {
            if next()? == 1 {
                Mode::Vertical(2)
            } else {
                Mode::Vertical(-2)
            }
        }
        5 => {
            if next()? == 1 {
                Mode::Vertical(3)
            } else {
                Mode::Vertical(-3)
            }
        }
        _ => return Err(err("unsupported mode (extensions)")),
    })
}

/// Decodes CCITT G4 data into a bitmap (black → 1).
pub fn decode_g4(data: &[u8], size: Size) -> Result<Bitmap, StageError> {
    let t = tables();
    let w = size.width;
    let mut r = BitReader::new(data);
    let mut out = Bitmap::new(size);
    let mut refl: Vec<u32> = Vec::new();
    let mut cur: Vec<u32> = Vec::new();
    for y in 0..size.height {
        cur.clear();
        let mut a0: i64 = -1;
        let mut black = false;
        let mut ri = 0usize;
        while a0 < w as i64 {
            let (b1, b2) = find_b1_b2(&refl, &mut ri, a0, black, w);
            match read_mode(&mut r)? {
                Mode::Pass => a0 = b2 as i64,
                Mode::Vertical(d) => {
                    let a1 = b1 as i64 + d;
                    if a1 < 0 || a1 > w as i64 || a1 < a0 {
                        return Err(err("vertical mode out of range"));
                    }
                    if a1 < w as i64 {
                        cur.push(a1 as u32);
                    }
                    a0 = a1;
                    black = !black;
                    // a1 == w ends the line; keep the cursor consistent.
                    if a1 == w as i64 {
                        break;
                    }
                }
                Mode::Horizontal => {
                    let (c1, c2) = if black {
                        (&t.black, &t.white)
                    } else {
                        (&t.white, &t.black)
                    };
                    let r1 = read_run(&mut r, c1)?;
                    let r2 = read_run(&mut r, c2)?;
                    let a1 = a0.max(0) + r1 as i64;
                    let a2 = a1 + r2 as i64;
                    if a2 > w as i64 {
                        return Err(err("horizontal run exceeds line"));
                    }
                    for p in [a1, a2] {
                        if p < w as i64 {
                            cur.push(p as u32);
                        }
                    }
                    a0 = a2;
                }
            }
        }
        // Paint black spans [cur[2k], cur[2k+1]).
        for pair in cur.chunks(2) {
            let end = pair.get(1).copied().unwrap_or(w);
            for x in pair[0]..end {
                out.set(x, y, true);
            }
        }
        std::mem::swap(&mut refl, &mut cur);
    }
    Ok(out)
}
