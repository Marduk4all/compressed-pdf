# Compressed PDF – User guide

[Deutsch](ANLEITUNG.md)

## Install

Download the archive for your system from the [releases page](https://github.com/Marduk4all/compressed-pdf/releases/latest) and unpack it.

- **macOS:** move **Compressed PDF.app** to Applications. The app is not notarized by Apple, so open it the first time with right-click → **Open** → **Open**.
- **Windows:** start `compressed-pdf-gui.exe`. If SmartScreen warns, choose **More info → Run anyway**.
- **Linux:** run `compressed-pdf-gui`, or `scripts/linux-desktop.sh` from the source to get a start-menu entry with icon.

The command line tool `compressed-pdf` is included in every archive.

## Desktop app

1. **Add files:** drag PDFs, images (JPEG, PNG, TIFF) or whole folders onto the large drop zone, onto the app icon (Finder, Dock), or click **Load files …**. Compression starts immediately.
2. **Result:** each file becomes `<name>-compressed.pdf` in the same folder. If that name exists, `-compressed-2.pdf` and so on is used; nothing is ever overwritten, and originals stay untouched.
3. **Status:** the list shows progress per page, then size before → after and the factor. The bar at the bottom shows the total. **Cancel** stops after the current page; no half-written files are left behind.
4. **Language:** EN / DE at the top right.

### Settings

- **Profile:** choose how strongly to compress:

| Profile | Use |
|---|---|
| `archive` | best image quality, larger files |
| `standard` | balanced (default) |
| `smallest` | stronger compression |
| `ultra` | text as sharp as `standard`, background and photos coarser |
| `extreme` | smallest files; works at max. 200 dpi, so 300 dpi scans are processed at 150 dpi |

- **All parameters …** opens every setting of the profile. Methods are chosen from lists, their details as short JSON, e.g. `{"quality": 30}` for the background JPEG. **Apply** checks the settings first and saves them; they also apply after a restart. Settings can be saved to and loaded from a TOML file.

Settings are stored in `~/Library/Application Support/compressed-pdf/settings.toml` (macOS), `~/.config/compressed-pdf/settings.toml` (Linux) or `%APPDATA%\compressed-pdf\settings.toml` (Windows).

## Command line

```bash
compressed-pdf compress scan.pdf                       # → scan-compressed.pdf
compressed-pdf compress -p smallest a.jpg b.png c.tif  # several files
compressed-pdf compress scan.pdf -o small.pdf          # explicit output (one input only)
compressed-pdf compress -j 4 *.pdf                     # use 4 threads
compressed-pdf compress --json scan.pdf                # report per file as JSON
compressed-pdf dump-config standard > my.toml          # all parameters
compressed-pdf compress -c my.toml scan.pdf            # own settings
compressed-pdf compress scan.jpg --debug-dir debug/    # intermediate images (mask, background, foreground)
compressed-pdf list-stages                             # available methods per stage
```

Exit code: 0 = all files fine, 1 = at least one file or page failed, 2 = usage error.

## Supported input

| Format | Notes |
|---|---|
| JPEG | resolution from JFIF or EXIF; otherwise 300 dpi is assumed |
| PNG | resolution from the pHYs chunk |
| TIFF | multi-page; 1-bit, gray, RGB |
| PDF | scanned PDFs where each page is one image (JPEG, Flate or CCITT G4); an existing text layer (OCR) is kept. JBIG2/JPEG 2000 images, password-protected PDFs and pages with vector text or several stacked images (already MRC-compressed) are reported and skipped. |

## Tips

- **Text looks too thin or broken:** try binarizer `sauvola` (settings → binarizer) for shadows or uneven lighting.
- **A photo is treated as text:** report it with the debug images (`--debug-dir`), if you're allowed to share the document.
- **Blank pages** keep their background (paper tone, folds). To remove them set `blank_pages = "drop"` under `pdf`.
- **Searchable text:** a text layer (OCR) of an input PDF is carried over invisibly. Option `text_layer` under `pdf`: `"keep"` (default; drops embedded font programs where that is safe, smallest), `"keep-fonts"` (keeps them), `"drop"` (removes the text layer). There is no OCR of its own: image inputs stay image-only.

## Privacy

Everything runs on your computer. No upload, no account, no telemetry.
