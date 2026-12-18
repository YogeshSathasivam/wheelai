#!/usr/bin/env bash
# Regenerates assets/WheelAI.icns from assets/wheelai.svg. Run it after changing the logo and
# commit both files; builds use the committed .icns so they don't need Quick Look.
set -euo pipefail
cd "$(dirname "$0")/.."

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
qlmanage -t -s 1024 -o "$work" assets/wheelai.svg >/dev/null 2>&1
mkdir "$work/WheelAI.iconset"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$work/wheelai.svg.png" --out "$work/WheelAI.iconset/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  sips -z "$double" "$double" "$work/wheelai.svg.png" --out "$work/WheelAI.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$work/WheelAI.iconset" -o assets/WheelAI.icns
echo "assets/WheelAI.icns"
