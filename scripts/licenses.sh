#!/usr/bin/env bash
# Erzeugt THIRD_PARTY_LICENSES.txt: Rust-Crates (cargo-about) und eingebettete Schriften.
# Bei jeder Änderung der Abhängigkeiten neu ausführen und das Ergebnis mit ausliefern.
set -euo pipefail
cd "$(dirname "$0")/.."
out=THIRD_PARTY_LICENSES.txt
{
  echo "TIU Compressed PDF – third-party licenses"
  echo "========================================"
  echo
  echo "This program contains the following third-party components."
  echo
  echo "INDEPENDENT JPEG GROUP"
  echo "======================"
  echo "This software is based in part on the work of the Independent JPEG Group"
  echo "(via the jpeg-encoder crate, license (MIT OR Apache-2.0) AND IJG)."
  echo
  echo "FONTS OF THE DESKTOP APP (tiu-compressed-pdf-gui only, embedded via egui)"
  echo "=========================================================================="
  echo "Hack, Noto Emoji – SIL Open Font License 1.1:"
  echo
  cat licenses/OFL-1.1-Hack-Noto.txt
  echo
  echo "Ubuntu Light – Ubuntu Font Licence 1.0:"
  echo
  cat licenses/Ubuntu-font-1.0.txt
  echo
  # Ausgeliefert werden tiu-compressed-pdf (Kommandozeile) und tiu-compressed-pdf-gui.
  # Die GUI enthält alle Abhängigkeiten der Kommandozeile außer clap/env_logger,
  # daher werden beide Manifeste zusammengeführt.
  cargo about generate -m crates/tiu-compressed-pdf-gui/Cargo.toml about.hbs
  cargo about generate -m crates/tiu-compressed-pdf-cli/Cargo.toml about.hbs
} > "$out"
echo "geschrieben: $out ($(wc -c < "$out" | tr -d ' ') Bytes)"
