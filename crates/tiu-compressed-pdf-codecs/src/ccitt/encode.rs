use tiu_compressed_pdf_core::Bitmap;

use super::bits::BitWriter;
use super::tables::{ColorTables, EOL, HORIZONTAL, PASS, VERTICAL, code, tables};
use super::{changing_elements, find_b1_b2};

fn put_run(bw: &mut BitWriter, t: &ColorTables, mut run: u32) {
    while run >= 2560 {
        bw.put(t.makeup[39]);
        run -= 2560;
    }
    if run >= 64 {
        bw.put(t.makeup[(run / 64 - 1) as usize]);
        run %= 64;
    }
    bw.put(t.term[run as usize]);
}

/// Encodes a bitmap (1 = ink = black) as CCITT G4 with EOFB.
pub fn encode_g4(mask: &Bitmap) -> Vec<u8> {
    let t = tables();
    let w = mask.width();
    let (pass, horiz) = (code(PASS), code(HORIZONTAL));
    let vert: [_; 7] = std::array::from_fn(|i| code(VERTICAL[i]));
    let mut bw = BitWriter::default();
    let mut refl: Vec<u32> = Vec::new();
    let mut cur: Vec<u32> = Vec::new();
    for y in 0..mask.height() {
        changing_elements(mask, y, &mut cur);
        let mut a0: i64 = -1;
        let mut black = false;
        let (mut ri, mut ci) = (0usize, 0usize);
        loop {
            while ci < cur.len() && cur[ci] as i64 <= a0 {
                ci += 1;
            }
            let a1 = cur.get(ci).copied().unwrap_or(w);
            let (b1, b2) = find_b1_b2(&refl, &mut ri, a0, black, w);
            if b2 < a1 {
                bw.put(pass);
                a0 = b2 as i64;
            } else {
                let d = a1 as i64 - b1 as i64;
                if d.abs() <= 3 {
                    bw.put(vert[(d + 3) as usize]);
                    a0 = a1 as i64;
                    black = !black;
                } else {
                    let a2 = cur.get(ci + 1).copied().unwrap_or(w);
                    let start = a0.max(0) as u32;
                    bw.put(horiz);
                    let (c1, c2) = if black {
                        (&t.black, &t.white)
                    } else {
                        (&t.white, &t.black)
                    };
                    put_run(&mut bw, c1, a1 - start);
                    put_run(&mut bw, c2, a2 - a1);
                    a0 = a2 as i64;
                }
            }
            if a0 >= w as i64 {
                break;
            }
        }
        std::mem::swap(&mut refl, &mut cur);
    }
    let eol = code(EOL);
    bw.put(eol);
    bw.put(eol);
    bw.finish()
}
