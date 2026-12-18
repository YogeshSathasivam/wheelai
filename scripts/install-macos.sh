#!/usr/bin/env bash
# Builds WheelAI in release mode and installs it as ~/Applications/WheelAI.app with the pinned
# Rune installer, which swaps bundles atomically and relaunches the app. An installed app is what
# macOS needs for Open at login and keeps Accessibility permission across rebuilds.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build --release --locked -p wheelai

rune=$(cargo metadata --format-version 1 --locked |
  python3 -c 'import json,sys,os; m=json.load(sys.stdin); print(next(os.path.dirname(os.path.dirname(os.path.dirname(p["manifest_path"]))) for p in m["packages"] if p["name"]=="rune-shell"))')

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
qlmanage -t -s 1024 -o "$work" assets/wheelai.svg >/dev/null 2>&1
mkdir "$work/WheelAI.iconset"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$work/wheelai.svg.png" --out "$work/WheelAI.iconset/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  sips -z "$double" "$double" "$work/wheelai.svg.png" --out "$work/WheelAI.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$work/WheelAI.iconset" -o "$work/WheelAI.icns"

"$rune/scripts/mac-app" --name WheelAI --id app.WheelAI.WheelAI --exe wheelai \
  --bin target/release/wheelai --icon "$work/WheelAI.icns"
