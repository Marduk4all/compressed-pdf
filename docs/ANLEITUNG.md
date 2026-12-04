# TIU Compressed PDF – Bedienungsanleitung

[English](GUIDE.md)

## Installation

Lade das Archiv für dein System von der [Release-Seite](https://github.com/Marduk4all/tiu-compressed-pdf/releases/latest) und entpacke es.

- **macOS:** **TIU Compressed PDF.app** in den Programme-Ordner ziehen. Beim ersten Start blockiert macOS es, weil es nicht notarisiert ist – siehe [macOS: App beim ersten Start freigeben](#macos-app-beim-ersten-start-freigeben).
- **Windows:** `tiu-compressed-pdf-gui.exe` starten. Warnt SmartScreen, **Weitere Informationen → Trotzdem ausführen** wählen.
- **Linux:** `tiu-compressed-pdf-gui` starten oder aus dem Quellcode `scripts/linux-desktop.sh` ausführen, um einen Startmenü-Eintrag mit Icon zu erhalten.

Das Kommandozeilenwerkzeug `tiu-compressed-pdf` liegt jedem Archiv bei.

### macOS: App beim ersten Start freigeben

TIU Compressed PDF ist kostenlos und wird auf GitHub automatisch aus dem öffentlichen Quellcode gebaut. Die Programme haben keine kostenpflichtige Apple-Entwicklersignatur (Developer ID) und sind nicht von Apple notarisiert. Deshalb blockiert macOS sie beim ersten Start mit einer Meldung wie *„Apple konnte nicht überprüfen, ob „TIU Compressed PDF“ frei von Schadsoftware ist“* und markiert alles, was aus dem Internet geladen wurde, mit einer Quarantäne-Markierung. Freigeben musst du die App nur einmal, danach startet sie normal. Den Download kannst du vorher mit `SHA256SUMS.txt` prüfen.

**Weg 1 – Systemeinstellungen (ohne Terminal):**

1. `TIU Compressed PDF.app` in den Ordner Programme ziehen und per Doppelklick starten. Die Warnung mit **Fertig** schließen (nicht *In den Papierkorb legen*).
2. **Systemeinstellungen → Datenschutz & Sicherheit** öffnen und nach unten zu **Sicherheit** scrollen.
3. Neben *„TIU Compressed PDF“ wurde blockiert …* auf **Dennoch öffnen** klicken und mit Passwort oder Touch ID bestätigen.
4. Im nächsten Dialog noch einmal **Dennoch öffnen** wählen. Ab jetzt startet die App per Doppelklick.

Bis macOS 14 Sonoma geht es schneller: Die App mit gedrückter ctrl-Taste anklicken (Rechtsklick) → **Öffnen** → **Öffnen**.

**Weg 2 – Terminal:** Quarantäne-Markierung entfernen.

```bash
# App im Ordner Programme
xattr -dr com.apple.quarantine "/Applications/TIU Compressed PDF.app"
# Kommandozeilenprogramm, im entpackten Ordner
xattr -d com.apple.quarantine ./tiu-compressed-pdf
```

Tipp: `xattr -dr com.apple.quarantine ` (mit Leerzeichen am Ende) eintippen und die App aus dem Finder ins Terminalfenster ziehen – der Pfad wird eingesetzt. `xattr -l "/Applications/TIU Compressed PDF.app"` zeigt, ob die Markierung weg ist.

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

Gespeichert wird in `~/Library/Application Support/tiu-compressed-pdf/settings.toml` (macOS), `~/.config/tiu-compressed-pdf/settings.toml` (Linux) bzw. `%APPDATA%\tiu-compressed-pdf\settings.toml` (Windows).

## Kommandozeile

```bash
tiu-compressed-pdf compress scan.pdf                       # → scan-compressed.pdf
tiu-compressed-pdf compress -p smallest a.jpg b.png c.tif  # mehrere Dateien
tiu-compressed-pdf compress scan.pdf -o klein.pdf          # Ausgabedatei (nur bei einer Eingabe)
tiu-compressed-pdf compress -j 4 *.pdf                     # 4 Threads
tiu-compressed-pdf compress --json scan.pdf                # Bericht je Datei als JSON
tiu-compressed-pdf dump-config standard > meins.toml       # alle Parameter
tiu-compressed-pdf compress -c meins.toml scan.pdf         # eigene Einstellungen
tiu-compressed-pdf compress scan.jpg --debug-dir debug/    # Zwischenbilder (Maske, Hintergrund, Vordergrund)
tiu-compressed-pdf list-stages                             # verfügbare Verfahren je Stufe
```

Rückgabewert: 0 = alles in Ordnung, 1 = mindestens eine Datei oder Seite fehlgeschlagen, 2 = Bedienfehler.

## Unterstützte Eingaben

| Format | Hinweise |
|---|---|
| JPEG | Auflösung aus JFIF oder EXIF, sonst wird 300 dpi angenommen |
| PNG | Auflösung aus dem pHYs-Block |
| TIFF | mehrseitig; 1 Bit, Graustufen, RGB |
| PDF | gescannt oder digital erzeugt, siehe [PDF-Dokumente](#pdf-dokumente) |

## PDF-Dokumente

Was passiert, hängt vom Inhalt ab:

- **Gescannte PDFs** (jede Seite ist ein Bild: JPEG, Flate oder CCITT G4) werden in Ebenen neu aufgebaut und meist stark kleiner. Eine vorhandene Textschicht (OCR) bleibt erhalten.
- **Digital erzeugte PDFs** behalten Text, Schriften und Vektorgrafik; es wird nichts gerastert. Optimiert werden nur Bilder (größere werden auf die Auflösung des Profils verkleinert) und die Datenspeicherung. Der Gewinn ist daher meist bescheiden, besonders bei reinen Textdokumenten. Links, Lesezeichen und Formularfelder bleiben.
- **Gemischte Dokumente** werden genauso behandelt, saubere Scanseiten darin werden in Ebenen neu aufgebaut. Auch Scans mit Anmerkungen, Lesezeichen oder Formularfeldern, gedrehte Scanseiten und Bilder, die die Seite nicht ausfüllen, zählen als gemischt.
- **Bleiben unangetastet, mit Meldung:** digital signierte PDFs und verschlüsselte digitale PDFs (Neuschreiben würde die Signatur brechen bzw. den Schutz entfernen), PDFs, die ein Passwort verlangen, und Dateien, die nicht kleiner würden. In gescannten PDFs werden JBIG2- und JPEG-2000-Bilder sowie Seiten aus mehreren gestapelten Bildern (bereits MRC-komprimiert) nicht unterstützt.

## Tipps

- **Text wirkt zu dünn oder bricht ab:** Binarisierung `sauvola` probieren (Einstellungen → binarizer), z. B. bei Schatten oder ungleichmäßiger Ausleuchtung.
- **Ein Foto wird als Text behandelt:** gern mit den Debug-Bildern (`--debug-dir`) melden, sofern du das Dokument teilen darfst.
- **Leere Seiten** behalten ihren Hintergrund (Papierton, Falze). Zum Entfernen unter `pdf` `blank_pages = "drop"` setzen.
- **Durchsuchbarer Text:** Digitale PDFs behalten ihren Text; eine Textschicht (OCR) eines gescannten PDFs wird unsichtbar übernommen. Option `text_layer` unter `pdf`, für gescannte PDFs: `"keep"` (Vorgabe; lässt eingebettete Schriftprogramme weg, wo das gefahrlos geht, am kleinsten), `"keep-fonts"` (behält sie), `"drop"` (entfernt die Textschicht). Eine eigene Texterkennung gibt es nicht: Bild-Eingaben bleiben reine Bilder.

## Datenschutz

Alles läuft auf deinem Rechner. Kein Upload, kein Konto, keine Telemetrie.
