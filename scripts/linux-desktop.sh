#!/usr/bin/env bash
# Richtet „Compressed PDF“ unter Linux als Programm im Startmenü ein (KDE, GNOME, …),
# damit es ohne Terminal-Fenster startet. Installiert für den aktuellen Benutzer:
#   ~/.local/bin/compressed-pdf-gui, Icon und .desktop-Eintrag.
#
# Aufruf:  scripts/linux-desktop.sh [GUI-Binary]
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
bin="${1:-$root/target/release/compressed-pdf-gui}"
if [ $# -eq 0 ]; then
  (cd "$root" && cargo build --release -p compressed-pdf-gui)
fi
[ -x "$bin" ] || { echo "GUI-Binary fehlt: $bin" >&2; exit 1; }

data="${XDG_DATA_HOME:-$HOME/.local/share}"
install -Dm755 "$bin" "$HOME/.local/bin/compressed-pdf-gui"
install -Dm644 "$root/assets/icon-256.png" "$data/icons/hicolor/256x256/apps/compressed-pdf.png"
install -Dm644 /dev/stdin "$data/applications/compressed-pdf.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Compressed PDF
GenericName=PDF-Kompressor
Comment=Gescannte Dokumente zu kleinen PDFs komprimieren
Exec=$HOME/.local/bin/compressed-pdf-gui %F
Icon=compressed-pdf
Terminal=false
Categories=Office;Graphics;
MimeType=application/pdf;image/png;image/jpeg;image/tiff;inode/directory;
DESKTOP
command -v update-desktop-database >/dev/null && update-desktop-database "$data/applications" || true
echo "Installiert: $data/applications/compressed-pdf.desktop"
