# TIU Compressed PDF – User guide

[Deutsch](ANLEITUNG.md)

## Install

Download the archive for your system from the [releases page](https://github.com/Marduk4all/tiu-compressed-pdf/releases/latest) and unpack it.

- **macOS:** move **TIU Compressed PDF.app** to Applications. The first time, macOS blocks it because it is not notarized – see [macOS: allow the app on first start](#macos-allow-the-app-on-first-start).
- **Windows:** start `tiu-compressed-pdf-gui.exe`. If SmartScreen warns, choose **More info → Run anyway**.
- **Linux:** run `tiu-compressed-pdf-gui`, or `scripts/linux-desktop.sh` from the source to get a start-menu entry with icon.

The command line tool `tiu-compressed-pdf` is included in every archive.

### macOS: allow the app on first start

TIU Compressed PDF is free and built automatically on GitHub from the public source code. The programs carry no paid Apple Developer ID signature and are not notarized by Apple. That is why macOS blocks them the first time with a message like *“Apple could not verify ‘TIU Compressed PDF’ is free of malware”* and puts a quarantine flag on everything downloaded from the internet. You only need to allow it once; after that the app starts normally. You can check the download against `SHA256SUMS.txt` first.

**Way 1 – System Settings (no Terminal):**

1. Move `TIU Compressed PDF.app` to Applications and double-click it. Close the warning with **Done** (not *Move to Trash*).
2. Open **System Settings → Privacy & Security** and scroll down to **Security**.
3. Next to *“TIU Compressed PDF” was blocked …* click **Open Anyway**, and confirm with your password or Touch ID.
4. In the next dialog click **Open Anyway** again. From now on the app starts with a double-click.

On macOS 14 Sonoma and earlier it is quicker: Control-click (right-click) the app → **Open** → **Open**.

**Way 2 – Terminal:** remove the quarantine flag.

```bash
# App in the Applications folder
xattr -dr com.apple.quarantine "/Applications/TIU Compressed PDF.app"
# Command-line tool, in the unpacked folder
xattr -d com.apple.quarantine ./tiu-compressed-pdf
```

Tip: type `xattr -dr com.apple.quarantine ` (with a space at the end) and drag the app from the Finder into the Terminal window – the path is inserted for you. `xattr -l "/Applications/TIU Compressed PDF.app"` shows whether the flag is gone.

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

Settings are stored in `~/Library/Application Support/tiu-compressed-pdf/settings.toml` (macOS), `~/.config/tiu-compressed-pdf/settings.toml` (Linux) or `%APPDATA%\tiu-compressed-pdf\settings.toml` (Windows).

## Command line

```bash
tiu-compressed-pdf compress scan.pdf                       # → scan-compressed.pdf
tiu-compressed-pdf compress -p smallest a.jpg b.png c.tif  # several files
tiu-compressed-pdf compress scan.pdf -o small.pdf          # explicit output (one input only)
tiu-compressed-pdf compress -j 4 *.pdf                     # use 4 threads
tiu-compressed-pdf compress --json scan.pdf                # report per file as JSON
tiu-compressed-pdf dump-config standard > my.toml          # all parameters
tiu-compressed-pdf compress -c my.toml scan.pdf            # own settings
tiu-compressed-pdf compress scan.jpg --debug-dir debug/    # intermediate images (mask, background, foreground)
tiu-compressed-pdf list-stages                             # available methods per stage
```

Exit code: 0 = all files fine, 1 = at least one file or page failed, 2 = usage error.

## Supported input

| Format | Notes |
|---|---|
| JPEG | resolution from JFIF or EXIF; otherwise 300 dpi is assumed |
| PNG | resolution from the pHYs chunk |
| TIFF | multi-page; 1-bit, gray, RGB |
| PDF | scanned or digitally created, see [PDF documents](#pdf-documents) |

## PDF documents

What happens depends on the content:

- **Scanned PDFs** (each page is one image: JPEG, Flate or CCITT G4) are rebuilt as layers and usually shrink a lot. An existing text layer (OCR) is kept.
- **Digitally created PDFs** keep their text, fonts and vector graphics; nothing is rendered. Only images (reduced to the profile's resolution where larger) and the way data is stored are optimized, so the gain is usually modest, especially for pure text documents. Links, bookmarks and form fields stay.
- **Mixed documents** are handled the same way, and clean scan pages in them are rebuilt as layers. Scans with annotations, bookmarks or form fields, rotated scan pages and images that do not fill the page count as mixed too.
- **Left alone, with a message:** digitally signed PDFs and encrypted digital PDFs (rewriting would break the signature or remove the protection), PDFs that need a password, and files that would not get smaller. In scanned PDFs, JBIG2 and JPEG 2000 images and pages made of several stacked images (already MRC-compressed) are not supported.

## Tips

- **Text looks too thin or broken:** try binarizer `sauvola` (settings → binarizer) for shadows or uneven lighting.
- **A photo is treated as text:** report it with the debug images (`--debug-dir`), if you're allowed to share the document.
- **Blank pages** keep their background (paper tone, folds). To remove them set `blank_pages = "drop"` under `pdf`.
- **Searchable text:** digital PDFs keep their text; a text layer (OCR) of a scanned PDF is carried over invisibly. Option `text_layer` under `pdf`, for scanned PDFs: `"keep"` (default; drops embedded font programs where that is safe, smallest), `"keep-fonts"` (keeps them), `"drop"` (removes the text layer). There is no OCR of its own: image inputs stay image-only.

## Privacy

Everything runs on your computer. No upload, no account, no telemetry.
