# ADR-0004: Own PDF writer, lopdf only for reading/tests

Update (M2): the image-PDF reader lives in `tiu-compressed-pdf-io` (next to the other input formats and their decoders), built on lopdf.

Status: accepted (M1)

## Decision
`tiu-compressed-pdf-pdf` contains a small streaming writer (~500 lines): image streams are written as soon as a page is added; catalog, page tree, page and info dictionaries go into object streams (max. 100 objects each); a cross-reference stream (`/W [1 4 2]`) closes the file (PDF 1.5). Option `pdf.object_streams = false` writes PDF 1.4 with a classic xref table.
`pdf-writer` was not chosen because it does not write object streams; `lopdf` keeps the whole document in memory.

## Determinism
No dates. `/ID` = first 16 bytes of SHA-256 over all bytes before the xref. Dictionaries keep insertion order. Reals are printed with at most 4 decimals.
