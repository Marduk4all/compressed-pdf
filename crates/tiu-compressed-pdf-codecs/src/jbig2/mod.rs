//! JBIG2 generic region coding (ITU-T T.88), lossless, in the embedded
//! stream format PDF's /JBIG2Decode expects (Annex D.3: segments without
//! file header; no end-of-page/end-of-file segments).
//!
//! Stream layout: page information segment (type 48) followed by one
//! immediate generic region segment (type 38) covering the whole page,
//! template 0 with TPGDON. Lossless; no symbol coding (see ALGORITHMS.md).
//!
//! Polarity: in the JBIG2 bitstream 1 = black = ink, but the PDF
//! /JBIG2Decode filter outputs black as 0 (DeviceGray convention). Image
//! masks paint 0, so the default /Decode is correct (`one_is_ink = false`).
//! Verified in PDFKit and pdfium; /Decode [1 0] painted the whole page.

pub mod generic;
pub mod mq;

use tiu_compressed_pdf_core::stage::*;
use tiu_compressed_pdf_core::{Bitmap, ConfigError, Size, StageError};

const SEG_PAGE_INFO: u8 = 48;
const SEG_IMMEDIATE_GENERIC: u8 = 38;

fn segment(out: &mut Vec<u8>, number: u32, kind: u8, data: &[u8]) {
    out.extend_from_slice(&number.to_be_bytes());
    out.push(kind); // page association field size: 1 byte
    out.push(0); // no referred-to segments
    out.push(1); // page 1
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(data);
}

/// Encodes a bitmap (1 = ink) as an embedded JBIG2 stream.
pub fn encode_generic(mask: &Bitmap) -> Vec<u8> {
    let (w, h) = (mask.width(), mask.height());
    let mut out = Vec::new();
    let mut page = Vec::with_capacity(19);
    page.extend_from_slice(&w.to_be_bytes());
    page.extend_from_slice(&h.to_be_bytes());
    page.extend_from_slice(&[0; 8]); // resolution unknown
    page.push(0); // flags: default pixel 0, combination OR
    page.extend_from_slice(&[0, 0]); // no striping
    segment(&mut out, 0, SEG_PAGE_INFO, &page);

    let mut region = Vec::new();
    region.extend_from_slice(&w.to_be_bytes());
    region.extend_from_slice(&h.to_be_bytes());
    region.extend_from_slice(&[0; 8]); // x, y
    region.push(0); // external combination operator OR
    region.push(0b0000_1000); // MMR 0, template 0, TPGDON 1
    for (x, y) in generic::AT {
        region.push(x as u8);
        region.push(y as u8);
    }
    region.extend_from_slice(&generic::encode(mask));
    segment(&mut out, 1, SEG_IMMEDIATE_GENERIC, &region);
    out
}

fn err(m: &str) -> StageError {
    StageError::InvalidInput(format!("JBIG2: {m}"))
}

/// Decodes streams produced by [`encode_generic`] (test decoder; reads the
/// first immediate generic region with template 0).
pub fn decode_generic(data: &[u8], size: Size) -> Result<Bitmap, StageError> {
    let mut p = 0usize;
    let rd = |p: usize, n: usize| data.get(p..p + n).ok_or_else(|| err("truncated"));
    while p < data.len() {
        let kind = rd(p + 4, 1)?[0] & 0x3F;
        let len = u32::from_be_bytes(rd(p + 7, 4)?.try_into().map_err(|_| err("length"))?) as usize;
        let body = rd(p + 11, len)?;
        if kind == SEG_IMMEDIATE_GENERIC {
            if body.len() < 26 || body[17] & 1 != 0 || (body[17] >> 1) & 3 != 0 || body[17] & 8 == 0
            {
                return Err(err("unsupported generic region flags"));
            }
            return Ok(generic::decode(&body[26..], size));
        }
        p += 11 + len;
    }
    Err(err("no generic region segment"))
}

/// Mask encoder `jbig2-generic`.
pub struct Jbig2MaskEncoder;

impl Jbig2MaskEncoder {
    pub fn factory(_: &serde_json::Value) -> Result<Box<dyn MaskEncoder>, ConfigError> {
        Ok(Box::new(Jbig2MaskEncoder))
    }
}

impl Stage for Jbig2MaskEncoder {
    fn name(&self) -> &'static str {
        "jbig2-generic"
    }
}

impl MaskEncoder for Jbig2MaskEncoder {
    fn encode(&self, mask: &Bitmap, ctx: &mut StageCtx) -> Result<EncodedMask, StageError> {
        ctx.check_cancel()?;
        Ok(EncodedMask {
            data: encode_generic(mask),
            filter: MaskFilter::Jbig2 { globals: None },
            size: mask.size(),
            one_is_ink: false,
        })
    }
}

#[cfg(test)]
mod tests;
