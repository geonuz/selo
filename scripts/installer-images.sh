#!/usr/bin/env bash
# Renders src-tauri/installer/nsis-sidebar.html at 2x (328x628) to the bitmap
# the NSIS installer shows, keeping it sharp on HiDPI Windows displays.
# Needs Chrome (or Edge, through CHROME=<path>) and ImageMagick.
set -euo pipefail

cd "$(dirname "$0")/../src-tauri/installer"
CHROME="${CHROME:-/c/Program Files/Google/Chrome/Application/chrome.exe}"
WIDTH=164
HEIGHT=314
SCALE=2
OUT_WIDTH=$((WIDTH * SCALE))
OUT_HEIGHT=$((HEIGHT * SCALE))
png="$PWD/nsis-sidebar.png"
trap 'rm -f "$png"' EXIT

"$CHROME" --headless=new --disable-gpu --hide-scrollbars --allow-file-access-from-files \
  --window-size="$WIDTH,$HEIGHT" --force-device-scale-factor="$SCALE" \
  --screenshot="$(cygpath -w "$png")" "file:///$(cygpath -m "$PWD/nsis-sidebar.html")"

size=$(magick identify -format '%wx%h' "$png")
if [ "$size" != "${OUT_WIDTH}x${OUT_HEIGHT}" ]; then
  echo "Chrome rendered $size instead of ${OUT_WIDTH}x${OUT_HEIGHT}" >&2
  exit 1
fi

# NSIS only reads 24-bit bitmaps without alpha.
magick "$png" -alpha off -type TrueColor BMP3:nsis-sidebar.bmp
