#!/usr/bin/env bash
# Builds WheelAI.app into target/bundle and prints its path.
#
#   scripts/bundle-macos.sh               this Mac's architecture
#   scripts/bundle-macos.sh --universal   Apple silicon and Intel in one app (releases)
#
# WHEELAI_VERSION  the version to build. Only release builds set it, and only they update
#                  themselves; without it the app is a development build of the Cargo version.
# MAC_APP_SIGN     a code signing identity (name or SHA-1). Without it the app is signed ad hoc.
set -euo pipefail
cd "$(dirname "$0")/.."

universal=false
[[ "${1:-}" == "--universal" ]] && universal=true
version=${WHEELAI_VERSION:-$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)}
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "bundle-macos: bad version '$version'" >&2; exit 1; }

mkdir -p target/bundle
if $universal; then
  for target in aarch64-apple-darwin x86_64-apple-darwin; do
    cargo build --release --locked -p wheelai --target "$target"
  done
  bin=target/bundle/wheelai
  lipo -create -output "$bin" \
    target/aarch64-apple-darwin/release/wheelai target/x86_64-apple-darwin/release/wheelai
else
  cargo build --release --locked -p wheelai
  bin=target/release/wheelai
fi

app=target/bundle/WheelAI.app
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$bin" "$app/Contents/MacOS/wheelai"
cp assets/WheelAI.icns "$app/Contents/Resources/icon.icns"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>WheelAI</string>
  <key>CFBundleDisplayName</key><string>WheelAI</string>
  <key>CFBundleIdentifier</key><string>app.WheelAI.WheelAI</string>
  <key>CFBundleExecutable</key><string>wheelai</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>MIT License. Written by Yogesh and WheelAI contributors.</string>
</dict>
</plist>
PLIST
plutil -lint -s "$app/Contents/Info.plist"
codesign --force --timestamp=none --sign "${MAC_APP_SIGN:--}" "$app"
codesign --verify --strict "$app"
echo "$app"
