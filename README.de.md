# TIU Compressed PDF

*TIU = „Tools I Use“.*

**Advanced Smart MRC Compression für gescannte Dokumente: PDFs 10–50× kleiner, Text bleibt scharf, Farben, Stempel und Fotos bleiben erhalten. Kostenlos, Open Source und offline.**

[![Release](https://img.shields.io/github/v/release/Marduk4all/tiu-compressed-pdf)](https://github.com/Marduk4all/tiu-compressed-pdf/releases/latest)
[![CI](https://github.com/Marduk4all/tiu-compressed-pdf/actions/workflows/ci.yml/badge.svg)](https://github.com/Marduk4all/tiu-compressed-pdf/actions/workflows/ci.yml)
[![Lizenz: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#lizenz)
![Plattformen](https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-lightgrey)

[English](README.md) · **Deutsch**

Gescannte Briefe, Rechnungen und Formulare haben schnell mehrere Megabyte pro Seite. Der übliche Weg zum Verkleinern – Auflösung senken und als JPEG speichern – macht den Text unscharf, lange bevor die Datei klein ist. TIU Compressed PDF nutzt stattdessen **Mixed Raster Content (MRC, ITU-T T.44)**: Jede Seite wird analysiert und in Ebenen zerlegt.

- **Textebene:** eine scharfe 1-Bit-Maske in voller Auflösung, **verlustfrei** komprimiert mit JBIG2 oder CCITT G4.
- **Textfarben:** Schwarz, blaue Tinte, rote Stempel – als klare Flächenfarben, ohne verwaschene Ränder.
- **Hintergrund:** Papier, Fotos und Logos ohne Text, in reduzierter Auflösung als JPEG.

Das Ergebnis sieht aus wie der Scan, ist aber nur ein Bruchteil so groß. Deine Dokumente verlassen deinen Rechner nicht.

<p align="center">
  <img src="docs/images/comparison-de.png" alt="Vergleich bei gleicher Dateigröße von etwa 45 KB: Original-Scan, Standardverfahren (150 dpi, JPEG-Qualität 6, verwaschener Text mit Blockartefakten) und TIU Compressed PDF (scharfer Text, saubere Tabelle, farbiger Stempel)">
</p>

<p align="center">
  <img src="docs/images/gui-start-de.png" width="420" alt="TIU Compressed PDF: großes Ablagefeld und Profilauswahl">
  <img src="docs/images/gui-result-de.png" width="420" alt="TIU Compressed PDF nach dem Komprimieren mehrerer Dateien: Größe vorher und nachher und Faktor je Datei">
</p>

<p align="center">
  <a href="https://github.com/Marduk4all/tiu-compressed-pdf/releases/latest"><b>⬇ Neueste Version herunterladen</b></a> ·
  <a href="https://marduk4all.github.io/tiu-compressed-pdf/de/">Website</a> ·
  <a href="docs/ANLEITUNG.md">Bedienungsanleitung</a> ·
  <a href="#schnellstart">Schnellstart</a>
</p>

---

## Ergebnisse

| Dokument | Original | TIU Compressed PDF (`standard`) | Faktor |
|---|---|---|---|
| Fiktiver Beispielbrief ([docs/sample](docs/sample/sample-scan.jpg)), A4, 300 dpi, Farbe | 2,1 MB (JPEG) | 47 KB | 46× |
| Echtes gescanntes PDF mit 9 Seiten (Briefe, Formulare) und OCR-Textschicht, 300 dpi, Farbe | 3,0 MB | 373 KB, weiterhin durchsuchbar | 8× |

Bei **gleicher Dateigröße** wie TIU Compressed PDF schafft das Standardverfahren nur 150 dpi mit JPEG-Qualität 6. Die übliche Voreinstellung „150 dpi, JPEG 60“ braucht **134 KB** – fast das Dreifache – und der Text ist trotzdem weicher. Gemessen mit [`tiu-compressed-pdf-eval`](#für-entwickler): Text-SSIM 0,75 (Standard) gegenüber 0,89 (TIU Compressed PDF).

## Einsatzbereiche

- **Archiv und Ablage:** gescannte Briefe, Verträge und Rechnungen klein halten, ohne an Lesbarkeit zu verlieren.
- **E-Mail- und Upload-Grenzen:** mehrseitige Scans verschicken, die sonst abgelehnt würden (Grenzen von 5–10 MB).
- **Dokumentenmanagement:** kleinere Dateien, schnellere Suche und Sicherung.
- **Handy- und Flachbettscans:** JPEG, PNG, TIFF (mehrseitig) oder gescannte PDFs rein, ein kompaktes PDF raus.

## Funktionen

- **Intelligente Segmentierung:** Text, Linien und Tabellen kommen in die scharfe Textebene; Fotos, Logos und durchscheinende Rückseiten bleiben im Hintergrund.
- **Verlustfreier Text:** JBIG2 Generic Region (arithmetische Kodierung) oder CCITT G4 – keine Symbolersetzung, Ziffern können nie vertauscht werden.
- **Farben bleiben:** Textfarben werden zu wenigen Flächenfarben zusammengefasst (z. B. schwarzer Text, blaue Unterschrift, roter Stempel).
- **Textschicht bleibt:** Hat ein gescanntes PDF bereits eine Textschicht (OCR), wird sie unsichtbar übernommen – das Ergebnis bleibt durchsuchbar und Text lässt sich kopieren.
- **Fünf Profile:** `archive`, `standard`, `smallest`, `ultra`, `extreme` – dazu jeder Parameter in den Einstellungen.
- **Stapelverarbeitung:** viele Dateien oder ganze Ordner ablegen; aus jeder wird `<Name>-compressed.pdf` neben dem Original. Originale werden nie verändert oder überschrieben.
- **Drag & Drop auf das Programm-Icon** (Finder/Dock) oder ins Fenster.
- **Deterministisch und offline:** gleiche Eingabe, gleiches Ergebnis, Byte für Byte. Kein Konto, kein Upload, keine Telemetrie.
- **Reines Rust:** ein Programm pro Plattform, kein Ghostscript, keine externen Werkzeuge.

## Profile

| Profil | Beispielbrief | Einsatz |
|---|---|---|
| `archive` | 61 KB | beste Bildqualität |
| `standard` (Vorgabe) | 47 KB | ausgewogen |
| `smallest` | 37 KB | stärker komprimiert |
| `ultra` | 34 KB | scharfer Text, gröbere Bilder |
| `extreme` | 19 KB | kleinste Dateien, Text etwas rauer (arbeitet mit 150 dpi) |

## Schnellstart

1. [Herunterladen](https://github.com/Marduk4all/tiu-compressed-pdf/releases/latest) und entpacken. Unter macOS **TIU Compressed PDF.app** in den Programme-Ordner ziehen und einmal freigeben, siehe [macOS: erster Start](#macos-erster-start).
2. PDFs, Bilder oder Ordner ins Fenster (oder auf das Programm-Icon) ziehen oder **Dateien laden …** wählen.
3. Fertig: Aus `brief.pdf` wird `brief-compressed.pdf` im selben Ordner.

| Dein Rechner | Dateiname endet auf |
|---|---|
| Mac (jedes Modell) | `-macos.tar.gz` |
| Windows 10/11 (Intel/AMD) | `-windows-x64.zip` |
| Windows 11 auf ARM | `-windows-arm64.zip` |
| Linux-Desktop | `-linux-x64.tar.gz` |
| Linux-Server / Docker, nur Kommandozeile | `-linux-x64-cli-only.tar.gz` |

### macOS: erster Start

Die Programme sind nicht von Apple notarisiert (keine kostenpflichtige Entwicklersignatur), deshalb blockiert macOS sie beim ersten Start. Gib die App einmal frei, auf einem der beiden Wege:

- **Systemeinstellungen** (ab macOS 15): App öffnen und die Warnung mit *Fertig* schließen. Dann *Systemeinstellungen → Datenschutz & Sicherheit* öffnen, neben dem Hinweis zu TIU Compressed PDF auf *Dennoch öffnen* klicken und mit Passwort oder Touch ID bestätigen. Bis macOS 14: Rechtsklick auf die App → *Öffnen* → *Öffnen*.
- **Terminal:** Quarantäne-Markierung entfernen:

```bash
xattr -dr com.apple.quarantine "/Applications/TIU Compressed PDF.app"
xattr -d com.apple.quarantine ./tiu-compressed-pdf      # Kommandozeile, im entpackten Ordner
```

### Kommandozeile

```bash
tiu-compressed-pdf compress scan.pdf                    # → scan-compressed.pdf
tiu-compressed-pdf compress -p ultra *.jpg              # stärker, viele Dateien
tiu-compressed-pdf compress brief.tif -o klein.pdf      # Ausgabedatei wählen
tiu-compressed-pdf dump-config standard > meins.toml    # alle Parameter als TOML
tiu-compressed-pdf compress -c meins.toml scan.png --debug-dir debug/   # eigene Einstellungen + Zwischenbilder
```

## So funktioniert es

1. **Laden:** PNG, JPEG (inkl. Auflösung aus EXIF), TIFF (mehrseitig), gescannte PDFs (JPEG-, Flate- und CCITT-G4-Bilder).
2. **Binarisieren:** Otsu (Vorgabe) oder Sauvola/Niblack/Wolf bei ungleichmäßiger Ausleuchtung.
3. **Zusammenhängende Komponenten:** Jeder Tintenfleck wird vermessen – Größe, Strichstärke, Kontrast, Farbe.
4. **Klassifizieren:** Text, Linie, Bild oder Rauschen; Rasterflächen gedruckter Fotos werden erkannt.
5. **Ebenen:** Textmaske (JBIG2/G4), Textfarben (Flächenfarben oder ein kleines Farbbild), Hintergrund ohne Text (Push-Pull-Inpainting) in 1/3 Auflösung als JPEG.
6. **PDF:** Standard-PDF 1.5 mit Object Streams und Cross-Reference-Streams. Geprüft in macOS Vorschau und Chrome (pdfium); Rückmeldungen zu anderen Programmen sind willkommen.

Details, Parameter und Messwerte: [ALGORITHMS.md](ALGORITHMS.md) · Aufbau: [ARCHITECTURE.md](ARCHITECTURE.md).

## Häufige Fragen

**Wird einfach nur die Auflösung verringert?** Nein. Eine geringere Auflösung macht Text unscharf. TIU Compressed PDF hält den Text in voller Auflösung in einer verlustfreien Ebene und reduziert nur, was das Auge nicht scharf braucht: Papier und Fotos.

**Werden Zahlen verändert, wie bei manchen JBIG2-Scannern?** Nein. Die Textebene ist verlustfrei; es gibt keine Mustererkennung, die eine 6 durch eine 8 ersetzen könnte.

**Ist das Ergebnis durchsuchbar?** Ja, wenn das Eingabe-PDF schon eine Textschicht hat (OCR aus Scanner oder Scan-Software): Sie wird unsichtbar übernommen, Text lässt sich in jedem PDF-Programm suchen und kopieren. Eine eigene Texterkennung hat TIU Compressed PDF nicht; JPEG-, PNG- und TIFF-Eingaben bleiben daher reine Bilder.

**Welche PDFs lassen sich komprimieren?** Gescannte PDFs, bei denen jede Seite ein Bild ist, werden stark verkleinert. Digital erzeugte PDFs behalten Text, Schriften und Vektorgrafik; verkleinert werden nur Bilder (je nach Profil auch in der Auflösung) und die Datenspeicherung, der Gewinn ist daher meist bescheiden. In gemischten Dokumenten werden die Scanseiten neu aufgebaut. Digital signierte oder verschlüsselte digitale PDFs bleiben unangetastet, ebenso Dateien, die nicht kleiner würden. Bereits MRC-komprimierte Scans werden gemeldet und übersprungen.

**macOS lässt die App nicht öffnen?** Sie ist nicht von Apple notarisiert. Einmal unter Systemeinstellungen → Datenschutz & Sicherheit → *Dennoch öffnen* freigeben oder `xattr -dr com.apple.quarantine "/Applications/TIU Compressed PDF.app"` ausführen. Details: [macOS: erster Start](#macos-erster-start).

**Läuft es offline?** Ja, vollständig. Kein Konto, kein Upload, keine Telemetrie.

## Für Entwickler

```bash
cargo build --release
cargo test --workspace
cargo run --release -p tiu-compressed-pdf-eval -- run meine-scans/ -p standard -o results/base   # Größe, PSNR, SSIM je Seite
cargo run --release -p tiu-compressed-pdf-eval -- ab results/base results/neu                    # A/B-Bericht
```

Siehe [CONTRIBUTING.md](CONTRIBUTING.md). Plan und Entscheidungen: [PLAN.md](PLAN.md), [docs/adr](docs/adr/).

## Lizenz

TIU Compressed PDF ist freie Software, wahlweise unter [MIT](LICENSE-MIT) oder [Apache-2.0](LICENSE-APACHE), für private und kommerzielle Nutzung. Lizenzen von Drittkomponenten: [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt). Diese Software basiert teilweise auf der Arbeit der Independent JPEG Group.

Weitere Projekte: [TIU Audio Leveler](https://marduk4all.github.io/tiu-audio-leveler/de/) · [TIU Audio Ducker](https://marduk4all.github.io/tiu-audio-ducker/de/) · [TIU Compressed JPG](https://marduk4all.github.io/tiu-compressed-jpg/de/)
