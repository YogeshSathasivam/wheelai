#!/usr/bin/env bash
# Draws the README's picture of the wheel into docs/images, light and dark, from a debug build.
# Run it on macOS after changing how the wheel looks.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build -p wheelai --locked
app=$PWD/target/debug/wheelai
out=$PWD/docs/images
mkdir -p "$out"

# An empty home folder, so nobody's own actions end up in the picture.
home=$(mktemp -d)
# macOS may still be writing its caches there a moment after the app quits.
trap 'rm -rf "$home" 2>/dev/null || { sleep 2; rm -rf "$home"; }' EXIT

for theme in light dark; do
  HOME=$home WHEELAI_CAPTURE=1 WHEELAI_PREVIEW=wheel "$app" --window "WheelAI actions" \
    --at 1.5 --theme "$theme" --scale 2 --snap "$out/wheel-$theme.png"
done
