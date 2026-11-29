# PDF viewer compatibility

Test files: `cargo run --release -p mrc-engine --example synth`, then `mrc compress out/synth/*`.

| Viewer | Engine | M1 result |
|--------|--------|-----------|
| macOS Preview / Quick Look | PDFKit | ok: masked foreground, stencils, fill background, 2-page TIFF, CCITT G4 masks |
| Chromium | pdfium | ok, incl. CCITT G4 masks |
| Firefox | pdf.js | not yet checked |
| Okular / Evince (Linux) | poppler | not yet checked |
| Adobe Acrobat Reader | Adobe | not yet checked |

Known points: `/Interpolate true` is ignored by pdf.js (acceptable).
