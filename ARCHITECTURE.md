# Architecture

See `PLAN.md` for the full plan and `docs/adr/` for decisions.

## Crates

```
mrc-cli ──┐
(mrc-gui) ┴─> mrc-engine ──> mrc-segment ─┐
                         ├─> mrc-codecs ──┼─> mrc-core
                         ├─> mrc-io ──────┤
                         └─> mrc-pdf ─────┘
```

| Crate | Responsibility |
|-------|----------------|
| `mrc-core` | `Image8`, `Bitmap`, page model (`PageInput`, `PageAnalysis`, `MrcPage`, `PageLayer`), stage traits (`stage.rs`), `Config`, `Registry`, `Pipeline::run_page`, deterministic ops (resample, dilate, push-pull). No I/O. |
| `mrc-segment` | Prefilter, binarizer, component extraction, classifier, foreground builder, inpainter. |
| `mrc-codecs` | Mask encoders (`auto` = smallest of `jbig2-generic`, `ccitt-g4`, `flate`) and image encoders (`jpeg`, `flate`); G4 and JBIG2 decoders for tests/input. |
| `mrc-io` | PNG/JPEG/TIFF readers and image-PDF reader (lopdf; DCT, Flate+predictors, CCITT G4) implementing `PageSource`. |
| `mrc-pdf` | Streaming PDF writer (object streams, xref stream). |
| `mrc-engine` | Registers all stages, built-in profiles (`profiles/*.toml`), `compress_file`, `compressed_path`, debug directory sink. |
| `mrc-cli` | `mrc compress`, `mrc dump-config`, `mrc list-stages`. |
| `mrc-eval` | Reconstruction of output pages, PSNR/SSIM (text vs. other blocks), `mrc-eval run / ab / check`. |

## Data flow of one page

1. `PageSource::page` → `PageInput` (image, dpi).
2. `Pipeline::normalize`: near-gray RGB → gray; resolution above `max_mask_dpi` reduced.
3. Prefilter → ink channel (luma/min) → `Binarizer` → `ComponentExtractor` → `ComponentClassifier` (→ `PageKind` + mask) → `MaskRefiner`s.
4. By `PageKind`: Blank (no layers), PhotoOnly (one JPEG), Bilevel (black stencil), Mixed:
   background = inpaint under dilated mask → downscale → flat? fill rectangle : JPEG;
   foreground = `ForegroundBuilder` → image with explicit mask, or color stencils.
5. `MrcPage { size_pt, layers }` → `PdfWriter::add_page`.

Pages run in parallel (rayon, chunks of `threads` pages), results are written in page order. A failing page is reported and skipped; a file fails only if no page succeeds. Output is written to `*.pdf.part` and renamed.

## Adding a stage variant

1. New file in the crate of that stage (e.g. `crates/mrc-segment/src/binarize/sauvola.rs`), implement the trait from `mrc-core/src/stage.rs`, own `Params` struct with defaults.
2. One line in that crate's `register()`.
3. Select it in a config: `[binarizer] name = "sauvola"`.

## Evaluating a change

```bash
mrc-eval run corpus/private -p standard -o results/base
mrc-eval run corpus/private -c my.toml -o results/new --save-images
mrc-eval ab results/base results/new
mrc-eval check results/base results/new   # exit 1 on regression
```

## Debugging

`mrc compress file.png --debug-dir out/debug` writes per page: binarized image, mask, background, foreground (PNG) and `*_stats.json`.
