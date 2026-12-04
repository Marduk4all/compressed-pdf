# PLAN – MRC-PDF-Kompressor in Rust

Stand: 2026-11-29 · Status: **M1–M4 und JBIG2 aus M5 umgesetzt; offen: Rest von M5 (statischer Build, Linux/Windows-Test der GUI)** · Grundlage: `prompt-mrc-compressor-rust.md`

Dieser Plan ist das Ergebnis der Planungsphase. Es gibt noch keinen Produktivcode. Alle Rückfragen in Abschnitt 1 sind **mit dem vorgeschlagenen Default entschieden** (Freigabe vom 2026-11-29).

**Änderung 2026-12-04 – Name:** Das Projekt heißt **TIU Compressed PDF** (TIU = „Tools I Use“), wie TIU Audio Leveler und TIU Audio Ducker: Crates, Programme, Bundle-ID, Einstellungsordner, PDF-Eintrag `/PieceInfo /TIUCompressedPDF`, Repository und Website. Ausgabedateien heißen weiter `name-compressed.pdf`. Version 0.4.0.

**Änderung 2026-11-29 – GUI vereinfacht:** Die GUI hat zunächst nur einen Button „Dateien laden…“ (Dateidialog, Mehrfachauswahl). Drag & Drop kommt später (siehe „Später“). Für jede gewählte Datei `name.ext` entsteht `name-compressed.pdf` im selben Ordner. Gibt es die Datei schon, wird `name-compressed-2.pdf` usw. verwendet; es wird nie überschrieben. Ein Einstellungen-Button öffnet einen Dialog mit Profilwahl und allen Parametern. Vorschau, Vorher/Nachher-Vergleich und Schichtenansicht **entfallen**. Zwischenergebnisse gibt es nur noch über die CLI (`--debug-dir`) und `tiu-compressed-pdf-eval debug`. Die CLI nutzt dasselbe Namensschema, wenn `-o` fehlt.

**Änderungen 2026-11-29 nach Readiris-Vergleich:** M3 (CCITT G4) wurde vor M2 gezogen und ist umgesetzt. Leere Seiten werden nicht durch Weiß ersetzt, sondern behalten ihren Hintergrund (Papierton, Falze, Durchscheinen); nur die Maske entfällt. Entfernen bleibt per `pdf.blank_pages = "drop"` möglich.

Name: **TIU Compressed PDF** (wie TIU Audio Leveler / TIU Audio Ducker). Binaries `tiu-compressed-pdf` (CLI), `tiu-compressed-pdf-gui`, `tiu-compressed-pdf-eval`.

---

## Inhalt

1. Rückfragen und Annahmen
2. Crate-Auswahl und Eigenimplementierungen
3. Workspace- und Modulstruktur
4. Zentrale Datentypen und Traits
5. Datenfluss der Pipeline
6. Algorithmusstufen im Detail
7. PDF-Objektstruktur einer MRC-Seite
8. Evaluationskonzept
9. Meilensteinplan
10. Risiken und Gegenmaßnahmen

Anhang A: Beispielkonfiguration · Anhang B: Geplante Dokumente und ADRs

---

## 1. Rückfragen und Annahmen

Die Fragen sind nach Wirkung auf Aufwand und Architektur sortiert.

| # | Frage | Warum es wichtig ist | Vorgeschlagener Default |
|---|-------|----------------------|-------------------------|
| F1 | **„Statisch gelinktes Einzel-Binary“ und GUI:** Eine GUI unter Linux muss zur Laufzeit libwayland/libxkbcommon/libGL bzw. Vulkan sowie glibc nutzen. Diese werden per `dlopen` geladen und lassen sich nicht sinnvoll statisch linken. Ist das in Ordnung? | Vollständig statisch (musl) geht nur für die CLI. | CLI: vollständig statisch (`x86_64-unknown-linux-musl`). GUI: Einzel-Binary ohne mitgelieferte Bibliotheken, nutzt nur die Grafik-/Fensterbibliotheken des Systems (das entspricht deiner Randbedingung 1). |
| F2 | **Worauf bezieht sich der Kompressionsfaktor 10–20×?** Auf die Eingabedatei (z. B. JPEG q≈90 oder PNG) oder auf das unkomprimierte Rasterbild? | Gegenüber Rohdaten sind 100× und mehr üblich, gegenüber einem JPEG-Scan eher 5–20×. Davon hängen die Akzeptanzkriterien ab. | Beide Werte werden gemessen. Das Akzeptanzkriterium bezieht sich auf die **Eingabedatei** und auf ein Referenz-JPEG (q=85, 4:2:0) desselben Bildes, damit PNG- und JPEG-Eingaben vergleichbar sind. |
| F3 | **Umfang der Bild-PDF-Eingabe:** Welche Bildfilter müssen gelesen werden? DCT, Flate und CCITT sind mit vertretbarem Aufwand machbar (den CCITT-Decoder bauen wir ohnehin). JBIG2 und JPEG 2000 (JPX) brauchen jeweils einen vollständigen Decoder. | Ein JBIG2-Decoder (inkl. Symbol- und Halbton-Regionen) kostet 1–2 Wochen, JPX mehr. | MVP: DCT, Flate (mit Predictors), CCITT G3/G4, Lzw. JBIG2/JPX nur, wenn sich eine reine Rust-Crate als brauchbar erweist (Kandidaten aus dem `hayro`-Projekt, Stand prüfen); sonst wird die Seite mit einer klaren Fehlermeldung übersprungen. Seiten mit Vektor- oder Textinhalt werden **nicht** gerendert, sondern als „nicht unterstützt“ gemeldet. |
| F4 | **CCITT G4:** Mit `fax` gibt es eine reine Rust-Crate (MIT) mit G3/G4-Encoder und -Decoder. Willst du trotzdem eine Eigenimplementierung? | Laut Vorgabe implementieren wir nur selbst, wenn es keine brauchbare Crate gibt. | Eigenimplementierung (≈ 700 Zeilen, voll unter unserer Kontrolle, bitgenau deterministisch, optimierbar). `fax` wird als **dev-dependency** zur Gegenprüfung genutzt (Cross-Decoding im Test). |
| F5 | **Fuzzing:** `cargo-fuzz` nutzt libFuzzer (C++). Das wäre ein reines Entwicklungswerkzeug und landet nie im Binary. Akzeptabel? | Randbedingung 1 bezieht sich vermutlich nur auf das Produkt. | Ja, nur für Entwicklung. Zusätzlich laufen fuzzähnliche `proptest`-Tests im normalen `cargo test` (rein Rust). |
| F6 | **Determinismus über Plattformen:** Bitidentische Ausgabe auf derselben Plattform ist garantierbar. Über Plattformen hinweg (x86_64 vs. aarch64, Linux vs. macOS) nur, wenn wir in Hot-Paths auf `libm`-Funktionen (`exp`, `pow`, `ln`) verzichten. | Beeinflusst Implementierungsregeln. | Ziel: bitidentisch auf **allen** Plattformen. Regel: Ganzzahlarithmetik in Hot-Paths, Float nur mit IEEE-exakten Operationen (+ − × ÷ √), eigene Tabellen statt `powf`. Ein CI-Job vergleicht Hashes zwischen Linux x86_64 und macOS aarch64. Falls das zu teuer wird, fallen wir auf „pro Target bitidentisch“ zurück (ADR). |
| F7 | **Arbeitsauflösung:** Sehr hoch aufgelöste Scans (600 dpi) intern auf 300 dpi reduzieren? Sehr niedrige (< 200 dpi) hochrechnen? | 600 dpi vervierfacht Rechenzeit und Maskengröße. | Standard: Maske in Originalauflösung bis 400 dpi; darüber optional auf 300 dpi reduzieren (Profil-Parameter `max_mask_dpi`, Default 400). Kein Hochrechnen. Fehlt die DPI-Angabe, gilt 300 dpi und eine Warnung erscheint. |
| F8 | **Drag & Drop unter Wayland:** `winit` (Unterbau von egui) unterstützt Datei-Drop unter Wayland nach meinem Kenntnisstand nicht oder nur eingeschränkt. Reicht dort ein Dateidialog (über das xdg-Desktop-Portal) plus Drop unter X11/Windows/macOS? | Hauptplattform ist Wayland. | Ja als Fallback; in M4 wird der aktuelle winit-Stand geprüft. Falls Drop fehlt: Dateidialog, Ordner-Auswahl und Einfügen von Pfaden aus der Zwischenablage. |
| F9 | **Sprache der GUI und Doku:** Nur Deutsch oder Deutsch/Englisch? | Gering, aber früh zu entscheiden (Stringtabelle). | GUI Deutsch und Englisch über eine einfache eigene Stringtabelle, keine i18n-Crate. Code, Rustdoc, ADRs auf Englisch (besser für spätere KI-Bearbeiter); `PLAN.md` auf Deutsch. |
| F10 | **Projektlizenz und Repository:** Welche Lizenz bekommt das Projekt selbst? Git-Hosting/CI vorhanden? | Bestimmt CI-Plan und Header. | `MIT OR Apache-2.0`, `git init` zu Beginn von M1, CI-Konfiguration für GitHub Actions wird vorbereitet (läuft auch lokal über `just`/`cargo xtask`). |
| F11 | **„Maximal klein“:** Darf dieses Profil verlustbehaftete Maskenvereinfachung nutzen (Entfernen von Einzelpixel-Rauschen, Glätten von Kanten)? Symbol-Substitution bleibt in allen Profilen aus. | Spart 10–30 % Maskengröße, verändert aber Pixel. | Ja: morphologische Bereinigung (Despeckle, Kantenglättung) ist im Profil „Maximal klein“ aktiv, in „Archiv“ aus. Ziffern können dadurch nicht vertauscht werden. |

Weitere Annahmen ohne Rückfrage:

- Eingabebilder mit Alphakanal werden auf Weiß reduziert.
- 16-Bit-Eingaben werden auf 8 Bit reduziert.
- Eingebettete ICC-Profile werden im MVP ignoriert und als sRGB behandelt; im PDF wird `DeviceRGB` bzw. `DeviceGray` verwendet. Für PDF/A ist später `ICCBased` + OutputIntent nötig, der Writer sieht das vor.
- CMYK-JPEGs aus Bild-PDFs werden naiv nach RGB konvertiert (Warnung).

---

## 2. Crate-Auswahl und Eigenimplementierungen

Grundsätze: Nur reine Rust-Crates, nur permissive Lizenzen, `default-features = false` wo möglich, `cargo-deny` in CI prüft Lizenzen, Duplikate und Advisories. Die Bibliothekscrates (`tiu-compressed-pdf-core`, `tiu-compressed-pdf-segment`, `tiu-compressed-pdf-codecs`) brauchen so wenig Abhängigkeiten wie möglich.

### 2.1 Laufzeit-Abhängigkeiten

| Zweck | Crate | Lizenz | Reife | Begründung | Alternative |
|-------|-------|--------|-------|------------|-------------|
| Parallelisierung | `rayon` | MIT/Apache-2.0 | sehr hoch | Standard für Datenparallelität; Ergebnisreihenfolge bleibt erhalten → deterministisch | `std::thread::scope` + eigene Queue (machbar, aber mehr Code) |
| PNG lesen/schreiben | `png` | MIT/Apache-2.0 | sehr hoch | Referenz-Implementierung im Rust-Ökosystem; auch für Debug-Ausgaben | `zune-png` |
| JPEG dekodieren | `zune-jpeg` | MIT/Apache-2.0/Zlib | hoch | schnell, aktiv gepflegt, SIMD in reinem Rust | `jpeg-decoder` (wird nicht mehr weiterentwickelt) |
| JPEG kodieren | `jpeg-encoder` | MIT/Apache-2.0 | hoch | reines Rust, optimierte Huffman-Tabellen, wählbares Chroma-Subsampling, Graustufen | Eigener Encoder später (Trellis-Quantisierung, jpegli-artige adaptive Quantisierung als Optimierungsstufe) |
| TIFF lesen | `tiff` | MIT | hoch | Mehrseiten-TIFF, LZW/PackBits/Deflate; CCITT-komprimierte TIFFs dekodieren wir notfalls mit dem eigenen G4/G3-Decoder | eigener TIFF-Container-Parser |
| Deflate | `miniz_oxide` | MIT/Apache-2.0/Zlib | sehr hoch | reines Rust, deterministisch, Level einstellbar | `flate2` mit Rust-Backend (dünner Wrapper darum) |
| Deflate, maximal | `zopfli` | Apache-2.0 | hoch | 3–8 % kleinere Flate-Streams für „Maximal klein“ (langsam) | nur `miniz_oxide` Level 10 |
| PDF lesen | `lopdf` | MIT | hoch | parst Xref-Tabellen und -Streams, Object Streams, inkrementelle Updates; reicht zum Extrahieren von Bild-XObjects. Nur hinter unserem `PageSource`-Trait, austauschbar | eigener minimaler Parser (≈ 1500 Zeilen + Fuzzing-Aufwand) |
| Serialisierung | `serde`, `serde_json`, `toml` | MIT/Apache-2.0 | sehr hoch | Konfiguration, Statistiken, Reports | – |
| Fehlertypen | `thiserror` | MIT/Apache-2.0 | sehr hoch | typisierte Fehler ohne Laufzeitkosten | handgeschriebene `impl Error` |
| CLI | `clap` (derive) | MIT/Apache-2.0 | sehr hoch | Standard | `lexopt` (kleiner, weniger komfortabel) |
| GUI | `eframe`/`egui` | MIT/Apache-2.0 | hoch | siehe 2.3 | `iced` |
| Dateidialog | `rfd` | MIT | hoch | nutzt unter Linux das xdg-Portal über reines Rust (`ashpd`/`zbus`), unter Windows/macOS native Dialoge | nur Drag & Drop + Pfadeingabe |
| Hash für PDF-`/ID` und Config-Fingerprint | `sha2` | MIT/Apache-2.0 | sehr hoch | deterministische Dokument-ID aus dem Inhalt | eigene FNV-Implementierung (für `/ID` ausreichend, aber nicht kollisionsfest) |
| Logging | `log` (+ `env_logger` nur in CLI) | MIT/Apache-2.0 | sehr hoch | minimal | `tracing` (mächtiger, mehr Abhängigkeiten) |

Bewusst **nicht** verwendet:

- `image`: zu breit, zieht viele Codecs; wir binden die Einzel-Codecs direkt an und haben eigene Bildtypen.
- `fast_image_resize`: Downsampling ist bei uns flächenmittelnd mit ganzzahligen Faktoren und deterministisch einfacher selbst zu schreiben.
- `pdf-writer` (MIT/Apache, aus Typst) **für die Ausgabe**: Die Crate ist gut, schreibt aber eine klassische Xref-Tabelle und keine Object Streams; für unsere einfache, feste Objektstruktur ist ein eigener Writer kleiner und lässt sich voll kontrollieren (siehe 2.4).

### 2.2 Entwicklungs-Abhängigkeiten (nicht im Binary)

| Zweck | Crate/Werkzeug | Lizenz |
|-------|----------------|--------|
| Property-Tests | `proptest` | MIT/Apache-2.0 |
| Golden-File-Snapshots | `insta` | Apache-2.0 |
| Benchmarks | `criterion` | MIT/Apache-2.0 |
| Codec-Gegenprüfung | `fax` (CCITT), ggf. `hayro-jbig2` (JBIG2-Decoder, Stand prüfen) | MIT / MIT-Apache |
| Synthetische Testseiten | `ab_glyph` (Glyphen rastern) | Apache-2.0 |
| Fuzzing | `cargo-fuzz` (libFuzzer, C++) – nur nach Freigabe F5 | MIT/Apache-2.0 |
| Lizenzprüfung | `cargo-deny` | MIT/Apache-2.0 |
| Optional: Rendering der Ausgabe-PDFs zur Verifikation | `hayro` (reiner Rust-PDF-Renderer, Stand prüfen) | MIT/Apache-2.0 |

### 2.3 GUI-Framework

| Kriterium | egui/eframe | iced | slint |
|-----------|-------------|------|-------|
| Lizenz | MIT/Apache | MIT | GPLv3 / Royalty-free (mit Auflagen) / kommerziell |
| Zoombarer Bildviewer, Ebenen-Overlay | einfach (Texturen + Painter, Pan/Zoom in wenigen Zeilen) | eigenes Widget nötig | eigenes Element, umständlich |
| Wayland/X11 | ja (winit) | ja (winit) | ja |
| API-Stabilität | gut, regelmäßige Releases | häufige Brüche | gut |
| Bindungsgröße | ~6–10 MB | ähnlich | ähnlich |
| Aussehen | funktional, nicht nativ | moderner | am nativsten |

**Entscheidung: egui/eframe** mit `glow`-Backend (OpenGL, kleinster Footprint; `wgpu` als Feature-Alternative). Gründe: Lizenz, schnellster Weg zu Bildviewer mit Zoom/Ebenenansicht, unkomplizierter Hintergrund-Thread für die Pipeline. slint scheidet wegen der Lizenz aus (Randbedingung 4), iced wegen des höheren Aufwands beim Bildviewer und der API-Brüche. → ADR-0003.

### 2.4 PDF-Writer: Eigenbau vs. `pdf-writer` vs. `lopdf`

| Kriterium | Eigenbau | `pdf-writer` | `lopdf` |
|-----------|----------|--------------|---------|
| Object Streams + Xref-Streams | ja | nein (nur klassische Xref) | ja (neuere Versionen, eingeschränkt prüfen) |
| Determinismus der Objekt-Reihenfolge | voll kontrolliert | ja | abhängig von interner Map |
| Speicher | Streaming, Seite für Seite schreibbar | Streaming | ganzes Dokument im Speicher |
| Umfang | ≈ 900 Zeilen + Tests | – | – |
| Erweiterbarkeit (Textschicht, PDF/A, XMP) | im Design vorgesehen | gut | gut |

**Entscheidung:** Eigener Writer in `tiu-compressed-pdf-pdf::write` (Streaming, Object Streams, Xref-Stream). `lopdf` nur zum **Lesen** von Bild-PDFs und in Tests zum Parsen unserer Ausgabe (unabhängige Strukturprüfung). → ADR-0004.

### 2.5 Eigenimplementierungen mit Aufwand

Aufwand in Personentagen (PT) für eine erfahrene Entwicklerin bzw. einen erfahrenen Entwickler, inklusive Tests und Doku.

| Komponente | Crate | Inhalt | Aufwand |
|------------|-------|--------|---------|
| Bildpuffer, Bitmaps, Views | `tiu-compressed-pdf-core` | Typen, Stride, Konvertierungen, Iteratoren | 2 PT |
| Downsampling (Flächenmittel, ganzzahlig und gebrochen), Upsampling | `tiu-compressed-pdf-core::ops` | deterministisch, Integer | 1,5 PT |
| Integralbilder, Binarisierung (Otsu, Niblack, Sauvola, Wolf) | `tiu-compressed-pdf-segment` | inkl. Quadrat-Integral in `u64` | 3 PT |
| Connected Components (Run-basiert, Union-Find) + Merkmale | `tiu-compressed-pdf-segment` | Fläche, Bbox, Füllgrad, Strichstärke, Farbe, Kontrast | 4 PT |
| Klassifikation Text/Bild/Linie/Rauschen + Bildregionen | `tiu-compressed-pdf-segment` | regelbasiert, DPI-skaliert | 4 PT |
| Inpainting (Push-Pull-Pyramide) | `tiu-compressed-pdf-segment` | mit Gewichten, Masken-Dilatation | 2 PT |
| Vordergrund-Erzeugung (Farbausbreitung, Palette, Farbcluster) | `tiu-compressed-pdf-segment` | k-means/Median-Cut deterministisch | 3 PT |
| CCITT G4 Encoder + Decoder (+ G3 1D/2D Decoder für Eingaben) | `tiu-compressed-pdf-codecs` | T.4/T.6, Modi Pass/Horizontal/Vertical, EOFB | 5 PT |
| JBIG2 Generic Region Encoder + Decoder (MQ-Coder) | `tiu-compressed-pdf-codecs` | T.88 Template 0–3, TPGDON, eingebettetes PDF-Format | 7 PT |
| Flate-Predictors (PNG Up/Paeth) für Masken und Paletten | `tiu-compressed-pdf-codecs` | Predictor-Auswahl pro Zeile | 1 PT |
| PDF-Writer (Object Streams, Xref-Stream, Metadaten) | `tiu-compressed-pdf-pdf` | inkl. Golden-Tests | 5 PT |
| Bild-PDF-Reader (Extraktion, Filterketten, Predictors, Farbräume, Inline-Images, Strips) | `tiu-compressed-pdf-pdf` | auf `lopdf` aufsetzend | 4 PT |
| Metriken (PSNR, SSIM, Kantenmetrik), Rekonstruktion der MRC-Seite | `tiu-compressed-pdf-eval` | | 3 PT |
| Benchmark-Harness, A/B-Report, Regressionen | `tiu-compressed-pdf-eval` | CSV/JSON/Markdown | 4 PT |
| Zähl-Allokator für Speicherspitzen | `tiu-compressed-pdf-eval` | `GlobalAlloc`-Wrapper | 0,5 PT |
| CLI | `tiu-compressed-pdf-cli` | | 2 PT |
| GUI | `tiu-compressed-pdf-gui` | Drop-Fenster, Statusliste, Abbruch, Einstellungsdialog | 3 PT |

Summe Eigenimplementierung: ≈ 54 PT. Mit Integration, Kompatibilitätstests über Viewer und Puffer realistisch **12–14 Wochen** für eine Person (siehe Meilensteine).

---

## 3. Workspace- und Modulstruktur

### 3.1 Abhängigkeitsgraph der Crates

```mermaid
graph TD
  core[tiu-compressed-pdf-core<br/>Typen, Traits, Config, Pipeline, Registry]
  seg[tiu-compressed-pdf-segment] --> core
  cod[tiu-compressed-pdf-codecs] --> core
  pdf[tiu-compressed-pdf-pdf] --> core
  io[tiu-compressed-pdf-io<br/>PNG/JPEG/TIFF-Eingabe] --> core
  io --> cod
  pdf --> cod
  eng[tiu-compressed-pdf-engine<br/>Fassade: Registry befüllen,<br/>Batch, Dokumente] --> seg
  eng --> cod
  eng --> pdf
  eng --> io
  eval[tiu-compressed-pdf-eval] --> eng
  cli[tiu-compressed-pdf-cli] --> eng
  cli --> eval
  gui[tiu-compressed-pdf-gui] --> eng
```

Gegenüber der Vorgabe gibt es zwei zusätzliche Crates:

- **`tiu-compressed-pdf-io`** – Laden von Rasterformaten. So bleibt `tiu-compressed-pdf-core` frei von I/O.
- **`tiu-compressed-pdf-engine`** – registriert alle Standard-Implementierungen in der Registry und bietet die Batch-API. Ohne diese Fassade müsste `tiu-compressed-pdf-core` von `tiu-compressed-pdf-segment`/`tiu-compressed-pdf-codecs` abhängen (Zyklus) oder CLI und GUI würden die Verdrahtung duplizieren.

`tiu-compressed-pdf-core` enthält die Orchestrierung (`Pipeline::run_page`), arbeitet aber nur mit Trait-Objekten.

### 3.2 Verzeichnisbaum

```
mrc/
├── Cargo.toml                    # [workspace], gemeinsame Versionen, Lints, Profile
├── deny.toml                     # cargo-deny: Lizenzen, Advisories
├── rust-toolchain.toml           # fixierte Toolchain (Determinismus, CI)
├── README.md
├── ARCHITECTURE.md
├── ALGORITHMS.md
├── OPTIMIZATION_GUIDE.md
├── PLAN.md
├── docs/
│   ├── adr/                      # 0001-…md, siehe Anhang B
│   └── pdf-compat.md             # Viewer-Matrix, bekannte Eigenheiten
├── crates/
│   ├── tiu-compressed-pdf-core/src/
│   │   ├── lib.rs
│   │   ├── image.rs              # GrayImage, RgbImage, Views, Stride
│   │   ├── bitmap.rs             # Bitmap (1 bpp, gepackt), BitmapView
│   │   ├── geom.rs               # Rect, Size, Dpi, Scale
│   │   ├── ops/                  # resample.rs, morph.rs, color.rs, integral.rs
│   │   ├── page.rs               # PageInput, PageAnalysis, MrcPage, PageLayer
│   │   ├── component.rs          # Component, ComponentSet, ComponentClass
│   │   ├── config.rs             # Config, Profile, StageConfig, Versionierung
│   │   ├── stage.rs              # Traits der Pipeline-Stufen
│   │   ├── registry.rs           # Registry<dyn Trait>, Fabriken per Name
│   │   ├── pipeline.rs           # Pipeline, run_page, Sonderfälle
│   │   ├── debug.rs              # DebugSink, DebugArtifact
│   │   ├── progress.rs           # Progress, CancelToken
│   │   └── error.rs
│   ├── tiu-compressed-pdf-segment/src/
│   │   ├── lib.rs                # register(&mut Registry)
│   │   ├── prefilter/            # none.rs, median3.rs
│   │   ├── binarize/             # otsu.rs, niblack.rs, sauvola.rs, wolf.rs
│   │   ├── cc/                   # runs.rs, union_find.rs, features.rs
│   │   ├── classify/             # rules.rs, regions.rs
│   │   ├── mask/                 # cleanup.rs (despeckle, smoothing)
│   │   ├── foreground/           # lowres.rs, palette_stencil.rs, bleed.rs
│   │   └── inpaint/              # pushpull.rs, mean.rs
│   ├── tiu-compressed-pdf-codecs/src/
│   │   ├── lib.rs
│   │   ├── ccitt/                # tables.rs, encode_g4.rs, decode.rs (G3/G4)
│   │   ├── jbig2/                # mq.rs, generic.rs, segments.rs, decode.rs
│   │   ├── flate.rs              # miniz/zopfli, PNG-Predictors
│   │   ├── jpeg.rs               # jpeg-encoder / zune-jpeg Anbindung
│   │   └── select.rs             # "auto": kleinsten Mask-Codec wählen
│   ├── tiu-compressed-pdf-io/src/               # png.rs, jpeg.rs, tiff.rs, detect.rs
│   ├── tiu-compressed-pdf-pdf/src/
│   │   ├── write/                # object.rs, objstm.rs, xref.rs, content.rs, page.rs, meta.rs
│   │   └── read/                 # extract.rs, filters.rs, colorspace.rs
│   ├── tiu-compressed-pdf-engine/src/           # engine.rs, batch.rs, document.rs, sources.rs
│   ├── tiu-compressed-pdf-eval/src/             # metrics/, reconstruct.rs, harness.rs, report.rs, alloc.rs
│   ├── tiu-compressed-pdf-cli/src/main.rs
│   └── tiu-compressed-pdf-gui/src/              # app.rs (Laden-Button + Statusliste), settings.rs, i18n.rs
├── profiles/                     # archive.toml, standard.toml, smallest.toml
├── corpus/                       # siehe Abschnitt 8
├── fuzz/                         # cargo-fuzz targets (pdf_read, tiff_read, g4_decode, jbig2_decode)
├── tests/golden/                 # erwartete PDF-Strukturen (insta-Snapshots)
└── xtask/                        # cargo xtask: corpus-gen, bench, ab, release
```

Regel für spätere Bearbeiter: **Eine neue Variante einer Stufe = eine neue Datei** in dem passenden Unterordner plus eine Zeile in `register()`. Bestehende Dateien werden dafür nicht angefasst.

---

## 4. Zentrale Datentypen und Traits

Nur Signaturen. Alle öffentlichen Typen sind `Send + Sync`, wo sinnvoll.

### 4.1 Bilder und Bitmaps (`tiu-compressed-pdf-core::image`, `bitmap`, `geom`)

```rust
/// Resolution in dots per inch. Separate x/y because some scanners differ.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dpi { pub x: f32, pub y: f32 }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Size { pub width: u32, pub height: u32 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect { pub x: u32, pub y: u32, pub width: u32, pub height: u32 }

/// Interleaved 8-bit image. `C` = channel count (1 = gray, 3 = RGB).
/// Rows are padded to `stride` bytes (multiple of 32) so SIMD kernels can be
/// added later without changing the API.
pub struct Image8<const C: usize> { /* data: Vec<u8>, size: Size, stride: usize */ }
pub type GrayImage = Image8<1>;
pub type RgbImage = Image8<3>;

/// Borrowed, possibly cropped view into an `Image8`.
pub struct ImageView<'a, const C: usize> { /* … */ }

impl<const C: usize> Image8<C> {
    pub fn new(size: Size) -> Self;
    pub fn from_raw(size: Size, data: Vec<u8>) -> Result<Self, CoreError>;
    pub fn size(&self) -> Size;
    pub fn stride(&self) -> usize;
    pub fn row(&self, y: u32) -> &[u8];
    pub fn row_mut(&mut self, y: u32) -> &mut [u8];
    pub fn view(&self) -> ImageView<'_, C>;
    pub fn crop(&self, r: Rect) -> ImageView<'_, C>;
}

/// Either gray or RGB; the pipeline keeps gray input gray end-to-end.
pub enum PageImage { Gray(GrayImage), Rgb(RgbImage) }

/// 1 bit per pixel, MSB first, rows padded to 8 bytes.
/// Convention everywhere inside the program: **1 = foreground (ink)**.
/// Codecs translate to their own polarity; see ALGORITHMS.md "Polarity".
pub struct Bitmap { /* words: Vec<u8>, size: Size, stride: usize */ }

impl Bitmap {
    pub fn new(size: Size) -> Self;
    pub fn get(&self, x: u32, y: u32) -> bool;
    pub fn set(&mut self, x: u32, y: u32, v: bool);
    pub fn row_bytes(&self, y: u32) -> &[u8];
    pub fn count_ones(&self) -> u64;
    pub fn is_empty(&self) -> bool;
}
```

### 4.2 Seitenmodell (`tiu-compressed-pdf-core::page`, `component`)

```rust
/// One page as delivered by an input source.
pub struct PageInput {
    pub image: PageImage,
    pub dpi: Dpi,
    /// True if the source was already bilevel (1-bit TIFF, CCITT in PDF).
    pub source_bilevel: bool,
    pub origin: PageOrigin,           // file path + page index, for reports
}

/// Classification result for one connected component.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum ComponentClass { Text, LineArt, Image, Noise }

pub struct Component {
    pub id: u32,
    pub bbox: Rect,
    pub area: u32,
    pub features: ComponentFeatures,
    pub class: ComponentClass,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct ComponentFeatures {
    pub fill_ratio: f32,          // area / bbox area
    pub aspect: f32,              // width / height
    pub stroke_width: f32,        // estimate in px
    pub mean_rgb: [u8; 3],
    pub color_stddev: f32,
    pub contrast: f32,            // ink vs. local background luminance
    pub holes: u16,
}

pub struct ComponentSet {
    pub components: Vec<Component>,
    /// Run-length label map (no full u32 label image to keep memory low).
    pub runs: RunLabels,
}

/// What the page turned out to be; drives the special cases.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum PageKind { Blank, Bilevel, PhotoOnly, Mixed }

/// Intermediate result of segmentation, all at working resolution.
pub struct PageAnalysis {
    pub kind: PageKind,
    pub mask: Bitmap,              // text + line art, full resolution
    pub image_regions: Vec<Rect>,  // photos/graphics excluded from the mask
    pub components: ComponentSet,
}

/// Decoupled from PDF: a page is an ordered list of layers drawn bottom-up.
/// A later OCR text layer is just another variant (not implemented now).
pub struct MrcPage {
    pub size_pt: (f32, f32),                // MediaBox in PDF points
    pub layers: Vec<PageLayer>,
    pub stats: PageStats,
}

pub enum PageLayer {
    /// Full-page (or rect) opaque image, typically the background.
    Image { rect: LayerRect, image: EncodedImage },
    /// Color image shown only where `mask` is set (PDF explicit /Mask).
    MaskedImage { rect: LayerRect, image: EncodedImage, mask: EncodedMask },
    /// 1-bit stencil filled with a single color (PDF /ImageMask).
    Stencil { rect: LayerRect, mask: EncodedMask, color: LayerColor },
    // Reserved, not built now: Text { … } for an invisible OCR layer.
}
```

### 4.3 Kodierte Daten (`tiu-compressed-pdf-core::stage`)

```rust
pub struct EncodedImage {
    pub data: Vec<u8>,
    pub filter: ImageFilter,             // Dct, Flate { predictor }, …
    pub color: ColorModel,               // Gray, Rgb, Indexed { palette }
    pub bits_per_component: u8,
    pub size: Size,
}

pub struct EncodedMask {
    pub data: Vec<u8>,
    pub filter: MaskFilter,              // Flate{..}, CcittG4{..}, Jbig2{ globals: Option<Vec<u8>> }
    pub size: Size,
    /// Whether a set data bit means ink; the PDF writer derives /Decode from it.
    pub one_is_ink: bool,
}
```

### 4.4 Traits der Pipeline-Stufen (`tiu-compressed-pdf-core::stage`)

```rust
/// Shared context handed to every stage call.
pub struct StageCtx<'a> {
    pub dpi: Dpi,
    pub debug: &'a mut dyn DebugSink,
    pub cancel: &'a CancelToken,
}

pub trait Stage: Send + Sync {
    /// Registry name, e.g. "sauvola". Stable; appears in configs.
    fn name(&self) -> &'static str;
}

/// Optional noise reduction before segmentation.
pub trait Prefilter: Stage {
    fn apply(&self, img: &PageImage, ctx: &mut StageCtx) -> Result<PageImage, StageError>;
}

/// Gray image → bilevel candidate mask (1 = dark/ink).
pub trait Binarizer: Stage {
    fn binarize(&self, gray: ImageView<'_, 1>, ctx: &mut StageCtx) -> Result<Bitmap, StageError>;
}

/// Labels connected components and computes their features.
pub trait ComponentExtractor: Stage {
    fn extract(&self, bin: &Bitmap, img: &PageImage, ctx: &mut StageCtx)
        -> Result<ComponentSet, StageError>;
}

/// Assigns `ComponentClass`, finds image regions, decides `PageKind`.
pub trait ComponentClassifier: Stage {
    fn classify(&self, comps: ComponentSet, img: &PageImage, ctx: &mut StageCtx)
        -> Result<PageAnalysis, StageError>;
}

/// Optional mask post-processing (despeckle, smoothing).
pub trait MaskRefiner: Stage {
    fn refine(&self, mask: Bitmap, ctx: &mut StageCtx) -> Result<Bitmap, StageError>;
}

/// Builds the foreground: one or more colored layers bound to the mask.
pub trait ForegroundBuilder: Stage {
    fn build(&self, img: &PageImage, analysis: &PageAnalysis, ctx: &mut StageCtx)
        -> Result<Foreground, StageError>;
}

pub enum Foreground {
    /// Low-res color image used with the full mask.
    Image(PageImage),
    /// Mask split per color cluster: (sub-mask, color).
    Stencils(Vec<(Bitmap, [u8; 3])>),
}

/// Removes ink under the (dilated) mask from the background.
pub trait Inpainter: Stage {
    fn inpaint(&self, img: &PageImage, hole: &Bitmap, ctx: &mut StageCtx)
        -> Result<PageImage, StageError>;
}

pub trait Resampler: Stage {
    fn downscale(&self, img: &PageImage, target: Size) -> Result<PageImage, StageError>;
}

pub trait MaskEncoder: Stage {
    fn encode(&self, mask: &Bitmap, ctx: &mut StageCtx) -> Result<EncodedMask, StageError>;
}

pub trait ImageEncoder: Stage {
    fn encode(&self, img: &PageImage, role: ImageRole, ctx: &mut StageCtx)
        -> Result<EncodedImage, StageError>;
}

#[derive(Clone, Copy)]
pub enum ImageRole { Background, Foreground, Photo }
```

Codec-Decoder für Tests und Eingabe stehen in `tiu-compressed-pdf-codecs` als freie Funktionen (`ccitt::decode_g4`, `jbig2::decode_generic`), nicht als Traits, weil sie keine austauschbare Pipeline-Stufe sind.

### 4.5 Registry und Konfiguration

```rust
/// Factory: builds a stage from its own TOML/JSON parameter table.
pub type Factory<T> = fn(&serde_json::Value) -> Result<Box<T>, ConfigError>;

pub struct Registry {
    /* one BTreeMap<&'static str, Factory<dyn X>> per stage trait */
}

impl Registry {
    pub fn new() -> Self;
    pub fn add_binarizer(&mut self, name: &'static str, f: Factory<dyn Binarizer>);
    // … add_* for every stage trait
    pub fn names(&self) -> RegistryListing;  // for CLI `tiu-compressed-pdf list-stages` and GUI
    pub fn build_pipeline(&self, cfg: &Config) -> Result<Pipeline, ConfigError>;
}

/// Complete, versioned configuration. Every field has a default.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub version: u32,                 // schema version, starts at 1
    pub profile: Option<String>,      // informational
    pub working: WorkingConfig,       // dpi handling
    pub prefilter: StageConfig,
    pub binarizer: StageConfig,
    pub components: StageConfig,
    pub classifier: StageConfig,
    pub mask_refiner: Vec<StageConfig>,
    pub foreground: StageConfig,
    pub inpainter: StageConfig,
    pub background: BackgroundConfig, // scale factor, resampler
    pub mask_encoder: StageConfig,    // "auto" | "ccitt-g4" | "jbig2-generic" | "flate"
    pub image_encoder: ImageEncoderConfigs,
    pub pdf: PdfConfig,
}

/// `{ name = "sauvola", params = { window_mm = 2.5, k = 0.3 } }`
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StageConfig { pub name: String, #[serde(default)] pub params: serde_json::Value }
```

`serde_json::Value` als Parametercontainer ist bewusst gewählt: Jede Stufe parst ihre Parameter selbst in ein eigenes `#[serde(deny_unknown_fields)]`-Struct. Neue Stufen brauchen keine Änderung an `Config`.

Migration: `Config::load(text)` liest `version` und wendet Migrationsfunktionen `v1→v2→…` an. Alte Konfigurationen bleiben lesbar.

### 4.6 Pipeline, Debug, Fortschritt, Fehler

```rust
pub struct Pipeline { /* Box<dyn …> per stage + Config */ }

impl Pipeline {
    /// Pure function of (input, config): no globals, no clock, no RNG without seed.
    pub fn run_page(&self, input: PageInput, debug: &mut dyn DebugSink, cancel: &CancelToken)
        -> Result<MrcPage, PageError>;
    pub fn config(&self) -> &Config;
}

pub trait DebugSink {
    fn enabled(&self, stage: &str) -> bool;
    fn image(&mut self, stage: &str, name: &str, img: DebugImage<'_>);
    fn stats(&mut self, stage: &str, name: &str, value: serde_json::Value);
}
pub struct NoDebug;                // default, zero cost
pub enum DebugImage<'a> { Gray(ImageView<'a, 1>), Rgb(ImageView<'a, 3>), Bits(&'a Bitmap),
                          Components(&'a ComponentSet) }   // rendered as false-color PNG

#[derive(Clone, Default)]
pub struct CancelToken(/* Arc<AtomicBool> */);

/// Batch level (tiu-compressed-pdf-engine).
pub trait ProgressSink: Send + Sync {
    fn on_event(&self, ev: ProgressEvent);   // FileStarted, PageDone{..}, PageFailed{..}, FileDone{..}
}

#[derive(Debug, thiserror::Error)]
pub enum PageError {
    #[error("cancelled")] Cancelled,
    #[error("stage {stage} failed: {source}")] Stage { stage: &'static str, source: StageError },
    #[error("unsupported input: {0}")] Unsupported(String),
}
```

### 4.7 Ein- und Ausgabe (`tiu-compressed-pdf-engine`, `tiu-compressed-pdf-pdf`)

```rust
/// Anything that yields pages lazily (keeps memory bounded for large TIFFs/PDFs).
pub trait PageSource: Send {
    fn page_count(&self) -> Result<usize, InputError>;
    fn page(&mut self, index: usize) -> Result<PageInput, InputError>;
}

pub fn open_source(path: &Path) -> Result<Box<dyn PageSource>, InputError>;

/// Streaming PDF writer: pages are appended in order, file finished on `finish`.
pub struct PdfWriter<W: Write> { /* … */ }
impl<W: Write> PdfWriter<W> {
    pub fn new(out: W, cfg: &PdfConfig) -> Result<Self, PdfError>;
    pub fn add_page(&mut self, page: &MrcPage) -> Result<(), PdfError>;
    pub fn finish(self, meta: &DocumentMeta) -> Result<W, PdfError>;
}

pub struct Engine { /* Registry + Pipeline */ }
impl Engine {
    pub fn from_config(cfg: Config) -> Result<Self, ConfigError>;
    /// Processes a batch; one failing page or file never aborts the others.
    pub fn run_batch(&self, jobs: &[Job], progress: &dyn ProgressSink, cancel: &CancelToken)
        -> BatchReport;
}
```

---

## 5. Datenfluss der Pipeline

```mermaid
flowchart TD
  A[Eingabe: PNG / JPEG / TIFF / Bild-PDF] --> B[PageSource<br/>Seite dekodieren, DPI, Farbraum]
  B --> C{Normalisieren<br/>Alpha, 16 Bit, Gray-Erkennung,<br/>max_mask_dpi}
  C --> D[Prefilter optional]
  D --> E[Luminanz / Tintenkanal]
  E --> F[Binarizer<br/>Sauvola · Otsu · Niblack · Wolf]
  F --> G[ComponentExtractor<br/>Runs + Union-Find, Merkmale]
  G --> H[ComponentClassifier<br/>Text · LineArt · Image · Noise<br/>Bildregionen, PageKind]
  H --> K{PageKind}
  K -- Blank --> Z1[Leere Seite<br/>weiße MediaBox]
  K -- PhotoOnly --> Z2[ImageEncoder Photo<br/>JPEG ganze Seite]
  K -- Bilevel --> Z3[MaskEncoder<br/>Stencil schwarz]
  K -- Mixed --> M[MaskRefiner optional]
  M --> N[Maske 1 Bit volle Auflösung]
  N --> O[ForegroundBuilder<br/>Farbausbreitung + Downscale<br/>oder Farb-Stencils]
  N --> P[Inpainter<br/>Push-Pull unter dilatierter Maske]
  P --> Q[Resampler<br/>Hintergrund auf 1/3]
  Q --> R[ImageEncoder Background<br/>JPEG q≈40]
  O --> S[ImageEncoder Foreground<br/>JPEG oder Flate/Palette]
  N --> T[MaskEncoder<br/>auto: G4 / JBIG2 / Flate]
  R --> U[MrcPage<br/>Layer-Liste]
  S --> U
  T --> U
  Z1 --> U
  Z2 --> U
  Z3 --> U
  U --> V[PdfWriter<br/>Object Streams, Xref-Stream,<br/>Config als PieceInfo]
  V --> W[Ausgabe-PDF]
  F -.-> DBG[(DebugSink<br/>PNG + JSON je Stufe)]
  H -.-> DBG
  P -.-> DBG
  O -.-> DBG
```

Parallelisierung: `rayon` über Seiten aller Dateien eines Batches. Seiten einer Datei werden unabhängig berechnet und anschließend **in Seitenreihenfolge** an den `PdfWriter` gegeben (kleiner Reorder-Puffer). Ein Semaphor begrenzt die Zahl gleichzeitig verarbeiteter Seiten nach Speicherbudget (Default: Anzahl Kerne, max. so viele, dass ≈ 150 MB × n unter 50 % des RAM liegen). Innerhalb einer Seite wird im MVP nicht parallelisiert (einfacher, deterministisch); Vorder- und Hintergrund können später per `rayon::join` parallel laufen, ohne Schnittstellen zu ändern.

---

## 6. Algorithmusstufen im Detail

Alle Längenparameter werden in **Millimetern oder Punkten** konfiguriert und mit der DPI in Pixel umgerechnet. So funktioniert eine Konfiguration bei 200, 300 und 600 dpi gleich. Defaults gelten für das Profil „Standard“.

### 6.1 Laden und Normalisieren

- Dekodieren in `Gray8` oder `Rgb8`. Paletten-PNG → RGB oder Gray.
- **Graustufen-Erkennung:** Wenn bei RGB-Eingaben 99,9 % der Pixel `max(|R−G|,|G−B|,|R−B|) ≤ 6` haben, wird die Seite als Gray weiterverarbeitet (spart 30–40 % beim Hintergrund). Parameter `gray_tolerance = 6`, `gray_fraction = 0.999`.
- **Bilevel-Erkennung:** Quelle ist 1 Bit → direkt `PageKind::Bilevel`, keine Segmentierung.
- DPI: aus PNG `pHYs`, JPEG JFIF/EXIF, TIFF-Tags, bei PDF aus Bildgröße/MediaBox. Fallback 300 dpi + Warnung.
- `max_mask_dpi = 400`: Bei höheren Auflösungen wird mit ganzzahligem Faktor flächenmittelnd verkleinert.

### 6.2 Vorverarbeitung

- `none` (Default) · `median3` (3×3-Median, für verrauschte Scans) · später: Deskew, Entrasterung (Descreen per Tiefpass in Bildregionen), Randbeschnitt.

### 6.3 Segmentierung

**Tintenkanal:** Standard ist Luminanz `Y = (77R + 150G + 29B) >> 8`. Variante `min_channel` (Minimum aus R, G, B) erkennt farbigen Text auf hellem Grund besser, z. B. blaue Kugelschreiber-Unterschriften oder rote Stempel. Parameter `ink_channel = "luma" | "min"`, Default `"min"` für Farbseiten.

**Binarisierung** (alle über Integralbilder in O(1) pro Pixel; Quadratsummen in `u64`):

| Name | Formel | Parameter (Default) | Stärken / Schwächen |
|------|--------|---------------------|---------------------|
| `otsu` | globaler Schwellwert, max. Klassenvarianz | – | schnell; versagt bei Schatten und Verläufen |
| `niblack` | T = m + k·s | `window_mm = 2.5`, `k = −0.2` | viele Fehlpixel im leeren Hintergrund |
| `sauvola` **(Default)** | T = m · (1 + k·(s/R − 1)) | `window_mm = 2.5` (≈ 29 px bei 300 dpi), `k = 0.3`, `R = 128` | robust bei ungleichmäßiger Ausleuchtung; dünne helle Schrift kann ausbrechen |
| `wolf` | Wolf-Jolion, normiert auf min. Grauwert und max. s | `window_mm = 2.5`, `k = 0.5` | gut bei geringem Kontrast |

Zusätzlich eine **Kontrast-Untergrenze**: Pixel mit lokalem `s < s_min` (Default 8) gelten als Hintergrund. Das verhindert, dass Sauvola in fast leeren Flächen Rauschen erzeugt.

**Connected Components:** 8-Nachbarschaft. Zuerst zeilenweise Runs, dann Union-Find über überlappende Runs der Vorzeile (Pfadkompression, Union by Rank). Gespeichert wird eine Run-Label-Liste statt eines `u32`-Labelbilds (≈ 35 MB gespart bei A4/300 dpi). Pro Komponente:

- Bbox, Fläche, Füllgrad, Seitenverhältnis
- **Strichstärke**: `2 · Fläche / Randlänge` (Randlänge aus Runs), alternativ Distanztransformation (Variante für später)
- mittlere Farbe und Standardabweichung der Originalpixel unter der Komponente
- **Kontrast**: Differenz aus mittlerer Tintenluminanz und mittlerer Luminanz eines 2-px-Rings um die Bbox
- Anzahl Löcher (Euler-Zahl aus Runs)

**Klassifikation** (`rules`, Default; Schwellen in mm bei Umrechnung über DPI):

| Klasse | Regel (vereinfacht) |
|--------|---------------------|
| Noise | Fläche < `min_area_mm2 = 0.02` (≈ 3 px bei 300 dpi) **und** isoliert (kein Nachbar in 1 mm) |
| LineArt | Bbox-Länge > 15 mm **und** Strichstärke < 0,6 mm (Linien, Tabellenrahmen, Unterstreichungen) |
| Text | Höhe 0,8–25 mm, Strichstärke < 0,25·Höhe, Füllgrad 0,08–0,9, Kontrast ≥ 40, Farbabweichung < 35 |
| Image | alles Übrige mit Fläche > 4 mm² oder Farbabweichung ≥ 35 |

**Bildregionen:** Image-Komponenten werden um 1 mm dilatiert und zu Rechtecken vereinigt. Zusätzlich wird eine **Dichtekarte** auf 4×4-mm-Kacheln berechnet. Kacheln mit sehr vielen sehr kleinen Komponenten (Rasterpunkte gedruckter Fotos, > 40 Komponenten/Kachel bei Ø-Fläche < 6 px) werden als Bildregion markiert. Text-Komponenten **innerhalb** von Bildregionen werden aus der Maske entfernt, außer ihr Kontrast ist sehr hoch (Bildunterschriften in Fotos).

**PageKind:**

- `Blank`: Maske leer **und** Luminanz-Standardabweichung der Seite < 3 → leere Seite. Option `blank_pages = "keep" | "drop"` (Default keep).
- `PhotoOnly`: Textfläche < 0,2 % der Seite oder Bildregionen > 85 % der Seite.
- `Bilevel`: Quelle 1 Bit, oder 99,5 % der Pixel liegen nach Binarisierung nahe Schwarz/Weiß (Gray-Histogramm zweigipflig) **und** Tinte einfarbig.
- sonst `Mixed`.

### 6.4 Maske

- 1 Bit, volle Arbeitsauflösung, 1 = Tinte (Text + LineArt).
- `MaskRefiner` (Liste, in Reihenfolge):
  - `despeckle` – entfernt Komponenten < `max_px` (Default Archiv 0, Standard 2, Klein 4)
  - `smooth` – Majoritätsfilter 3×3 nur an Kantenpixeln (glättet Treppen, verkleinert G4/JBIG2-Ausgabe); nur „Maximal klein“
- **Codec-Auswahl** `mask_encoder = "auto"` (Default ab M5): kodiert mit G4 und JBIG2 Generic und nimmt den kleineren Stream (bei JBIG2 ≈ 10–25 % kleiner, aber ≈ 3× langsamer). Bis M5: G4, Fallback Flate.

**CCITT G4 (T.6):** Modi Pass, Horizontal (MH-Codes), Vertical V0/VR1–3/VL1–3, EOFB am Ende. PDF-Parameter: `/K -1 /Columns w /Rows h /BlackIs1 false /EncodedByteAlign false /EndOfBlock true`. Polarität: In G4 ist „schwarz“ die zu kodierende Farbe. Unsere Tinte wird als schwarz kodiert. Mit `BlackIs1 false` liefert der Decoder für Schwarz eine 0. Bei einer expliziten `/Mask` bedeutet 0 „wird gemalt“. Ergebnis: **Default-`/Decode [0 1]` ist korrekt.**

**JBIG2 Generic Region (T.88), eingebettetes PDF-Format** (ohne Datei-Header): Segmente *Page Information* (Typ 48), *Immediate Lossless Generic Region* (Typ 38), *End of Page* (49). MMR = 0, GBTEMPLATE 0 mit Standard-AT-Pixeln, TPGDON = 1 (überspringt identische Zeilen, viel Gewinn bei Weißraum). MQ-Arithmetikcoder nach Anhang E, Kontext 16 Bit. Polarität: JBIG2 kodiert 1 = schwarz; der PDF-Filter liefert die Werte unverändert, d. h. Tinte = 1 → **`/Decode [1 0]`** bei expliziter Maske bzw. bei `/ImageMask` ebenfalls `[1 0]`. Diese Polaritätsregeln werden in M1/M3/M5 je Viewer per Golden-Test verifiziert, bevor sie als fest gelten (siehe `docs/pdf-compat.md`).

**Flate:** 1 Bit gepackt, PNG-Predictor `Up` (Predictor 15 mit Auswahl pro Zeile), `miniz_oxide` Level 9 bzw. `zopfli` im Profil „Maximal klein“. Nur Fallback und Referenz.

### 6.5 Vordergrund

Zwei Strategien, Auswahl `foreground = "auto"` (Default):

1. **`palette_stencil`** – Farben der Text-Komponenten werden in RGB per deterministischem Median-Cut + 3 Iterationen k-Means (feste Startpunkte) auf `k ≤ max_colors` (Default 4) Cluster reduziert. Liegt der Farbfehler jeder Komponente unter `max_delta_e = 12` (ΔE76 in Lab, Tabelle statt `powf`), wird die Maske je Farbe aufgeteilt und jede Teilmaske als `/ImageMask`-Stencil mit `rg`-Füllfarbe gezeichnet. Ergebnis: **kein Vordergrundbild**, ideal für Briefe mit schwarzer/blauer Schrift. Die Farbe einer Komponente ist der Median ihrer *inneren* Pixel (Kantenpixel werden ignoriert, weil sie mit dem Hintergrund gemischt sind).
2. **`lowres_image`** – Für Seiten mit vielen Textfarben, Farbverläufen in Schrift oder farbigen Stempeln:
   - **Farbausbreitung (bleed):** Jedes Nicht-Tinte-Pixel erhält die Farbe der nächstgelegenen Tinte. Umsetzung über dieselbe Push-Pull-Pyramide wie beim Inpainting, nur mit vertauschter Maske. Dadurch entstehen keine harten Kanten, die JPEG teuer machen würden.
   - Verkleinern um `fg_scale = 1/4` (≈ 75 dpi bei 300 dpi), flächenmittelnd **nur über Tintenpixel** (gewichteter Mittelwert, sonst verblasst dünne Schrift).
   - Kodierung: JPEG q = 60, 4:2:0. Bei ≤ 16 Farben stattdessen indiziert + Flate (oft kleiner und ohne Artefakte).
   - Mit der vollen Maske als explizite `/Mask` kombiniert.

### 6.6 Hintergrund

- **Lochmaske:** Maske um `dilate_px` dilatiert (Default 1 bei 300 dpi, skaliert mit DPI). Grund: Kantenpixel der Schrift sind Mischfarben und würden sonst als „Halo“ im Hintergrund stehen bleiben.
- **Inpainting `pushpull` (Default):**
  1. *Push:* Pyramide aufbauen; jede Ebene ist der gewichtete Mittelwert der bekannten Pixel aus 2×2 Blöcken der darunterliegenden Ebene (Gewicht = Anzahl bekannter Pixel, `u16`).
  2. *Pull:* Von grob nach fein werden unbekannte Pixel aus der bilinear interpolierten gröberen Ebene gefüllt.
  
  Ergebnis: glatte Füllung, O(n), bei A4/300 dpi ≈ 60–120 ms. Variante `mean` (lokaler Mittelwert in Fenster, einfacher, schlechter bei großen Löchern). Später: Diffusion mit wenigen Jacobi-Iterationen auf der feinsten Ebene.
- **Verkleinern:** `bg_scale = 1/3` (≈ 100 dpi), flächenmittelnd. Profil Archiv 1/2, Maximal klein 1/4.
- **Kodierung:** JPEG, `quality` Standard 40 / Archiv 65 / Klein 25, 4:2:0, optimierte Huffman-Tabellen. Graustufenseiten → `DeviceGray`-JPEG.
- **Weißer-Hintergrund-Optimierung:** Ist der inpaintete Hintergrund zu > 98 % nahezu einfarbig (Abweichung ≤ 4), wird statt eines Bildes ein gefülltes Rechteck gezeichnet. Spart bei sauberen Briefen fast den gesamten Hintergrund.

### 6.7 Sonderfälle

| Fall | Ausgabe |
|------|---------|
| Blank | Seite ohne Inhalt (oder entfernt, je nach Option) |
| Bilevel | nur Maske als `/ImageMask` mit Füllfarbe Schwarz (G4/JBIG2) |
| PhotoOnly | ein JPEG der ganzen Seite, Qualität `photo_quality = 70`, Auflösung `photo_max_dpi = 200` |
| Mixed, Text einfarbig, Hintergrund weiß | Rechteck + Stencil: typischer Brief ≈ 15–40 KB |
| Mixed allgemein | Hintergrund-JPEG + Vordergrund (Stencils oder Bild mit `/Mask`) |

### 6.8 Profile (Übersicht)

| Parameter | Archiv | Standard | Maximal klein |
|-----------|--------|----------|----------------|
| Maskenbereinigung | aus | despeckle 2 | despeckle 4 + smooth |
| Masken-Codec | auto (verlustfrei) | auto | auto |
| bg_scale / JPEG-q | 1/2 / 65 | 1/3 / 40 | 1/4 / 25 |
| fg Strategie / max_colors | auto / 8 | auto / 4 | auto / 3 |
| fg_scale / JPEG-q | 1/3 / 75 | 1/4 / 60 | 1/6 / 45 |
| Flate | miniz 9 | miniz 9 | zopfli |
| Ziel (Brief, Farbe, 300 dpi) | 60–150 KB | 25–80 KB | 15–50 KB |

---

## 7. PDF-Objektstruktur einer MRC-Seite

PDF 1.5 (wegen Object Streams und Xref-Streams; JBIG2 braucht 1.4). Alle Dictionaries ohne Stream (Catalog, Pages, Page, Resources, Info) landen in **einem Object Stream** pro Dokument-Chunk (max. 100 Objekte). Bild-XObjects und Content Streams sind Streams und stehen direkt in der Datei. Die Datei endet mit einem **Cross-Reference-Stream** (Flate, `/W [1 3 1]` bzw. größer bei Bedarf, PNG-Predictor 12).

Beispiel: Seite A4, 300 dpi Scan (2480×3508 px), Hintergrund 1/3 (827×1170), Vordergrund als Bild 1/4 (620×877) mit JBIG2-Maske, plus ein schwarzer Text-Stencil:

```
%PDF-1.5
%âãÏÓ

% --- Object Stream ---------------------------------------------------
10 0 obj << /Type /ObjStm /N 4 /First 24 /Filter /FlateDecode /Length … >>
stream                                             % enthält Objekte 1, 2, 3, 9
  1 0 obj << /Type /Catalog /Pages 2 0 R
             /PieceInfo << /TIUCompressedPDF << /LastModified (D:…)
                                             /Private 20 0 R >> >> >>
  2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >>
  3 0 obj << /Type /Page /Parent 2 0 R
             /MediaBox [0 0 595.2 841.92]          % 2480/300*72 × 3508/300*72
             /Resources << /XObject << /Bg 5 0 R /Fg 6 0 R /M1 8 0 R >> >>
             /Contents 11 0 R >>
  9 0 obj << /Producer (mrc 0.1.0) >>              % /Info, deterministisch
endstream
endobj

% --- Content Stream der Seite ----------------------------------------
11 0 obj << /Length … /Filter /FlateDecode >>
stream
q 595.2 0 0 841.92 0 0 cm /Bg Do Q        % 1) Hintergrund
q 595.2 0 0 841.92 0 0 cm /Fg Do Q        % 2) Vordergrund, sichtbar nur wo Maske
q 0 0 0 rg 595.2 0 0 841.92 0 0 cm /M1 Do Q   % 3) Stencil schwarz (Variante)
% später möglich: BT 3 Tr … ET   (unsichtbare OCR-Textschicht)
endstream

% --- Hintergrund -----------------------------------------------------
5 0 obj << /Type /XObject /Subtype /Image /Width 827 /Height 1170
           /ColorSpace /DeviceRGB /BitsPerComponent 8
           /Interpolate true /Filter /DCTDecode /Length … >>
stream …JPEG… endstream

% --- Vordergrund mit expliziter Maske --------------------------------
6 0 obj << /Type /XObject /Subtype /Image /Width 620 /Height 877
           /ColorSpace /DeviceRGB /BitsPerComponent 8
           /Filter /DCTDecode /Mask 7 0 R /Length … >>
stream …JPEG… endstream

7 0 obj << /Type /XObject /Subtype /Image /Width 2480 /Height 3508
           /ImageMask true /BitsPerComponent 1
           /Decode [1 0]                       % JBIG2: 1 = Tinte → wird gemalt
           /Filter /JBIG2Decode /Length … >>
stream …JBIG2 embedded (PageInfo, GenericRegion, EndOfPage)… endstream

% --- Alternative: Stencil (einfarbiger Text) mit CCITT G4 -------------
8 0 obj << /Type /XObject /Subtype /Image /Width 2480 /Height 3508
           /ImageMask true /BitsPerComponent 1
           /Filter /CCITTFaxDecode
           /DecodeParms << /K -1 /Columns 2480 /Rows 3508 /BlackIs1 false >>
           /Length … >>                         % /Decode [0 1] (Default)
stream …G4… endstream

% --- Konfiguration als App-Daten (PieceInfo) -------------------------
20 0 obj << /Length … /Filter /FlateDecode >>
stream {"version":1,"profile":"standard", … } endstream

% --- Xref-Stream -----------------------------------------------------
30 0 obj << /Type /XRef /Size 31 /W [1 3 2] /Index [0 31]
            /Root 1 0 R /Info 9 0 R /ID [<sha256-präfix> <sha256-präfix>]
            /Filter /FlateDecode /DecodeParms << /Predictor 12 /Columns 6 >>
            /Length … >>
stream … endstream
startxref
…
%%EOF
```

(Die Objektnummern im Pseudocode sind illustrativ; im echten Writer werden sie fortlaufend vergeben.)

Designentscheidungen:

- **Explizite `/Mask` statt `/SMask`:** `/Mask` (PDF 1.3) ist ein harter 1-Bit-Stencil, darf eine **andere Auflösung** als das Bild haben und kann CCITT/JBIG2 nutzen. `/SMask` ist ein Graustufen-Softmask (PDF 1.4, Transparenzmodell), langsamer zu rendern und in älteren Viewern fehleranfälliger. → ADR-0005.
- **Mehrere Stencils statt eines Vordergrundbilds**, wenn die Textfarben clustern (siehe 6.5).
- **`/Interpolate true`** am Hintergrund: Acrobat und Vorschau glätten das niedrig aufgelöste Bild. pdf.js ignoriert es; tolerierbar.
- **Determinismus:** Keine `CreationDate`/`ModDate`, außer per Option (`--date` bzw. `SOURCE_DATE_EPOCH`). `/ID` = SHA-256 über den Inhalt aller Objekte (erste 16 Byte, beide Einträge gleich).
- **Erweiterbarkeit:** Ressourcen-Dictionary und Content-Stream werden aus der Layer-Liste erzeugt; ein späterer `PageLayer::Text` fügt `/Font`-Ressourcen und `BT … ET`-Blöcke hinzu. PDF/A braucht später XMP-Metadaten, OutputIntent mit ICC-Profil und `/ID`; Writer hat dafür Haken in `meta.rs`.
- **Großdokumente:** Seiten werden direkt nach Fertigstellung geschrieben (Streaming). Nur die kleinen Dictionaries für den Object Stream und die Offsets bleiben bis `finish` im Speicher.

---

## 8. Evaluationskonzept

### 8.1 Testkorpus

```
corpus/
├── README.md               # wie man Scans hinzufügt, Lizenzhinweise
├── manifest.toml           # pro Datei: Kategorie, dpi, Herkunft, Lizenz, Notizen, Tags
├── synthetic/              # durch `cargo xtask corpus-gen` erzeugt, deterministisch
├── letters/                # Briefe, einfarbiger Text, Logo
├── invoices/               # Rechnungen mit Farbe, Stempeln, Tabellen
├── forms/                  # Formulare mit Linien, Kästchen, Handschrift
├── photos/                 # Seiten mit Fotos und Rastertext
├── poor_scans/             # schief, Schatten, vergilbt, niedrige dpi, JPEG-Artefakte
├── bw/                     # 1-Bit-Scans, Fax-artige Seiten
├── pdf_inputs/             # Bild-PDFs mit DCT, Flate, CCITT, Strips
└── private/                # .gitignore — eigene, nicht weitergebbare Scans
```

- **Synthetische Seiten** (Text in mehreren Größen und Farben auf Verläufen, Linien, Fotos aus freien Quellen, simuliertes Rauschen/Schatten): reproduzierbar, mit bekannter Ground-Truth-Maske. Damit lässt sich die Segmentierung direkt messen (Pixel-F1 gegenüber der Wahrheit).
- **Reale Scans:** von dir, je Kategorie mind. 5 Seiten, Zielgröße des Korpus ≈ 60–100 Seiten.
- **Eigene Scans ergänzen:** Datei in den passenden Ordner (oder `private/`) legen, `cargo xtask corpus-add <datei> --category invoices` schreibt den Manifest-Eintrag (dpi, Hash). Nicht-öffentliche Dateien bleiben in `private/` und werden von CI übersprungen, aber lokal mitgemessen.
- Optional für Binarisierung: DIBCO-Datensätze mit Ground Truth (Lizenz vor Aufnahme prüfen, nur lokal).

### 8.2 Metriken (je Seite und je Stufe)

| Metrik | Definition |
|--------|------------|
| Dateigröße | Bytes gesamt und aufgeteilt: Maske, Vordergrund, Hintergrund, Overhead |
| Kompressionsfaktor | gegenüber Eingabedatei, Referenz-JPEG q85 und Rohdaten (siehe F2) |
| PSNR, SSIM | auf Luminanz, SSIM mit 11×11-Gauß-Fenster (σ = 1,5); jeweils gesamt, in **Textregionen** (Bbox der Text-Komponenten, dilatiert) und in **Bildregionen** |
| Kantenschärfe der Maske | Mittlere Gradientenstärke des Originals auf der Maskenkontur geteilt durch die maximal erreichbare (Kontur im Gradientenmaximum = 1,0) und Kanten-F1 gegenüber einem Sobel-Kantenbild |
| Segmentierungsgüte (nur synthetisch) | Pixel-Precision/Recall/F1 der Maske gegen Ground Truth |
| Laufzeit | je Stufe (monotone Uhr nur im Harness, nicht in der Pipeline), Seiten/s im Batch |
| Speicher | Spitzenallokation je Seite über Zähl-Allokator (`GlobalAlloc`-Wrapper in `tiu-compressed-pdf-eval`) |

**Rekonstruktion:** Für die Qualitätsmetriken wird die Seite nicht über einen PDF-Renderer gerendert, sondern mit unseren eigenen Decodern aus den Ebenen zusammengesetzt (`tiu-compressed-pdf-eval::reconstruct`): Hintergrund bilinear hochskalieren, Vordergrund/Stencils durch die Maske darüberlegen. Das entspricht der PDF-Semantik. Optional (wenn `hayro` sich bewährt) zusätzlich echtes Rendering zur Gegenprobe.

### 8.3 Werkzeuge

```
tiu-compressed-pdf-eval run    --config profiles/standard.toml --corpus corpus/ --out results/std/
tiu-compressed-pdf-eval ab     results/A/ results/B/ --report ab.md
tiu-compressed-pdf-eval check  results/new/ --baseline corpus/baseline.json
tiu-compressed-pdf-eval debug  datei.png --config … --out debug/      # alle Zwischenbilder + JSON
```

- Ausgabe von `run`: `pages.csv`, `pages.json`, `summary.json` (geometrische Mittel je Kategorie).
- **A/B-Report** (Markdown + CSV): je Kategorie Größenänderung (geometrisches Mittel), ΔSSIM Text/Bild, Δ Laufzeit; Liste der 10 Seiten mit der größten Verschlechterung inkl. Pfad zu den Debug-Bildern; Gesamturteil „besser / schlechter / gemischt“ nach festen Regeln.
- **Regression (`check`, in CI):** schlägt fehl, wenn gegenüber `baseline.json`
  - Gesamtgröße um mehr als 1 % steigt,
  - Text-SSIM einer Kategorie um mehr als 0,005 fällt oder eine einzelne Seite um mehr als 0,02,
  - Masken-F1 (synthetisch) um mehr als 0,01 fällt,
  - Laufzeit um mehr als 20 % steigt (nur auf dediziertem Benchmark-Rechner, sonst Warnung).
  
  Eine bewusste Verschlechterung wird mit `--update-baseline` plus Begründung im Commit festgeschrieben.

### 8.4 Akzeptanzkriterien für Version 1

| Kriterium | Zielwert |
|-----------|----------|
| Kompressionsfaktor gegenüber Referenz-JPEG q85, Kategorie letters/invoices/forms | Median ≥ 10×, „Maximal klein“ ≥ 15× |
| Text-SSIM (Standard) | ≥ 0,90 Median, keine Seite < 0,80 |
| Masken-F1 synthetisch | ≥ 0,95 |
| Viewer-Kompatibilität | alle Golden-PDFs korrekt in Acrobat Reader, Firefox/pdf.js, Okular, Evince, macOS Vorschau (manuelle Checkliste + Screenshots in `docs/pdf-compat.md`) |
| Laufzeit, A4 300 dpi Farbe, Standard | ≤ 1,0 s/Seite auf einem Kern (Ryzen 7000 / Apple M2-Klasse), ≥ 6 Seiten/s mit 8 Kernen |
| Laufzeit 1-Bit-Seite | ≤ 0,15 s/Seite |
| Speicher | ≤ 200 MB Spitze pro gleichzeitig verarbeiteter Seite |
| Robustheit | kein Panic über das gesamte Korpus + 24 h Fuzzing pro Parser ohne Fund |
| Determinismus | zweimal laufen = identische SHA-256 aller Ausgaben, auch mit 1 vs. 16 Threads |

Zeitbudget pro Seite (Standard, ein Kern, Richtwerte): Laden 80 ms · Tintenkanal 10 ms · Sauvola 90 ms · CC + Merkmale 100 ms · Klassifikation 30 ms · Vordergrund 80 ms · Inpainting 120 ms · Downscale 30 ms · JPEG 40 ms · G4 50 ms · (JBIG2 150 ms) · PDF 10 ms.

### 8.5 Tests

- **Unit-Tests** in jeder Stufe (kleine handgebaute Bitmaps).
- **Codec-Roundtrips:** Encoder → eigener Decoder → bitgleich; zusätzlich Cross-Check gegen `fax` (G4) und ggf. `hayro-jbig2`. Property-Tests mit `proptest` (Zufallsbitmaps aller Größen 1×1 bis 3000×40, leere/volle/Schachbrett/Einzelpixel am Rand).
- **Golden-Files:** `insta`-Snapshots der PDF-Objektstruktur (ohne Binärdaten, mit Hashes) für je eine Seite pro Sonderfall; Parsen der Ausgabe mit `lopdf` als unabhängige Strukturprüfung.
- **Fuzzing:** Ziele `pdf_read`, `tiff_read`, `g4_decode`, `jbig2_decode`, `config_parse`.
- **Determinismustest** in CI: Korpus-Teilmenge mit 1 und mit N Threads, Hash-Vergleich.
- Lints: `#![forbid(unsafe_code)]` in allen Crates außer explizit begründeten SIMD-Modulen später; `clippy::unwrap_used`, `clippy::panic`, `clippy::indexing_slicing` (nur in Hot-Paths per `#[allow]` mit Begründung) als `deny` in Bibliothekscrates.

---

## 9. Meilensteinplan

Aufwand in Personentagen (PT), Kalenderwochen bei Vollzeit einer Person. Jeder Meilenstein endet mit einer prüfbaren Abnahme, die ich dir vorführe.

### M1 – Fundament: erstes gültiges MRC-PDF per CLI (≈ 12 PT, 2,5 Wochen)

- Workspace, `rust-toolchain.toml`, Lints, `cargo-deny`, CI-Skript, `git init`.
- `tiu-compressed-pdf-core`: Bildtypen, Bitmap, Config v1, Traits, Registry, Pipeline-Gerüst, `DebugSink`, Fehler.
- `tiu-compressed-pdf-io`: PNG, JPEG, TIFF (Mehrseiten).
- Platzhalter-Stufen: `otsu`-Binarisierung, alles dunkle = Maske, `mean`-Inpainting, `lowres_image`-Vordergrund.
- `tiu-compressed-pdf-codecs`: Flate (+ Predictor) für Masken, JPEG über `jpeg-encoder`.
- `tiu-compressed-pdf-pdf::write`: Object Streams, Xref-Stream, explizite `/Mask`, `/ImageMask`-Stencil, PieceInfo.
- `tiu-compressed-pdf-cli`: `tiu-compressed-pdf compress in.png -o out.pdf --profile standard`, `--debug-dir`.
- ADRs 0001–0006, `ARCHITECTURE.md`-Gerüst.

**Abnahme:** Für 5 Testbilder entsteht je ein PDF, das in allen fünf Viewern korrekt aussieht. `lopdf` parst es. Gleiches Ergebnis bei zwei Läufen (Hash). Golden-Test für die Struktur ist grün. Polarität (`/Decode`) ist pro Viewer dokumentiert.

### M2 – Segmentierung, Inpainting, Evaluations-Harness (≈ 17 PT, 3,5 Wochen)

- Binarisierer `sauvola`, `niblack`, `wolf`; Integralbilder.
- CC (Runs + Union-Find), Merkmale, regelbasierte Klassifikation, Bildregionen, `PageKind` mit Sonderfällen.
- `pushpull`-Inpainting, Dilatation, Weißer-Hintergrund-Optimierung, Farbausbreitung, `palette_stencil`.
- `tiu-compressed-pdf-eval`: Rekonstruktion, PSNR/SSIM, Kantenmetrik, Masken-F1, Zähl-Allokator, `run`/`ab`/`check`/`debug`, CSV/JSON/Markdown.
- Korpus-Struktur, `xtask corpus-gen` für synthetische Seiten, erste Baseline.
- Bild-PDF-Eingabe (DCT, Flate, Lzw; CCITT folgt mit M3).
- `ALGORITHMS.md` erste Fassung.

**Abnahme:** `tiu-compressed-pdf-eval run` über das Korpus erzeugt einen Report. Masken-F1 synthetisch ≥ 0,93. Median-Faktor gegenüber Referenz-JPEG ≥ 8× bei Briefen (G4 fehlt noch). A/B-Report Otsu vs. Sauvola zeigt nachvollziehbar den Unterschied.

### M3 – CCITT G4 (≈ 7 PT, 1,5 Wochen)

- G4-Encoder und -Decoder, G3-1D/2D-Decoder für Eingaben, Tabellen generiert und geprüft.
- Roundtrip-, Property- und Cross-Tests gegen `fax`, Fuzz-Ziel.
- CCITT-Eingabe aus TIFF und Bild-PDF.
- Bilevel-Seiten → Stencil mit G4.

**Abnahme:** 10 000 Zufallsbitmaps + Korpus bitgleich im Roundtrip. G4-Masken ≥ 40 % kleiner als Flate-Masken (Median). 1-Bit-Seite ≤ 0,15 s. Viewer-Matrix grün.

### M4 – Einfache GUI (≈ 3,5 PT, 1 Woche)

- eframe-Fenster mit Button „Dateien laden…“ (`rfd`, unter Linux über das xdg-Portal, Mehrfachauswahl). Kein Drag & Drop in diesem Meilenstein.
- Ausgabe `name-compressed.pdf` neben dem Original (Namensschema siehe Kopf des Plans).
- Hintergrund-Worker über `tiu-compressed-pdf-engine`. Pro Datei eine Statuszeile: wartet / läuft (Seite x/y) / fertig mit Größe und Faktor / Fehler. Ein Button bricht alles ab (`CancelToken`).
- Button „Einstellungen“: Dialog mit Profilwahl und einer aus der Config erzeugten Parameterliste, Laden/Speichern als TOML. Die Einstellungen werden im Konfigurationsordner des Nutzers gespeichert (`~/.config/tiu-compressed-pdf/settings.toml` bzw. Plattformäquivalent, ohne Zusatz-Crate).

**Abnahme:** 20 Dateien auf einmal geladen → 20 `-compressed.pdf` daneben, unter Wayland und X11 (CachyOS). Abbruch reagiert < 0,5 s, Fenster bleibt flüssig. Geänderte Einstellungen wirken beim nächsten Drop und bleiben nach Neustart erhalten. Baubar unter Windows und macOS.

### M5 – JBIG2 Generic, Profile, Batch, Feinschliff (≈ 14 PT, 3 Wochen)

- MQ-Coder, Generic Region Template 0–3, TPGDON, eingebettetes PDF-Format, eigener Decoder, Cross-Test.
- `mask_encoder = "auto"`.
- Profile final abstimmen (über A/B-Reports), Batch-Robustheit (defekte Dateien, gemischte Formate), Ausgabe-Namensschema, Überschreibschutz.
- `zopfli` für „Maximal klein“, Speicherbudget/Semaphor, Performance-Feinschliff gegen Zeitbudget.
- Doku komplett: `ARCHITECTURE.md`, `ALGORITHMS.md`, `OPTIMIZATION_GUIDE.md`, Rustdoc, ADRs.
- Release-Builds: CLI statisch (musl), GUI für Linux/Windows/macOS.

**Abnahme:** Alle Akzeptanzkriterien aus 8.4 erfüllt bzw. Abweichungen begründet. JBIG2-Masken im Median ≥ 10 % kleiner als G4.

**Gesamt:** ≈ 54 PT ≈ 11 Wochen, plus ≈ 15 % Puffer.

### Später (vorbereitet, nicht umgesetzt)

Drag & Drop in der GUI (Wayland-Stand von winit dann prüfen, siehe R7), JBIG2 Text Region mit verlustfreiem Symbol-Matching (nur exakte Symbole), JPEG 2000 für den Hintergrund, PDF/A-2b, Deskew, Entrasterung, Randbeschnitt, SIMD in Binarisierung/Downscale/Inpainting, ML-basierter Klassifikator als weitere `ComponentClassifier`-Variante, OCR-Textschicht (separat).

---

## 10. Risiken und Gegenmaßnahmen

| # | Risiko | Wahrscheinlichkeit / Wirkung | Gegenmaßnahme |
|---|--------|------------------------------|---------------|
| R1 | **Segmentierungsqualität** reicht nicht an IRIS heran (Halos, verlorene dünne Schrift, Rasterfotos als Text) | hoch / hoch | Früh messbar machen (M2: synthetische Ground Truth, Text-SSIM), mehrere Binarisierer, Dichtekarte für Raster, A/B-Harness für schnelle Iteration; Schnittstelle offen für spätere ML-Klassifikatoren |
| R2 | **Viewer-Inkompatibilität** (Polarität `/Decode`, JBIG2 in `/Mask`, Masken mit anderer Auflösung, Object Streams in alten Viewern) | mittel / hoch | Viewer-Matrix ab M1, Golden-PDFs pro Sonderfall, konservative Defaults (PDF 1.5, `/Mask` statt `/SMask`), Fallback-Option `--compat` ohne Object Streams |
| R3 | **Aufwand eigener Codecs** (G4-Tabellenfehler, JBIG2-MQ-Details) | mittel / mittel | Roundtrip + Cross-Decoding mit unabhängigen Crates, Property-Tests, Fuzzing; JBIG2 erst in M5, G4 reicht für V1 |
| R4 | **Determinismus** bricht durch Floats, Hash-Map-Reihenfolge oder Parallelität | mittel / mittel | Regeln aus F6, nur `BTreeMap`/sortierte `Vec`, Ergebnisreihenfolge per Index, CI-Test 1 vs. N Threads und zwei Plattformen |
| R5 | **Laufzeit/Speicher** bei 600-dpi-Scans oder 500-Seiten-PDFs | mittel / mittel | Streaming-Writer, lazy `PageSource`, Run-Labels statt Labelbild, Speicherbudget-Semaphor, `max_mask_dpi` |
| R6 | **Bild-PDF-Eingaben** sind vielfältiger als gedacht (Strips, Inline-Images, Indexed/ICC/CMYK, SMask, JBIG2/JPX) | hoch / mittel | Klarer Umfang (F3), saubere Fehlermeldung je Seite, Korpus `pdf_inputs/`, Fuzzing des Readers |
| R7 | **Wayland Drag & Drop** fehlt in winit (betrifft erst die spätere Drop-Erweiterung) | mittel / niedrig | V1 nutzt nur den Dateidialog. Bei der Drop-Erweiterung zuerst den winit-Stand prüfen; notfalls unter Wayland per XWayland starten |
| R8 | **Verlustbehaftete Artefakte** (z. B. Despeckle entfernt Punkte von i/Komma) | mittel / mittel | Despeckle nur isolierte Komponenten, im Archiv-Profil aus, Text-SSIM- und Kantenmetrik in der Regression |
| R9 | **Abhängigkeits-Drift** (Lizenzwechsel, Wartungsende, z. B. `lopdf`) | niedrig / mittel | `cargo-deny`, Versionen fixiert, jede Crate hinter eigenem Trait/Modul, Alternativen in Abschnitt 2 dokumentiert |
| R10 | **Patentfragen** (JBIG2/MRC-Patente sind nach meinem Kenntnisstand abgelaufen) | niedrig / mittel | Vor einer kommerziellen Veröffentlichung juristisch prüfen lassen; kein Teil der technischen Planung |

---

## Anhang A: Beispielkonfiguration (`profiles/standard.toml`)

```toml
version = 1
profile = "standard"

[working]
default_dpi = 300
max_mask_dpi = 400
gray_tolerance = 6

[prefilter]
name = "none"

[binarizer]
name = "sauvola"
params = { window_mm = 2.5, k = 0.3, r = 128, min_stddev = 8, ink_channel = "min" }

[components]
name = "runs-unionfind"

[classifier]
name = "rules"
params = { text_height_mm = [0.8, 25.0], max_color_stddev = 35, min_contrast = 40, halftone_tile_mm = 4.0 }

[[mask_refiner]]
name = "despeckle"
params = { max_px = 2 }

[foreground]
name = "auto"
params = { max_colors = 4, max_delta_e = 12, fg_scale = 0.25, jpeg_quality = 60 }

[inpainter]
name = "pushpull"
params = { dilate_mm = 0.085 }

[background]
scale = 0.3333
resampler = "area"
flat_threshold = 4

[mask_encoder]
name = "auto"          # bis M5 effektiv "ccitt-g4"

[image_encoder.background]
name = "jpeg"
params = { quality = 40, subsampling = "420" }

[image_encoder.photo]
name = "jpeg"
params = { quality = 70, max_dpi = 200 }

[pdf]
version = "1.5"
object_streams = true
embed_config = true
blank_pages = "keep"
```

## Anhang B: Geplante Dokumente und ADRs

- `docs/adr/0001-workspace-and-crate-boundaries.md` (inkl. `tiu-compressed-pdf-io`, `tiu-compressed-pdf-engine`)
- `0002-pure-rust-dependency-policy.md` (Crate-Liste, cargo-deny)
- `0003-gui-egui.md`
- `0004-own-pdf-writer-lopdf-reader.md`
- `0005-explicit-mask-over-smask.md`
- `0006-determinism-rules.md`
- `0007-bitmap-polarity-and-layout.md`
- `0008-config-schema-and-registry.md`
- `0009-mask-codec-selection.md` (M3/M5)

`OPTIMIZATION_GUIDE.md` wird pro Stufe eine Tabelle „relevante Dateien / Trait / Tests / Benchmark-Befehl / Metrik, die sich verbessern soll“ enthalten. Damit kann ein Modell mit begrenztem Kontext z. B. nur `crates/tiu-compressed-pdf-segment/src/binarize/` + `crates/tiu-compressed-pdf-core/src/stage.rs` + den Guide lesen und eine neue Binarisierung bauen, registrieren und per `tiu-compressed-pdf-eval ab` bewerten.
