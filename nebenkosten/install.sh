#!/bin/bash
set -e
cd "$(dirname "$0")"

echo "=== Nebenkostenabrechnung: Portable Installation ==="
echo ""

# 1. Bauen, falls noch nicht geschehen
if [ ! -f target/release/nebenkosten ]; then
    echo "Baue Programm (kann einige Minuten dauern)..."
    cargo build --release
fi

# 2. Binary in den Projektordner kopieren
echo "Kopiere Programm nach $(pwd)/nebenkosten"
cp target/release/nebenkosten ./nebenkosten
chmod +x ./nebenkosten

# 3. Alte DB migrieren (falls in ~/.local/share/Nebenkosten/)
OLD_DB=~/.local/share/Nebenkosten/nebenkosten.db
if [ -f "$OLD_DB" ] && [ ! -f ./nebenkosten.db ]; then
    echo "Migriere bestehende Datenbank..."
    cp "$OLD_DB" ./nebenkosten.db
    echo "  → $(pwd)/nebenkosten.db"
fi

# 4. Desktop-Eintrag (Startmenü)
DESKTOP_FILE="$HOME/.local/share/applications/nebenkosten.desktop"
mkdir -p "$HOME/.local/share/applications"
cat > "$DESKTOP_FILE" << EOF
[Desktop Entry]
Type=Application
Name=Nebenkostenabrechnung
Comment=Nebenkosten nach BetrKV abrechnen
Exec=$(pwd)/nebenkosten
Icon=applications-office
Terminal=false
Categories=Office;Finance;
StartupWMClass=nebenkosten
EOF
chmod +x "$DESKTOP_FILE"

echo ""
echo "==================================================="
echo "  ✓ Installation fertig"
echo "==================================================="
echo ""
echo "  Programm:  $(pwd)/nebenkosten"
echo "  Daten:     $(pwd)/nebenkosten.db"
echo "  Backups:   $(pwd)/backups/"
echo ""
echo "  Starten:"
echo "    - Startmenü → 'Nebenkostenabrechnung'"
echo "    - oder direkt: $(pwd)/nebenkosten"
echo ""
echo "  Der Ordner '$(pwd)' enthält jetzt ALLES."
echo "  Auf USB-Stick oder andere Festplatte kopieren –"
echo "  Programm, Daten und Backups sind zusammen."
echo ""
