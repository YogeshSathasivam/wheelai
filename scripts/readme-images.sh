#!/usr/bin/env bash
# Draws the README's pictures into docs/images from a debug build, with sample data only.
# Run it on macOS after changing how the wheel, the Actions page or the Insights page looks.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build -p wheelai --locked
app=$PWD/target/debug/wheelai
out=$PWD/docs/images
mkdir -p "$out"

# An empty home folder, so nobody's own preferences end up in a picture.
home=$(mktemp -d)
trap 'rm -rf "$home"' EXIT

for theme in light dark; do
  HOME=$home WHEELAI_CAPTURE=1 WHEELAI_PREVIEW=wheel "$app" --window "WheelAI actions" \
    --at 1.5 --theme "$theme" --scale 2 --snap "$out/wheel-$theme.png"
  for page in actions insights; do
    HOME=$home WHEELAI_PREVIEW=linked "$app" --scene "$page" \
      --at 1 --theme "$theme" --scale 2 --snap "$out/$page-$theme.png"
  done
done
