#!/usr/bin/env bash
set -e
if [[ "$(uname)" == "Linux" ]]; then
    echo "Systempakete (einmalig):"
    echo "  sudo apt install -y build-essential pkg-config libgtk-3-dev libxkbcommon-dev"
fi
cargo build --release
echo ""
echo "Fertig! Start: ./target/release/nebenkosten"
