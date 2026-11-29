# ADR-0007: Bitmap polarity and layout

Status: accepted (M1)

Inside the program a `Bitmap` bit of **1 means ink** (foreground). Rows are MSB-first, padded to 8 bytes; padding is always zero.

Codecs translate polarity and report it in `EncodedMask::one_is_ink`; the PDF writer derives `/Decode`:
- Image masks paint where the decoded sample is 0 (spec default `/Decode [0 1]`).
- Flate mask (1 = ink) → `/Decode [1 0]`. Verified in macOS Preview (PDFKit) and Chromium (pdfium), M1.
- CCITT G4: ink encoded as black with `/BlackIs1 false` → decoded 0 → default Decode. Verified in PDFKit and pdfium; bitstream cross-checked against the independent `fax` crate decoder.
- JBIG2 (M5): 1 = black → `/Decode [1 0]`. To be verified in M5.
