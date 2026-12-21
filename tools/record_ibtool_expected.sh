#!/bin/bash
# Records the Xcode oracle output for the ibtool fixtures.
#
# The outputs belong to Apple's tools and are intentionally not checked in:
# run this on a Mac, then use the recorded files with `cargo test`.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

for storyboard in "$root"/fixtures/ibtool/*/*.storyboard; do
  [ -e "$storyboard" ] || continue
  dir="$(dirname "$storyboard")"
  rm -rf "$dir/expected"
  mkdir -p "$dir/expected"
  xcrun ibtool \
    --compilation-directory "$dir/expected" \
    --errors --warnings --notices \
    --minimum-deployment-target 18.0 \
    --target-device iphone \
    --module Fixture \
    "$storyboard" >/dev/null
  echo "recorded $storyboard -> $dir/expected"
done
