# Test corpus

`corpus/` is git-ignored except for this description. Put your own scans in
`corpus/private/<category>/` (letters, invoices, forms, photos, poor_scans,
bw, pdf_inputs). The category is the folder name in `tiu-compressed-pdf-eval` reports.

Synthetic pages: `cargo run --release -p tiu-compressed-pdf-engine --example synth -- corpus/synth`.

Typical loop:
```bash
target/release/tiu-compressed-pdf-eval run corpus/private -p standard -o corpus/results/base
# change code or config …
target/release/tiu-compressed-pdf-eval run corpus/private -p standard -o corpus/results/new
target/release/tiu-compressed-pdf-eval ab corpus/results/base corpus/results/new
```
