# Algorithms

Per stage: method, parameters (defaults), known weaknesses, ideas. All
lengths are in millimetres and converted with the page DPI. Measured numbers
refer to the private 9-page test letter (300 dpi) unless stated otherwise.

## Normalization (`tiu-compressed-pdf-core/src/pipeline.rs`)
- RGB pages whose channels differ by ≤ `gray_tolerance` (6) on ≥ 99.9 % of
  pixels are processed as gray.
- Above `max_mask_dpi` (400) the page is reduced by an integer factor.

## Binarization (`tiu-compressed-pdf-segment/src/binarize/`)
| name | method | defaults |
|---|---|---|
| `otsu` (default) | global Otsu; no ink if class means differ < `min_contrast` (40) | |
| `sauvola` | T = m·(1 + k·(s/R − 1)) | window 5 mm, k 0.3, R 128 |
| `niblack` | T = m + k·s | window 5 mm, k −0.2 |
| `wolf` | Wolf-Jolion | window 5 mm, k 0.5 |

Local methods skip pixels with local stddev < `min_stddev` (8) or brighter
than `max_ink_value` (230). Window statistics use sliding column sums
(O(1)/pixel, O(width) memory).

Finding: on clean office scans Sauvola makes strokes thinner and drops text
SSIM from 0.89 to 0.82 without saving bytes, so Otsu is the default.
Sauvola/Wolf remain the choice for shadows and gradients.
Idea: hybrid (Otsu threshold, local fallback in tiles whose histogram is
not bimodal).

## Connected components (`tiu-compressed-pdf-segment/src/cc.rs`, `runs`)
Row runs, 8-connected union-find over overlapping runs of adjacent rows,
labels compacted in first-seen order (deterministic). Features: bbox, area,
fill ratio, stroke width = 2·area/perimeter (perimeter from run edges not
covered above/below), mean RGB, luma stddev, contrast = mean luma of the
non-ink pixels in a 2-px frame around the bbox minus mean ink luma.

## Classification (`tiu-compressed-pdf-segment/src/rules.rs`, `rules`)
In order:
1. area < 0.02 mm² → Noise
2. contrast < 40 → Image (faint marks, show-through)
3. longer than 15 mm and stroke < 0.8 mm → LineArt
4. longer than 25 mm, stroke > 2 mm, or (luma stddev > 70 and area > 25 mm²) → Image
5. otherwise Text

Image components ≥ 25 mm² (bbox) open an image region (grown 1 mm); 4 mm
tiles with ≥ 40 tiny components are halftone regions. Glyphs whose centre
lies in a region become Image. Mask = Text + LineArt.

Pitfalls found during tuning: (a) frame contrast must ignore neighbouring
ink or tightly set text turns "faint"; (b) small Image components must not
open regions, otherwise one misclassified glyph swallows its neighbours;
(c) luma stddev of normal glyphs is 40–60 because of edge pixels, so the
color rule needs a high threshold and a large area.

Page kind: Blank (no ink, no regions, luma stddev < 3), PhotoOnly (regions
> 85 % of the page), Bilevel (1-bit source), else Mixed. Blank pages keep
their background.

## Foreground (`tiu-compressed-pdf-segment/src/foreground.rs`)
- `palette_stencil` (default): color per component = median of interior
  pixels (all 4 neighbours ink). Area-weighted histogram (16 levels) seeds up
  to `max_colors` centers ≥ `max_delta` (48, RGB distance) apart, then 3
  k-means rounds; only components within `max_delta` move a center, so ink
  of other colors cannot tint it. Components within `max_delta` of a center
  (< 0.3 mm²: 1.5 ×) → stencil of that color; others → residual low-res image
  with its own mask.
  Effect: foreground 110 KB → 14 KB on the test letter.
- `lowres_image`: ink colors bled into the surroundings (push-pull), then
  downscaled; used with the full mask.

## Background (`tiu-compressed-pdf-core/src/ops.rs`, `tiu-compressed-pdf-segment/src/inpaint.rs`)
Mask dilated by `hole_dilate_mm` (0.25; sweep 0.085→0.35 gave −13 % bg
bytes, flat beyond 0.25), push-pull pyramid fill, area-average downscale by
`background.scale`, JPEG. A flat background becomes a fill rectangle only if
there are no image regions and ≥ 99.8 % of pixels are within 4 levels.

## Mask codecs (`tiu-compressed-pdf-codecs`)
`auto` (default) encodes with JBIG2 generic, CCITT G4 and Flate and keeps
the smallest (ties: earlier candidate).
- `jbig2-generic`: T.88 generic region, template 0 with default AT pixels,
  TPGDON, MQ coder, embedded PDF stream (page info + immediate generic
  region). −22 % vs G4 on the test letter, ~+50 ms per page.
  Cross-checked against hayro-jbig2 (strict). PDF polarity: /JBIG2Decode
  outputs black as 0 → no /Decode.
- `ccitt-g4`: −36 % vs Flate on real scans.
- `flate`: wins only on perfectly repeated synthetic patterns.
Next step for the mask: lossless JBIG2 symbol coding (text region with
exact-match symbols only), expected another 30–50 %.

## JPEG
`jpeg-encoder` with optimized Huffman tables (valid; −20…45 % at low
quality). Decoding uses `jpeg-decoder`: zune-jpeg mis-decodes very short
optimized tables (test `crates/tiu-compressed-pdf-io/tests/jpeg_decode.rs`).

## Text layer of input PDFs (`tiu-compressed-pdf-io/src/pdf_text.rs`)
The page content is tokenized and reduced to `q`/`Q`/`cm` and text operators
(`BT…ET`, `Td TD Tm T* Tj TJ ' "`, text state, `Tf`). Images, paths,
colors, `gs` and marked content are dropped; every `Tr` becomes `3 Tr`
(invisible) and the layer starts with `3 Tr`; unbalanced `q`/`Q` are
repaired; a MediaBox origin is moved to (0, 0). Used fonts and all objects
they reference are copied (object numbers remapped once per document).
`pdf.text_layer = "keep"` drops `FontFile*` programs of fonts that have
ToUnicode or an Encoding (invisible text needs no glyph shapes).
Measured on the 9-page test PDF: text identical to the original (PDFKit
`page.string`), output 279 KB → 373 KB with the text layer
(`keep-fonts`: 547 KB). The remaining cost is mostly the per-glyph
positioning of the OCR software; rewriting it more compactly is an idea.

## Known weaknesses / next ideas
- Mask is ~60 % of the output → lossless JBIG2 symbol coding.
- Text SSIM is limited by flat stencil colors on antialiased edges; a
  2-level stencil (core + edge color) could help.
- No deskew / descreen yet.
