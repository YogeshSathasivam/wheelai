#!/usr/bin/env bash
# Installs the latest WheelAI release:
#
#   curl -fsSL https://raw.githubusercontent.com/YogeshSathasivam/wheelai/main/scripts/install.sh | bash
#
# It downloads the release zip from GitHub, checks its SHA-256 and code signature, and installs
# WheelAI.app into /Applications if a copy is already there, otherwise ~/Applications. Files that
# curl downloads aren't quarantined, so macOS opens the app without the unidentified-developer
# prompt. Run it again at any time to reinstall the latest version.
#
# WHEELAI_DIR      install into this folder instead
# WHEELAI_VERSION  install this version instead of the latest, e.g. 0.2.0
# WHEELAI_NO_OPEN  set to 1 to install without opening WheelAI
set -euo pipefail

main() {
  local repo=${WHEELAI_REPO:-YogeshSathasivam/wheelai}
  local base=${WHEELAI_DOWNLOAD_BASE:-https://github.com/$repo/releases}
  # HTTPS only, except for a local test server named in WHEELAI_DOWNLOAD_BASE.
  local proto='=https'
  [[ -n "${WHEELAI_DOWNLOAD_BASE:-}" ]] && proto='=https,http'

  [[ "$(uname -s)" == Darwin ]] || fail "This installer is for macOS. On Windows 11, run this in PowerShell:
  irm https://raw.githubusercontent.com/$repo/main/scripts/install.ps1 | iex"
  local major
  major=$(sw_vers -productVersion | cut -d. -f1)
  ((major >= 13)) || fail "WheelAI needs macOS 13 or later."

  local version=${WHEELAI_VERSION:-}
  if [[ -z "$version" ]]; then
    say "Finding the latest release"
    local latest
    latest=$(curl -fsSLI --proto "$proto" -o /dev/null -w '%{url_effective}' "$base/latest") ||
      fail "Couldn't reach GitHub. Check your connection and try again."
    version=${latest##*/v}
  fi
  version=${version#v}
  [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "No WheelAI release is published yet."

  local dir=${WHEELAI_DIR:-}
  if [[ -z "$dir" ]]; then
    if [[ -d /Applications/WheelAI.app && -w /Applications ]]; then
      dir=/Applications
    else
      dir=$HOME/Applications
    fi
  fi
  mkdir -p "$dir"
  local app=$dir/WheelAI.app

  work=$(mktemp -d)
  trap 'rm -rf "${work:-}"' EXIT
  local zip=WheelAI-$version-macos.zip
  say "Downloading WheelAI $version"
  curl -fL --progress-bar --proto "$proto" -o "$work/$zip" "$base/download/v$version/$zip" ||
    fail "Couldn't download $zip."
  curl -fsSL --proto "$proto" -o "$work/$zip.sha256" "$base/download/v$version/$zip.sha256" ||
    fail "Couldn't download the checksum for $zip."

  say "Checking the download"
  (cd "$work" && shasum -a 256 -c -s "$zip.sha256") ||
    fail "The download doesn't match its checksum, so nothing was installed. Try again."
  ditto -x -k "$work/$zip" "$work/unpacked"
  local new=$work/unpacked/WheelAI.app
  [[ -d "$new/Contents/MacOS" && ! -L "$new" ]] || fail "The download isn't a WheelAI app."
  [[ "$(plutil -extract CFBundleIdentifier raw -o - "$new/Contents/Info.plist")" == app.WheelAI.WheelAI ]] ||
    fail "The download isn't a WheelAI app."
  codesign --verify --deep --strict "$new" 2>/dev/null ||
    fail "The download's signature is broken, so nothing was installed."

  # Quit the copy being replaced, then swap it out in one move.
  local running
  running=$(pgrep -f "^$app/Contents/MacOS/" || true)
  if [[ -n "$running" ]]; then
    say "Quitting WheelAI"
    osascript -e 'tell application id "app.WheelAI.WheelAI" to quit' >/dev/null 2>&1 || true
    for _ in {1..25}; do
      pgrep -f "^$app/Contents/MacOS/" >/dev/null || break
      sleep 0.2
    done
    pkill -f "^$app/Contents/MacOS/" 2>/dev/null || true
  fi
  say "Installing into $dir"
  local staged=$dir/.WheelAI.app.installing
  rm -rf "$staged"
  ditto "$new" "$staged"
  xattr -cr "$staged" 2>/dev/null || true
  if [[ -e "$app" ]]; then
    mv "$app" "$work/previous.app"
  fi
  mv "$staged" "$app" || {
    [[ -e "$work/previous.app" ]] && mv "$work/previous.app" "$app"
    fail "Couldn't install into $dir."
  }

  echo
  echo "WheelAI $version is installed in $app."
  echo "It updates itself from now on."
  if [[ "${WHEELAI_NO_OPEN:-}" != 1 ]]; then
    open "$app"
    echo "On its Home page, click Allow… next to Accessibility and turn WheelAI on."
    echo "If it was allowed before but shows Not allowed, remove WheelAI from that list (−)"
    echo "and click Allow… again."
  fi
}

say() { printf '\033[1m==>\033[0m %s\n' "$1"; }
fail() {
  printf '\033[1;31mError:\033[0m %s\n' "$1" >&2
  exit 1
}

# Everything runs from main, so a partly downloaded script does nothing.
main "$@"
