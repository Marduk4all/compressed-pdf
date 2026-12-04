# ADR-0009: Carry over the text layer of input PDFs

Status: accepted

## Context
Scanned PDFs often contain an invisible OCR text layer. Dropping it made results non-searchable (only macOS Live Text could still select text).

## Decision
`tiu-compressed-pdf-io` extracts the text operators of each page and the fonts they use into a neutral `TextLayer` (`PdfValue` object graph, no PDF-library types in the core). The pipeline appends it as `PageLayer::Text`; the writer copies the objects (remapped, deduplicated per document) and draws the text last, forced invisible. No OCR of its own.

`pdf.text_layer`: `keep` (default, drop font programs where safe), `keep-fonts`, `drop`.

## Consequences
Results of OCR'd PDFs stay searchable and copyable in all viewers. Size cost on the test PDF: +94 KB (+34 %); with all font programs +268 KB.
