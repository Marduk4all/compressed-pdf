# TIU Compressed PDF

*TIU = “Tools I Use”.*

**Advanced smart MRC compression for scanned documents: PDFs 10–50× smaller, while text stays sharp and colors, stamps and photos are kept. Free, open source and offline.**

[![Release](https://img.shields.io/github/v/release/Marduk4all/tiu-compressed-pdf)](https://github.com/Marduk4all/tiu-compressed-pdf/releases/latest)
[![CI](https://github.com/Marduk4all/tiu-compressed-pdf/actions/workflows/ci.yml/badge.svg)](https://github.com/Marduk4all/tiu-compressed-pdf/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)
![Platforms](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey)

**English** · [Deutsch](README.de.md)

Scanned letters, invoices and forms quickly become several megabytes per page. The usual way to shrink them – lower the resolution and save as JPEG – makes text blurry long before the file is small. TIU Compressed PDF uses **Mixed Raster Content (MRC, ITU-T T.44)** instead: every page is analysed and split into layers.

- **Text layer:** a sharp 1-bit mask at full resolution, compressed **losslessly** with JBIG2 or CCITT G4.
- **Text colors:** black, blue ink, red stamps – kept as flat colors, no blurry edges.
- **Background:** paper, photos and logos with the text removed, at reduced resolution as JPEG.

The result looks like the scan, but is a fraction of the size. Your documents never leave your computer.

<p align="center">
  <img src="docs/images/comparison-en.png" alt="Comparison at the same file size of about 45 KB: original scan, the standard method (150 dpi JPEG quality 6, blurry text with block artifacts) and TIU Compressed PDF (sharp text, clean table, colored stamp)">
</p>

<p align="center">
  <img src="docs/images/gui-start-en.png" width="420" alt="TIU Compressed PDF desktop app: large drop zone, profile selection">
  <img src="docs/images/gui-result-en.png" width="420" alt="TIU Compressed PDF after compressing several files: sizes before and after and the compression factor per file">
</p>

<p align="center">
  <a href="https://github.com/Marduk4all/tiu-compressed-pdf/releases/latest"><b>⬇ Download the latest version</b></a> ·
  <a href="https://marduk4all.github.io/tiu-compressed-pdf/">Website</a> ·
  <a href="docs/GUIDE.md">User guide</a> ·
  <a href="#quick-start">Quick start</a>
</p>

---

## Results

| Document | Original | TIU Compressed PDF (`standard`) | Factor |
|---|---|---|---|
| Fictitious sample letter ([docs/sample](docs/sample/sample-scan.jpg)), A4, 300 dpi, color | 2.1 MB (JPEG) | 47 KB | 46× |
| Real 9-page scanned PDF (letters, forms) with OCR text layer, 300 dpi, color | 3.0 MB | 373 KB, still searchable | 8× |

At the **same file size** as TIU Compressed PDF, the standard method only manages 150 dpi with JPEG quality 6. The usual "150 dpi, JPEG 60" preset needs **134 KB** – almost three times as much – and the text is still softer. Measured with [`tiu-compressed-pdf-eval`](#for-developers): text SSIM 0.75 (standard) vs. 0.89 (TIU Compressed PDF).

## Use cases

- **Archives and records:** keep scanned letters, contracts and invoices small without losing readability.
- **E-mail and upload limits:** send multi-page scans that would otherwise be rejected (5–10 MB limits).
- **Document management systems:** smaller files, faster search and backups.
- **Phone and flatbed scans:** JPEG, PNG, TIFF (multi-page) or scanned PDFs in, one compact PDF out.

## Features

- **Smart segmentation:** text, lines and tables go to the sharp text layer; photos, logos and faint show-through stay in the background.
- **Lossless text:** JBIG2 generic region (arithmetic coding) or CCITT G4 – no symbol substitution, so digits can never be swapped.
- **Colors kept:** text colors are clustered into a few flat colors (e.g. black text, blue signature, red stamp).
- **Text layer kept:** if a scanned PDF already has a text layer (OCR), it is carried over invisibly – the result stays searchable and copyable.
- **Five profiles:** `archive`, `standard`, `smallest`, `ultra`, `extreme` – plus every parameter in the settings.
- **Batch:** drop many files or whole folders; each becomes `<name>-compressed.pdf` next to the original. Originals are never touched or overwritten.
- **Drag & drop onto the app icon** (Finder/Dock) or the window.
- **Deterministic and offline:** same input, same output, byte for byte. No account, no upload, no telemetry.
- **Pure Rust:** a single program per platform, no Ghostscript, no external tools.

## Profiles

| Profile | Sample letter | Use |
|---|---|---|
| `archive` | 61 KB | best image quality |
| `standard` (default) | 47 KB | balanced |
| `smallest` | 37 KB | stronger compression |
| `ultra` | 34 KB | sharp text, coarser images |
| `extreme` | 19 KB | smallest files, text slightly rougher (works at 150 dpi) |

## Quick start

1. [Download](https://github.com/Marduk4all/tiu-compressed-pdf/releases/latest) the archive for your system and unpack it. On macOS, move **TIU Compressed PDF.app** to Applications and allow it once, see [macOS: first start](#macos-first-start).
2. Drag PDFs, images or folders onto the window (or onto the app icon), or click **Load files …**.
3. Done: `letter.pdf` becomes `letter-compressed.pdf` in the same folder.

| Your computer | File name ends in |
|---|---|
| Mac (any model) | `-macos.tar.gz` |
| Windows 10/11 (Intel/AMD) | `-windows-x64.zip` |
| Windows 11 on ARM | `-windows-arm64.zip` |
| Linux desktop | `-linux-x64.tar.gz` |
| Linux server / Docker, command line only | `-linux-x64-cli-only.tar.gz` |

### macOS: first start

The apps are not notarized by Apple (no paid developer signature), so macOS blocks them the first time. Allow the app once, either way:

- **System Settings** (macOS 15 and later): open the app and close the warning with *Done*. Then go to *System Settings → Privacy & Security*, click *Open Anyway* next to the message about TIU Compressed PDF and confirm with your password or Touch ID. On macOS 14 and earlier: right-click the app → *Open* → *Open*.
- **Terminal:** remove the quarantine flag:

```bash
xattr -dr com.apple.quarantine "/Applications/TIU Compressed PDF.app"
xattr -d com.apple.quarantine ./tiu-compressed-pdf      # command-line tool, in the unpacked folder
```

### Command line

```bash
tiu-compressed-pdf compress scan.pdf                    # → scan-compressed.pdf
tiu-compressed-pdf compress -p ultra *.jpg              # stronger compression, many files
tiu-compressed-pdf compress letter.tif -o small.pdf     # choose the output file
tiu-compressed-pdf dump-config standard > my.toml       # all parameters as TOML
tiu-compressed-pdf compress -c my.toml scan.png --debug-dir debug/   # own settings + intermediate images
```

## How it works

1. **Load:** PNG, JPEG (incl. EXIF resolution), TIFF (multi-page), scanned PDFs (JPEG, Flate and CCITT G4 images).
2. **Binarize:** Otsu (default) or Sauvola/Niblack/Wolf for uneven lighting.
3. **Connected components:** every blob of ink is measured – size, stroke width, contrast, color.
4. **Classify:** text, line art, image or noise; halftone areas of printed photos are detected.
5. **Layers:** text mask (JBIG2/G4), text colors (flat stencils or a small color image), background with the text removed (push-pull inpainting) at 1/3 resolution as JPEG.
6. **PDF:** standard PDF 1.5 with object streams and cross-reference streams. Checked in macOS Preview and Chrome (pdfium); reports for other viewers are welcome.

Details, parameters and measurements: [ALGORITHMS.md](ALGORITHMS.md) · architecture: [ARCHITECTURE.md](ARCHITECTURE.md).

## FAQ

**Is this just lowering the resolution?** No. Lowering the resolution blurs text. TIU Compressed PDF keeps text at full resolution in a lossless layer and only reduces what the eye doesn't need sharp: paper and photos.

**Will numbers be changed, like with some JBIG2 scanners?** No. The text layer is lossless; there is no pattern matching that could replace a 6 with an 8.

**Is the result searchable?** Yes, if the input PDF already has a text layer (OCR from your scanner or scan software): it is carried over invisibly, so you can search and copy text in any PDF viewer. TIU Compressed PDF has no OCR of its own, so JPEG, PNG and TIFF inputs stay image-only.

**Which PDFs can be compressed?** Scanned PDFs, where each page is an image, shrink a lot. Digitally created PDFs keep their text, fonts and vector graphics; only images (reduced to the profile's resolution) and the way data is stored are optimized, so the gain is usually modest. In mixed documents the scan pages are rebuilt. Digitally signed or encrypted digital PDFs are left alone, as are files that would not get smaller. Scans that are already MRC-compressed are reported and skipped.

**macOS says the app can't be opened?** It is not notarized by Apple. Allow it once in System Settings → Privacy & Security → *Open Anyway*, or run `xattr -dr com.apple.quarantine "/Applications/TIU Compressed PDF.app"`. Details: [macOS: first start](#macos-first-start).

**Does it run offline?** Yes, completely. No account, no upload, no telemetry.

## For developers

```bash
cargo build --release
cargo test --workspace
cargo run --release -p tiu-compressed-pdf-eval -- run my-scans/ -p standard -o results/base   # size, PSNR, SSIM per page
cargo run --release -p tiu-compressed-pdf-eval -- ab results/base results/new                 # A/B report
```

See [CONTRIBUTING.md](CONTRIBUTING.md). Plan and design decisions (German): [PLAN.md](PLAN.md), [docs/adr](docs/adr/).

## License

TIU Compressed PDF is free software, dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), for personal and commercial use. Third-party licenses: [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt). This software is based in part on the work of the Independent JPEG Group.

More projects by the same author: [TIU Audio Leveler](https://marduk4all.github.io/tiu-audio-leveler/) · [TIU Audio Ducker](https://marduk4all.github.io/tiu-audio-ducker/) · [TIU Compressed JPG](https://marduk4all.github.io/tiu-compressed-jpg/)
