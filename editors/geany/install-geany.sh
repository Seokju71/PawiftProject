#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
GEANY_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/geany"
FILEDEFS_DIR="$GEANY_DIR/filedefs"
EXT_CONF="$GEANY_DIR/filetype_extensions.conf"

mkdir -p "$FILEDEFS_DIR"
cp "$SCRIPT_DIR/filetypes.Pawift.conf" "$FILEDEFS_DIR/filetypes.Pawift.conf"

if [ ! -f "$EXT_CONF" ]; then
  printf "[Extensions]\nPawift=*.sw;\n" > "$EXT_CONF"
elif ! grep -q '^Pawift=' "$EXT_CONF"; then
  if grep -q '^\[Extensions\]' "$EXT_CONF"; then
    sed -i '/^\[Extensions\]/a Pawift=*.sw;' "$EXT_CONF"
  else
    printf "\n[Extensions]\nPawift=*.sw;\n" >> "$EXT_CONF"
  fi
fi

echo "Installed Pawift filetype for Geany:"
echo "  $FILEDEFS_DIR/filetypes.Pawift.conf"
echo "  $EXT_CONF (Pawift=*.sw;)"
echo "Restart Geany to apply."
