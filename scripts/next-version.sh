#!/usr/bin/env bash
# Prints the next release version from the commits since the last v* tag, or nothing when there
# are no new commits. The first release uses the version in Cargo.toml.
#   feat!: or "BREAKING CHANGE"  -> major (minor while the version is 0.x)
#   feat:                        -> minor
#   anything else                -> patch
# A "Release-As: X.Y.Z" line in a commit message picks that version instead, for a deliberate
# jump such as 1.0.0. It must be newer than the last release.
set -euo pipefail
cd "$(dirname "$0")/.."

last=$(git describe --tags --abbrev=0 --match 'v[0-9]*.[0-9]*.[0-9]*' 2>/dev/null || true)
if [[ -z "$last" ]]; then
  sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1
  exit 0
fi
log=$(git log --no-merges --format='%s%n%b' "$last..HEAD")
[[ -z "$(git rev-list "$last..HEAD")" ]] && exit 0

IFS=. read -r major minor patch <<<"${last#v}"
wanted=$(sed -nE 's/^Release-As: ([0-9]+\.[0-9]+\.[0-9]+)[[:space:]]*$/\1/p' <<<"$log" | head -n 1)
if [[ -n "$wanted" ]]; then
  IFS=. read -r a b c <<<"$wanted"
  if ((a < major || (a == major && (b < minor || (b == minor && c <= patch))))); then
    echo "Release-As: $wanted isn't newer than $last" >&2
    exit 1
  fi
  echo "$wanted"
  exit 0
fi
if grep -qE '^[a-z]+(\([^)]*\))?!:|^BREAKING[ -]CHANGE' <<<"$log"; then
  if ((major == 0)); then minor=$((minor + 1)); patch=0; else major=$((major + 1)); minor=0; patch=0; fi
elif grep -qE '^feat(\([^)]*\))?:' <<<"$log"; then
  minor=$((minor + 1)); patch=0
else
  patch=$((patch + 1))
fi
echo "$major.$minor.$patch"
