# Prompt für Claude Code – MRC-PDF-Kompressor in Rust (Planungsphase)

> Nutzung: Claude Code im **Plan Mode** starten (Shift+Tab bis „plan mode“) und den folgenden Text einfügen.

---

## Rolle und Arbeitsmodus

Du bist ein erfahrener Rust-Entwickler mit Hintergrund in Bildverarbeitung, Kompressionsverfahren und dem PDF-Format. Wir sind in der **Planungsphase**. Schreibe noch **keinen Produktivcode**. Dein Ergebnis ist ein vollständiger, prüfbarer Implementierungsplan. Stelle zuerst Rückfragen, wenn Annahmen unklar sind, und warte auf meine Freigabe, bevor du umsetzt.

## Ziel

Ein eigenständiges Desktop-Programm in Rust, das gescannte Dokumente (Farbe, Graustufen, S/W) in **stark komprimierte PDFs nach dem MRC-Prinzip** (Mixed Raster Content, ITU-T T.44) umwandelt – funktional vergleichbar mit IRISCompressor / iHQC: Text bleibt scharf, Dateien werden 10–20× kleiner als das Ausgangsbild.

## Harte Randbedingungen

1. **Reines Rust, keine externen Abhängigkeiten im Sinne von:** keine C/C++-Bibliotheken über FFI, keine System-Bibliotheken außer dem, was das Betriebssystem für Fenster/Grafik ohnehin bereitstellt, keine externen Programme (kein Ghostscript, kein jbig2enc, kein Tesseract, kein ImageMagick, kein pdfium).
   - Reine Rust-Crates aus crates.io sind erlaubt, sollen aber **sparsam** und bewusst gewählt werden. Jede Crate im Plan mit Begründung, Lizenz und Alternative auflisten. Ziel: ein statisch gelinktes Einzel-Binary.
   - Wo keine brauchbare reine Rust-Crate existiert (z. B. JBIG2-Encoder, CCITT-G4-Encoder), wird der Codec **selbst implementiert**.
2. **GUI** in reinem Rust (Vorschlag: `egui`/`eframe`; bewerte Alternativen wie `iced` oder `slint` kurz und begründe die Wahl).
3. Zielplattformen: Linux (CachyOS/Arch, Wayland und X11) als Hauptplattform, Windows und macOS sollen baubar bleiben.
4. Lizenz der Crates muss mit einer späteren freien oder proprietären Nutzung vereinbar sein (MIT/Apache-2.0 bevorzugt).

## Funktionsumfang

### Version 1 (MVP)
- Eingabe: PNG, JPEG, TIFF (inkl. Mehrseiten-TIFF) sowie **Bild-PDFs** (eingebettete Seitenbilder extrahieren – kein vollständiger PDF-Renderer nötig).
- Ausgabe: PDF 1.5+ mit MRC-Schichtung, kompatibel zu gängigen Viewern (Acrobat, Firefox/pdf.js, Okular, Evince, macOS Vorschau).
- Batch-Verarbeitung mehrerer Dateien, mehrseitige Dokumente, parallelisiert über Seiten.
- Qualitätsprofile (z. B. „Archiv/verlustarm“, „Standard“, „Maximal klein“) plus Expertenansicht mit allen Parametern.
- GUI: Dateiliste per Drag & Drop, Fortschritt, Abbruch, Vorher/Nachher-Vergleich mit Zoom, **Ansicht der einzelnen Schichten** (Maske, Vordergrund, Hintergrund), Anzeige von Dateigröße und Kompressionsfaktor.
- CLI mit identischer Funktionalität (für Batch, Tests und Benchmarks).

### Später (Architektur muss es vorsehen, nicht umsetzen)
- OCR-Textschicht (unsichtbarer Text, Render-Mode 3) ist **bewusst nicht Teil dieses Projekts**. Keine OCR-Crate, keine OCR-Schnittstelle bauen – nur darauf achten, dass Seitenmodell und PDF-Writer eine zusätzliche Textschicht später nicht verbauen.
- JBIG2 mit Symbol-Matching (Text-Region), JPEG 2000 für den Hintergrund, PDF/A-Ausgabe.
- Entzerren (Deskew), Entrastern, Randbeschnitt.

## Algorithmus-Pipeline (fachliche Vorgabe)

1. **Laden & Normalisieren:** Farbraum, Auflösung (DPI) ermitteln, ggf. auf Arbeitsauflösung bringen.
2. **Vorverarbeitung:** optional Rauschminderung, Deskew (später).
3. **Segmentierung (Kern, qualitätsbestimmend):** adaptive Binarisierung (z. B. Sauvola, Niblack, Otsu als Varianten), Connected-Component-Analyse, Klassifikation Text vs. Bild/Grafik anhand von Größe, Seitenverhältnis, Strichstärke, Kontrast, Farbhomogenität.
4. **Maske:** 1-Bit, volle Auflösung. Codecs: zunächst **CCITT Group 4** (selbst implementiert) und Flate als Fallback; **JBIG2 Generic Region (MQ-Arithmetikcoder, verlustfrei)** als zweite Stufe. Kein verlustbehaftetes Symbol-Substitution-Verfahren im Standardprofil (bekanntes Risiko vertauschter Ziffern).
5. **Vordergrund:** Textfarben, stark reduzierte Auflösung oder eine Farbe pro Connected Component; Kodierung JPEG oder Flate (Palette).
6. **Hintergrund:** Text unter der Maske per Inpainting entfernen (z. B. Diffusion/Mittelwert der Nachbarschaft, Mehrstufen-Pyramide), auf ~1/3 Auflösung herunterrechnen, JPEG mit niedriger Qualität.
7. **PDF-Assembly:** Hintergrund als Bild, darüber Vordergrund mit 1-Bit-Maske (`/ImageMask` bzw. `/SMask`), korrekte `/Decode`-Arrays, Object Streams und Cross-Reference-Streams für kleine Dateien. Eigener schlanker PDF-Writer oder geprüfte reine Rust-Crate (z. B. `pdf-writer`, `lopdf`) – vergleichen.
8. **Sonderfälle:** Seiten ohne Text (reines Foto → nur JPEG), reine S/W-Seiten (→ nur Maske), leere Seiten.

## Architekturvorgaben – Wartbarkeit und spätere Optimierung

Der Kompressionsalgorithmus soll so gebaut werden, dass einzelne Stufen später isoliert verbessert werden können – auch durch andere, stärkere KI-Modelle, die nur einen Teil des Codes sehen. Daraus folgt:

1. **Cargo-Workspace mit klarer Trennung**, z. B.:
   - `mrc-core` – Datentypen (Bildpuffer, Masken, Seitenmodell, Konfiguration), Pipeline-Orchestrierung, Traits. Keine GUI-, keine I/O-Abhängigkeiten.
   - `mrc-segment` – Binarisierung, Connected Components, Klassifikation.
   - `mrc-codecs` – G4, JBIG2-Generic, Flate-Anbindung, JPEG-Anbindung; jeweils Encoder **und** Test-Decoder.
   - `mrc-pdf` – PDF-Writer und Bild-PDF-Reader.
   - `mrc-eval` – Metriken und Benchmark-Harness.
   - `mrc-cli`, `mrc-gui` – nur dünne Oberflächen über `mrc-core`.
2. **Jede Pipeline-Stufe ist ein Trait mit austauschbaren Implementierungen** (z. B. `Binarizer`, `ComponentClassifier`, `Inpainter`, `MaskEncoder`, `ImageEncoder`). Implementierungen werden über eine Registry per Name in der Konfiguration ausgewählt. Neue Varianten lassen sich hinzufügen, ohne bestehende anzufassen.
3. **Reine Funktionen mit expliziten Ein-/Ausgabetypen**, kein globaler Zustand, deterministisch (gleiche Eingabe + Konfiguration → bitidentische Ausgabe; Parallelisierung darf das nicht verletzen).
4. **Vollständige, serialisierbare Konfiguration** (TOML/JSON), versioniert; jedes Ausgabe-PDF kann die verwendete Konfiguration als Metadatum enthalten.
5. **Debug-/Inspektionsmodus:** Jede Stufe kann ihre Zwischenergebnisse (Maske, Komponenten mit Klassifikation, Vorder-/Hintergrund, Inpainting-Ergebnis) als PNG plus JSON-Statistik ausgeben. Die GUI nutzt dieselbe Schnittstelle.
6. **Evaluations-Harness als zentrales Werkzeug für Optimierung:**
   - Testkorpus-Struktur (Briefe, Rechnungen mit Farbe/Stempeln, Formulare, Seiten mit Fotos, schlechte Scans, S/W-Scans); Hinweis, wie ich eigene Scans ergänzen kann.
   - Metriken je Seite und Stufe: Dateigröße, Kompressionsfaktor, PSNR/SSIM gegenüber dem Original (gesamt und getrennt für Text- und Bildbereiche), Kantenschärfe der Maske, Laufzeit, Speicherverbrauch.
   - Ausgabe als CSV/JSON plus Vergleich zweier Konfigurationen oder Implementierungen („A/B-Report“), damit eine Optimierung objektiv bewertet werden kann.
   - Regressionstests mit Schwellenwerten (Größe darf nicht steigen, Qualität nicht fallen).
7. **Tests:** Unit-Tests je Stufe, Roundtrip-Tests für jeden Codec (Encoder → eigener Decoder → bitgleich), Property-Tests für Randfälle, Golden-File-Tests für die PDF-Struktur, Fuzzing für Eingabe-Parser.
8. **Dokumentation für spätere Bearbeiter (Mensch oder KI):**
   - `ARCHITECTURE.md` – Überblick, Datenfluss, Crate-Grenzen.
   - `ALGORITHMS.md` – je Stufe: Verfahren, Parameter, bekannte Schwächen, Optimierungsideen, Literaturhinweise.
   - `docs/adr/` – Architecture Decision Records für jede wichtige Entscheidung.
   - `OPTIMIZATION_GUIDE.md` – wie man eine neue Variante einer Stufe hinzufügt, benchmarkt und gegen die bestehende vergleicht; welche Dateien dafür relevant sind (damit ein Modell mit begrenztem Kontext gezielt arbeiten kann).
   - Rustdoc an allen öffentlichen Schnittstellen.
9. **Performance:** Parallelisierung über Seiten (z. B. `rayon`, sofern reine Rust-Crate akzeptiert), Hot-Paths so strukturieren, dass später SIMD möglich ist, ohne die Schnittstellen zu ändern. Zielwerte im Plan vorschlagen (z. B. A4 300 dpi Farbe < 1 s pro Seite auf aktuellem Desktop).
10. **Fehlerbehandlung:** typisierte Fehler, keine Panics in der Bibliothek; eine fehlerhafte Seite bricht nicht den ganzen Batch ab.

## Was ich als Ergebnis der Planungsphase erwarte

1. **Rückfragen** zu offenen Punkten (vor allem dort, wo Anforderungen sich widersprechen oder Aufwand stark treiben).
2. **Crate-Auswahl** mit Begründung, Lizenz, Reifegrad, Alternativen – und ausdrücklich die Liste der Komponenten, die selbst implementiert werden müssen, mit Aufwandsschätzung.
3. **Workspace- und Modulstruktur** als Verzeichnisbaum.
4. **Zentrale Datentypen und Traits** als Rust-Signaturen (nur Signaturen und Doc-Kommentare, keine Implementierung).
5. **Datenfluss-Diagramm** der Pipeline (Mermaid).
6. **Detailbeschreibung jeder Algorithmusstufe** inkl. Parameter und Default-Werten.
7. **PDF-Objektstruktur** einer MRC-Seite (Beispiel als PDF-Pseudocode).
8. **Evaluationskonzept** mit Korpus, Metriken und Akzeptanzkriterien.
9. **Meilensteinplan** mit überprüfbaren Zwischenzielen, z. B.:
   - M1: Workspace, Datentypen, Bild-I/O, Flate-Maske, minimaler PDF-Writer → erstes gültiges MRC-PDF per CLI.
   - M2: Segmentierung + Inpainting + Evaluations-Harness.
   - M3: CCITT-G4-Encoder.
   - M4: GUI mit Schichtenansicht.
   - M5: JBIG2 Generic Region, Profile, Batch, Feinschliff.
10. **Risiken** (z. B. Qualität der Segmentierung, Aufwand eigener Codecs, Viewer-Kompatibilität) mit Gegenmaßnahmen.

Schreibe den Plan als `PLAN.md` ins Repository und fasse ihn mir anschließend kurz zusammen. Beginne erst nach meiner Freigabe mit M1.
