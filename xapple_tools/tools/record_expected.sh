#!/bin/bash
# Records the Xcode oracle output for the actool fixtures.
#
# The outputs belong to Apple's tools and are intentionally not checked in:
# run this on a Mac, then use the recorded files with `cargo test` and
# `actool --xapple-dump-car`.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
fixtures=(
  simple
)

for fixture in "${fixtures[@]}"; do
  src="$root/fixtures/actool/$fixture/$(ls "$root/fixtures/actool/$fixture" | grep -v expected | head -1)"
  dest="$root/fixtures/actool/$fixture/expected"
  rm -rf "$dest"
  mkdir -p "$dest"
  xcrun --sdk macosx actool "$src" \
    --compile "$dest" \
    --platform macosx \
    --minimum-deployment-target 14.0 \
    --output-partial-info-plist "$dest/partial.plist" >/dev/null
  (cd "$dest" && shasum -a 256 Assets.car partial.plist > SHA256)
  echo "recorded $fixture -> $dest"
done
