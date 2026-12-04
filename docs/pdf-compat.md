# PDF viewer compatibility

Test files: `cargo run --release -p tiu-compressed-pdf-engine --example synth`, then `tiu-compressed-pdf compress out/synth/*`.

| Viewer | Engine | M1 result |
|--------|--------|-----------|
| macOS Preview / Quick Look | PDFKit | ok: masked foreground, stencils, fill background, CCITT G4 and JBIG2 masks |
| Chromium | pdfium | ok, incl. CCITT G4 and JBIG2 masks |
| Firefox | pdf.js | not yet checked |
| Okular / Evince (Linux) | poppler | not yet checked |
| Adobe Acrobat Reader | Adobe | not yet checked |

Known points:
- `/Interpolate true` is ignored by pdf.js (acceptable).
- JBIG2 masks need the default /Decode: with `/Decode [1 0]` PDFKit and pdfium
  paint the whole page. `tiu-compressed-pdf-eval` emulates filter output + /Decode, and
  `crates/tiu-compressed-pdf-eval/tests/mask_codecs.rs` catches such inversions.
