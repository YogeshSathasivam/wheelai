#!/usr/bin/env bash
# Packs WheelAI.app into a disk image with an Applications shortcut to drag it onto.
#
#   scripts/make-dmg.sh target/bundle/WheelAI.app dist/WheelAI-0.2.0-macos.dmg
#
# MAC_APP_SIGN  when set, also signs the disk image with that identity, like the app.
set -euo pipefail

app=$1
out=$2
[[ -d "$app/Contents/MacOS" ]] || { echo "make-dmg: $app isn't an app bundle" >&2; exit 1; }

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
ditto "$app" "$stage/WheelAI.app"
ln -s /Applications "$stage/Applications"

mkdir -p "$(dirname "$out")"
rm -f "$out"
hdiutil create -quiet -volname WheelAI -srcfolder "$stage" -fs HFS+ -format UDZO -ov "$out"
hdiutil verify -quiet "$out"
if [[ -n "${MAC_APP_SIGN:-}" ]]; then
  codesign --force --timestamp=none --sign "$MAC_APP_SIGN" "$out"
fi
echo "$out"
