#!/usr/bin/env bash
# Prints the next release version from the commits since the last v* tag, or nothing when there
# are no new commits. The first release uses the version in Cargo.toml.
#   feat!: or "BREAKING CHANGE"  -> major (minor while the version is 0.x)
#   feat:                        -> minor
#   anything else                -> patch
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
if grep -qE '^[a-z]+(\([^)]*\))?!:|^BREAKING[ -]CHANGE' <<<"$log"; then
  if ((major == 0)); then minor=$((minor + 1)); patch=0; else major=$((major + 1)); minor=0; patch=0; fi
elif grep -qE '^feat(\([^)]*\))?:' <<<"$log"; then
  minor=$((minor + 1)); patch=0
else
  patch=$((patch + 1))
fi
echo "$major.$minor.$patch"
