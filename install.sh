#!/usr/bin/env bash
# Installs Pokutil for the current user and adds it to the application menu.
# Usage: ./install.sh [--uninstall]
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
APPS_DIR="$DATA_DIR/applications"
ICON_DIR="$DATA_DIR/icons/hicolor/scalable/apps"

refresh() {
  command -v update-desktop-database >/dev/null && update-desktop-database "$APPS_DIR" 2>/dev/null || true
  command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$DATA_DIR/icons/hicolor" 2>/dev/null || true
}

if [[ "${1:-}" == "--uninstall" ]]; then
  rm -f "$BIN_DIR/pokutil" "$APPS_DIR/pokutil.desktop" "$ICON_DIR/pokutil.svg"
  refresh
  echo "Pokutil uninstalled (your data in $DATA_DIR/pokutil was kept)."
  exit 0
fi

command -v cargo >/dev/null || { echo "cargo not found; install Rust from https://rustup.rs" >&2; exit 1; }

echo "Building release binary…"
cargo build --release --manifest-path "$DIR/Cargo.toml"

mkdir -p "$BIN_DIR" "$APPS_DIR" "$ICON_DIR"
install -m 755 "$DIR/target/release/pokutil" "$BIN_DIR/pokutil"
install -m 644 "$DIR/assets/pokutil.svg" "$ICON_DIR/pokutil.svg"

cat > "$APPS_DIR/pokutil.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Version=1.0
Name=Pokutil
GenericName=Pokémon Toolbox
Comment=Pokédex, team builder, catch rate calculator and game tracker
Exec=$BIN_DIR/pokutil
Icon=pokutil
Terminal=false
Categories=Game;Utility;
Keywords=pokemon;pokedex;team;catch;romhack;
StartupWMClass=pokutil
DESKTOP
chmod 644 "$APPS_DIR/pokutil.desktop"

refresh
echo "Installed. Find “Pokutil” in your application menu (you may need to log out/in)."
case ":$PATH:" in *":$BIN_DIR:"*) ;; *) echo "Note: $BIN_DIR is not on your PATH." ;; esac
