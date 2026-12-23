#!/usr/bin/env bash
# Makes the picture that chats and social networks show for a link to the site,
# and the icon for phones. Run it again when docs/media/sky or the icon changes.
# CHROMIUM may name the browser to use.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PAGE="$ROOT_DIR/scripts/site-pictures/pictures.html"
SHEET="$ROOT_DIR/target/site-pictures.png"
SHARE="$ROOT_DIR/docs/media/share.jpg"
ICON="$ROOT_DIR/docs/assets/icon.png"
CHROMIUM="${CHROMIUM:-chromium}"

for tool in "$CHROMIUM" ffmpeg; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "Missing required command: $tool" >&2
    exit 1
  fi
done

mkdir -p "$ROOT_DIR/target"
"$CHROMIUM" --headless --hide-scrollbars --allow-file-access-from-files \
  --window-size=1200,1000 --virtual-time-budget=5000 \
  --screenshot="$SHEET" "file://$PAGE" 2>/dev/null

cut_out() {
  ffmpeg -y -loglevel error -i "$SHEET" -vf "crop=$1" -frames:v 1 "${@:2}"
}
cut_out 1200:630:0:0 -q:v 3 "$SHARE"
cut_out 192:192:0:630 "$ICON"

du -h "$SHARE" "$ICON"
