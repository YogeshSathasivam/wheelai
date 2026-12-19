#!/usr/bin/env bash
# Writes Markdown release notes for VERSION from the commits since the last v* tag.
#   scripts/release-notes.sh 0.2.0 > notes.md
set -euo pipefail
cd "$(dirname "$0")/.."

version=$1
repo=${GITHUB_REPOSITORY:-YogeshSathasivam/wheelai}
last=$(git describe --tags --abbrev=0 --match 'v[0-9]*.[0-9]*.[0-9]*' 2>/dev/null || true)
range=${last:+$last..}HEAD

section() {
  local title=$1 pattern=$2 lines
  lines=$(git log --no-merges --format="%h%x09%s" "$range" | grep -E "$pattern" || true)
  [[ -z "$lines" ]] && return 0
  echo "### $title"
  echo
  while IFS=$'\t' read -r sha subject; do
    echo "- ${subject#*: } ([\`$sha\`](https://github.com/$repo/commit/$sha))"
  done <<<"$lines"
  echo
}

section "Features" $'\tfeat(\\([^)]*\\))?!?:'
section "Fixes" $'\tfix(\\([^)]*\\))?!?:'
section "Other changes" $'\t(perf|refactor|docs|build|ci|chore|test|style)(\\([^)]*\\))?!?:|\t[^:]*$'

cat <<NOTES
### Install

**macOS**

\`\`\`bash
curl -fsSL https://raw.githubusercontent.com/$repo/main/scripts/install.sh | bash
\`\`\`

Or download **WheelAI-$version-macos.dmg** below, open it and drag **WheelAI** to
**Applications**, then follow the [first-launch step](https://github.com/$repo#install). macOS 13 or later, Apple silicon or Intel.

**Windows**

\`\`\`powershell
irm https://raw.githubusercontent.com/$repo/main/scripts/install.ps1 | iex
\`\`\`

Or download **WheelAI-$version-windows-x64-setup.exe** (**-arm64-setup.exe** for Arm PCs) below
and run it. Windows 11, x64 or Arm.

Already using WheelAI? It installs this update by itself; restart it from the menu bar or the
system tray when it asks.
NOTES
if [[ -n "$last" ]]; then
  echo
  echo "**Full changes:** https://github.com/$repo/compare/$last...v$version"
fi
