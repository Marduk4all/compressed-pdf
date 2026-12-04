# ADR-0010: Rewrite digitally created PDFs instead of rebuilding them

Status: accepted

## Context
The PDF reader took the largest image of every page for a scan. A digitally created letter with a logo came out as that logo, stretched over the page.

## Decision
A page counts as a scan only if its main image is drawn, covers at least 80 % of the visible page and no visible text follows it. If any page of a PDF fails this test, the document is rewritten:

- The object graph reachable from catalog and info dictionary is kept (`tiu-compressed-pdf-pdf::write_document`); nothing is rendered.
- Gray images that are (nearly) black and white become 1-bit; JPEGs are re-encoded with the photo encoder only if that saves at least 20 %, lossless photos only if it saves half. Transparency masks stay exact.
- Pictures shown at more than the profile's `photo.max_dpi` are scaled down, judged by their largest use on any page or form. Images that anything else also names (patterns, annotations) keep their size, as do black-and-white images and graphics with few colors.
- Flate streams are deflated again; XMP metadata stays unfiltered; PDF/A-1 files get no object streams.
- Scan pages without other visible content are rebuilt as MRC layers inside the document.
- Signed and encrypted documents are refused. If the result is not smaller, nothing is written.

PDFs consisting only of plain scans are processed as before. Plain means: upright, the image fills the page, no annotations, no bookmarks, no form fields. All other documents are rewritten as described.

## Consequences
No page of a mixed document is lost. Gains on text documents are small, as fonts dominate. Vector graphics painted over a full-page image without text do not make a page "digital" in an otherwise scan-only document.
