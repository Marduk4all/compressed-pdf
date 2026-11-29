# mrc – MRC PDF compressor (pure Rust)

Turns scanned pages (PNG, JPEG, TIFF incl. multi-page) into small PDFs using Mixed Raster Content: sharp 1-bit text mask, low-resolution foreground colors and background.

```bash
cargo build --release
target/release/mrc compress scan.png            # → scan-compressed.pdf
target/release/mrc compress -p smallest *.tif   # profiles: archive, standard, smallest, ultra, extreme
target/release/mrc dump-config standard > my.toml
target/release/mrc compress -c my.toml scan.jpg --debug-dir debug/
```

Status: milestone M1 (see `PLAN.md`). Docs: `ARCHITECTURE.md`, `docs/adr/`.

License: MIT OR Apache-2.0.
