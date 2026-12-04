# Architecture

See `PLAN.md` for the full plan and `docs/adr/` for decisions.

## Crates

```
compressed-pdf-cli ──┐
(compressed-pdf-gui) ┴─> compressed-pdf-engine ──> compressed-pdf-segment ─┐
                         ├─> compressed-pdf-codecs ──┼─> compressed-pdf-core
                         ├─> compressed-pdf-io ──────┤
                         └─> compressed-pdf-pdf ─────┘
```

| Crate | Responsibility |
|-------|----------------|
| `compressed-pdf-core` | `Image8`, `Bitmap`, page model (`PageInput`, `PageAnalysis`, `MrcPage`, `PageLayer`), stage traits (`stage.rs`), `Config`, `Registry`, `Pipeline::run_page`, deterministic ops (resample, dilate, push-pull). No I/O. |
| `compressed-pdf-segment` | Prefilter, binarizer, component extraction, classifier, foreground builder, inpainter. |
| `compressed-pdf-codecs` | Mask encoders (`auto` = smallest of `jbig2-generic`, `ccitt-g4`, `flate`) and image encoders (`jpeg`, `flate`); G4 and JBIG2 decoders for tests/input. |
| `compressed-pdf-io` | PNG/JPEG/TIFF readers and image-PDF reader (lopdf; DCT, Flate+predictors, CCITT G4) implementing `PageSource`. |
| `compressed-pdf-pdf` | Streaming PDF writer (object streams, xref stream). |
| `compressed-pdf-engine` | Registers all stages, built-in profiles (`profiles/*.toml`), `compress_file`, `compressed_path`, debug directory sink. |
| `compressed-pdf-cli` | `compressed-pdf compress`, `compressed-pdf dump-config`, `compressed-pdf list-stages`. |
| `compressed-pdf-gui` | eframe/egui window (red theme like Leveled/TIU Audio Ducker): drop zone + load files (rfd), profile choice, result list, cancel, settings dialog (profile + generic editor over the config JSON, validated by building the pipeline). Worker thread + mpsc channel. |
| `compressed-pdf-eval` | Reconstruction of output pages, PSNR/SSIM (text vs. other blocks), `compressed-pdf-eval run / ab / check`. |

## Data flow of one page

1. `PageSource::page` → `PageInput` (image, dpi).
2. `Pipeline::normalize`: near-gray RGB → gray; resolution above `max_mask_dpi` reduced.
3. Prefilter → ink channel (luma/min) → `Binarizer` → `ComponentExtractor` → `ComponentClassifier` (→ `PageKind` + mask) → `MaskRefiner`s.
4. By `PageKind`: Blank (no layers), PhotoOnly (one JPEG), Bilevel (black stencil), Mixed:
   background = inpaint under dilated mask → downscale → flat? fill rectangle : JPEG;
   foreground = `ForegroundBuilder` → image with explicit mask, or color stencils.
5. `MrcPage { size_pt, layers }` → `PdfWriter::add_page`.

PDFs with at least one page that is not a scan take another route (`compressed-pdf-engine/src/digital.rs`, ADR-0010): the object graph is rewritten, images are re-encoded where that pays off, scan pages are replaced by layers.

Pages run in parallel (rayon, chunks of `threads` pages), results are written in page order. A failing page is reported and skipped; a file fails only if no page succeeds. Output is written to `*.pdf.part` and renamed.

## Adding a stage variant

1. New file in the crate of that stage (e.g. `crates/compressed-pdf-segment/src/binarize/sauvola.rs`), implement the trait from `compressed-pdf-core/src/stage.rs`, own `Params` struct with defaults.
2. One line in that crate's `register()`.
3. Select it in a config: `[binarizer] name = "sauvola"`.

## Evaluating a change

```bash
compressed-pdf-eval run corpus/private -p standard -o results/base
compressed-pdf-eval run corpus/private -c my.toml -o results/new --save-images
compressed-pdf-eval ab results/base results/new
compressed-pdf-eval check results/base results/new   # exit 1 on regression
```

## Debugging

`compressed-pdf compress file.png --debug-dir out/debug` writes per page: binarized image, mask, background, foreground (PNG) and `*_stats.json`.
