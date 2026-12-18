#!/usr/bin/env bash
# Builds WheelAI from source and installs it as ~/Applications/WheelAI.app with the pinned Rune
# installer, which swaps bundles atomically and relaunches the app. An installed app is what
# macOS needs for Open at login. Source builds are development builds: they don't auto-update.
set -euo pipefail
cd "$(dirname "$0")/.."

app=$(scripts/bundle-macos.sh | tail -n 1)
rune=$(cargo metadata --format-version 1 --locked |
  python3 -c 'import json,sys,os; m=json.load(sys.stdin); print(next(os.path.dirname(os.path.dirname(os.path.dirname(p["manifest_path"]))) for p in m["packages"] if p["name"]=="rune-shell"))')
"$rune/scripts/mac-app" --name WheelAI --id app.WheelAI.WheelAI --exe wheelai --bundle "$app"
