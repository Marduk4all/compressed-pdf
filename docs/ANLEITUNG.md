# Compressed PDF – Bedienungsanleitung

[English](GUIDE.md)

## Installation

Lade das Archiv für dein System von der [Release-Seite](https://github.com/Marduk4all/compressed-pdf/releases/latest) und entpacke es.

- **macOS:** **Compressed PDF.app** in den Programme-Ordner ziehen. Das Programm ist nicht von Apple notarisiert; öffne es deshalb beim ersten Mal per Rechtsklick → **Öffnen** → **Öffnen**.
- **Windows:** `compressed-pdf-gui.exe` starten. Warnt SmartScreen, **Weitere Informationen → Trotzdem ausführen** wählen.
- **Linux:** `compressed-pdf-gui` starten oder aus dem Quellcode `scripts/linux-desktop.sh` ausführen, um einen Startmenü-Eintrag mit Icon zu erhalten.

Das Kommandozeilenwerkzeug `compressed-pdf` liegt jedem Archiv bei.

## Programmoberfläche

1. **Dateien hinzufügen:** PDFs, Bilder (JPEG, PNG, TIFF) oder ganze Ordner auf das große Ablagefeld oder auf das Programm-Icon (Finder, Dock) ziehen oder **Dateien laden …** wählen. Die Kompression startet sofort.
2. **Ergebnis:** Aus jeder Datei wird `<Name>-compressed.pdf` im selben Ordner. Gibt es den Namen schon, wird `-compressed-2.pdf` usw. verwendet; es wird nie überschrieben, und die Originale bleiben unverändert.
3. **Status:** Die Liste zeigt den Fortschritt je Seite, danach Größe vorher → nachher und den Faktor. Die Leiste unten zeigt die Summe. **Abbrechen** stoppt nach der aktuellen Seite; halbfertige Dateien bleiben nicht zurück.
4. **Sprache:** EN / DE oben rechts.

### Einstellungen

- **Profil:** wie stark komprimiert wird:

| Profil | Einsatz |
|---|---|
| `archive` | beste Bildqualität, größere Dateien |
| `standard` | ausgewogen (Vorgabe) |
| `smallest` | stärker komprimiert |
| `ultra` | Text so scharf wie bei `standard`, Hintergrund und Fotos gröber |
| `extreme` | kleinste Dateien; arbeitet mit höchstens 200 dpi, 300-dpi-Scans werden also mit 150 dpi verarbeitet |

- **Alle Parameter …** öffnet jede Einstellung des Profils. Verfahren werden aus Listen gewählt, ihre Details als kurzer JSON-Text, z. B. `{"quality": 30}` für das Hintergrund-JPEG. **Übernehmen** prüft die Einstellungen zuerst und speichert sie; sie gelten auch nach einem Neustart. Einstellungen lassen sich als TOML-Datei speichern und laden.

Gespeichert wird in `~/Library/Application Support/compressed-pdf/settings.toml` (macOS), `~/.config/compressed-pdf/settings.toml` (Linux) bzw. `%APPDATA%\compressed-pdf\settings.toml` (Windows).

## Kommandozeile

```bash
compressed-pdf compress scan.pdf                       # → scan-compressed.pdf
compressed-pdf compress -p smallest a.jpg b.png c.tif  # mehrere Dateien
compressed-pdf compress scan.pdf -o klein.pdf          # Ausgabedatei (nur bei einer Eingabe)
compressed-pdf compress -j 4 *.pdf                     # 4 Threads
compressed-pdf compress --json scan.pdf                # Bericht je Datei als JSON
compressed-pdf dump-config standard > meins.toml       # alle Parameter
compressed-pdf compress -c meins.toml scan.pdf         # eigene Einstellungen
compressed-pdf compress scan.jpg --debug-dir debug/    # Zwischenbilder (Maske, Hintergrund, Vordergrund)
compressed-pdf list-stages                             # verfügbare Verfahren je Stufe
```

Rückgabewert: 0 = alles in Ordnung, 1 = mindestens eine Datei oder Seite fehlgeschlagen, 2 = Bedienfehler.

## Unterstützte Eingaben

| Format | Hinweise |
|---|---|
| JPEG | Auflösung aus JFIF oder EXIF, sonst wird 300 dpi angenommen |
| PNG | Auflösung aus dem pHYs-Block |
| TIFF | mehrseitig; 1 Bit, Graustufen, RGB |
| PDF | gescannte PDFs, bei denen jede Seite ein Bild ist (JPEG, Flate oder CCITT G4); eine vorhandene Textschicht (OCR) bleibt erhalten. JBIG2-/JPEG-2000-Bilder, passwortgeschützte PDFs und Seiten mit Vektortext oder mehreren gestapelten Bildern (bereits MRC-komprimiert) werden gemeldet und übersprungen. |

## Tipps

- **Text wirkt zu dünn oder bricht ab:** Binarisierung `sauvola` probieren (Einstellungen → binarizer), z. B. bei Schatten oder ungleichmäßiger Ausleuchtung.
- **Ein Foto wird als Text behandelt:** gern mit den Debug-Bildern (`--debug-dir`) melden, sofern du das Dokument teilen darfst.
- **Leere Seiten** behalten ihren Hintergrund (Papierton, Falze). Zum Entfernen unter `pdf` `blank_pages = "drop"` setzen.
- **Durchsuchbarer Text:** Eine Textschicht (OCR) eines Eingabe-PDFs wird unsichtbar übernommen. Option `text_layer` unter `pdf`: `"keep"` (Vorgabe; lässt eingebettete Schriftprogramme weg, wo das gefahrlos geht, am kleinsten), `"keep-fonts"` (behält sie), `"drop"` (entfernt die Textschicht). Eine eigene Texterkennung gibt es nicht: Bild-Eingaben bleiben reine Bilder.

## Datenschutz

Alles läuft auf deinem Rechner. Kein Upload, kein Konto, keine Telemetrie.
