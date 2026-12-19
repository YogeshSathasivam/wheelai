#!/usr/bin/env bash
# Regenerates assets/WheelAI.icns from assets/wheelai.svg. Run it after changing the logo and
# commit both files; builds use the committed .icns so they don't need Quick Look. Then run
# scripts/make-icon.ps1 on Windows to refresh assets/WheelAI.ico from the new .icns.
#
# Quick Look renders onto white, so the result is clipped to the icon's plate: the rounded square
# at x/y 70, 884 wide, corner radius 214, that assets/wheelai.svg draws on Apple's 1024 grid. Keep
# the logo's plate in that frame, or change it here too.
set -euo pipefail
cd "$(dirname "$0")/.."

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
qlmanage -t -s 1024 -o "$work" assets/wheelai.svg >/dev/null 2>&1
cat >"$work/clip.swift" <<'SWIFT'
import AppKit
let a = CommandLine.arguments
guard let image = NSImage(contentsOfFile: a[1]),
  let rep = NSBitmapImageRep(
    bitmapDataPlanes: nil, pixelsWide: 1024, pixelsHigh: 1024, bitsPerSample: 8,
    samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
    bytesPerRow: 0, bitsPerPixel: 0)
else { exit(1) }
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
NSBezierPath(
  roundedRect: NSRect(x: 70, y: 70, width: 884, height: 884), xRadius: 214, yRadius: 214
).addClip()
image.draw(in: NSRect(x: 0, y: 0, width: 1024, height: 1024))
NSGraphicsContext.restoreGraphicsState()
guard let png = rep.representation(using: .png, properties: [:]) else { exit(1) }
try png.write(to: URL(fileURLWithPath: a[2]))
SWIFT
swift "$work/clip.swift" "$work/wheelai.svg.png" "$work/icon.png"
mkdir "$work/WheelAI.iconset"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$work/icon.png" --out "$work/WheelAI.iconset/icon_${size}x${size}.png" >/dev/null
  double=$((size * 2))
  sips -z "$double" "$double" "$work/icon.png" --out "$work/WheelAI.iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$work/WheelAI.iconset" -o assets/WheelAI.icns
echo "assets/WheelAI.icns"
