# ADR-0005: Explicit /Mask instead of /SMask

Status: accepted (M1)

## Decision
The foreground image references the full-resolution 1-bit mask via `/Mask` (explicit masking, PDF 1.3). Single-color ink and bilevel pages use `/ImageMask` stencils filled with `rg`. A flat paper background is drawn as a filled rectangle instead of an image.

## Reasons
`/Mask` may have a different resolution than the image and may use CCITT/JBIG2; `/SMask` is an 8-bit soft mask in the transparency model (slower, riskier in old viewers).
