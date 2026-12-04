# TIU Compressed PDF – Projektregeln

MRC-Kompressor (Mixed Raster Content, ITU-T T.44) für gescannte Dokumente, reines Rust.
Gesamtplan und Meilensteine: `PLAN.md`; Verfahren und Messwerte: `ALGORITHMS.md`; Aufbau: `ARCHITECTURE.md`; Entscheidungen: `docs/adr/`.
Familie: gleicher Aufbau und gleiche GUI-Gestaltung wie TIU Audio Leveler und TIU Audio Ducker (rote Palette, `theme.rs`).

## Grundsätze
- Reines Rust, keine C/C++-Bibliotheken, keine externen Programme. Codecs (CCITT G4, JBIG2 Generic Region, PDF-Writer) selbst geschrieben. Neue Abhängigkeiten nur nach Rückfrage.
- Text-Maske immer verlustfrei; keine Symbolersetzung mit Verwechslungsgefahr.
- Deterministisch: gleiche Eingabe + Konfiguration → bytegleiches PDF (ADR-0006).
- Keine Panics in Bibliotheks-Crates; Fehler über `thiserror`. Eine fehlerhafte Seite bricht den Stapel nicht ab.
- Einziges `unsafe`: `tiu-compressed-pdf-gui/src/open_files.rs` (macOS Apple-Event „Dokumente öffnen“).
- Polarität von Masken in PDFs nur mit Viewer-Prüfung ändern (ADR-0007); `tiu-compressed-pdf-eval` bildet die PDF-Semantik nach.
- Keine privaten Scans ins Repository: eigene Testdateien gehören nach `corpus/private/` (ignoriert). Öffentliche Bilder nur aus `docs/sample/` (fiktiv).

## Befehle
- Build/Tests: `cargo build --release` · `cargo test --workspace`
- Lint: `cargo clippy --workspace --all-targets --all-features -- -D warnings` · `cargo fmt --all` · `cargo deny check`
- Lizenzen: `scripts/licenses.sh` (cargo-about)
- Kommandozeile: `tiu-compressed-pdf compress <datei> [-p standard|archive|smallest|ultra|extreme] [--debug-dir d]`
- Bewertung: `cargo run --release -p tiu-compressed-pdf-eval -- run <ordner> -p standard -o results/x` · `… ab results/a results/b` · `… check results/base results/new`
- GUI: `cargo run --release -p tiu-compressed-pdf-gui` · macOS-Programm: `scripts/macos-app.sh` · Linux-Startmenü: `scripts/linux-desktop.sh`
- Bilder: `swift scripts/make-sample-scan.swift` → `cargo run --release -p tiu-compressed-pdf-eval --example comparison -- docs/sample/sample-scan.jpg docs/images/comparison` → `swift scripts/comparison-image.swift` · `swift scripts/social-preview.swift` · GUI-Screenshots: `cargo run --release -p tiu-compressed-pdf-gui --example screenshots -- docs/images` · Icon: `swift scripts/make-icon.swift --assets` (Entwürfe: ohne `--assets`)
