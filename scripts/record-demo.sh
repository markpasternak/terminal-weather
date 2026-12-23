#!/usr/bin/env bash
# Records the walkthrough of `--demo` for the README and the documentation site.
# It takes a few minutes. CHROMIUM may name a browser that is already installed.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TOOLS_DIR="$ROOT_DIR/target/record-demo"
VIDEO="$ROOT_DIR/docs/media/walkthrough.mp4"
IMAGE="$ROOT_DIR/assets/screenshots/demo.webp"
PACKAGES=(node-pty@1 playwright@1 @xterm/xterm@6)

for tool in cargo node npm ffmpeg; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "Missing required command: $tool" >&2
    exit 1
  fi
done

echo "==> Building..."
cd "$ROOT_DIR"
cargo build --release

echo "==> Installing the recorder in $TOOLS_DIR..."
mkdir -p "$TOOLS_DIR" "$(dirname "$VIDEO")"
cd "$TOOLS_DIR"
npm install --silent --no-save --no-audit --no-fund "${PACKAGES[@]}"
if [[ -z "${CHROMIUM:-}" ]]; then
  npx playwright install chromium
fi

echo "==> Recording and encoding..."
node "$ROOT_DIR/scripts/record-demo/record.mjs" \
  "$ROOT_DIR/target/release/terminal-weather" \
  "$VIDEO" \
  "$IMAGE"

du -h "$VIDEO" "$IMAGE"
