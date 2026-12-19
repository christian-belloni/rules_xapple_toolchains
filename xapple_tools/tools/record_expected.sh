#!/bin/bash
# Records the Xcode oracle output for the actool fixtures.
#
# The outputs belong to Apple's tools and are intentionally not checked in:
# run this on a Mac, then use the recorded files with `cargo test` and
# `actool --xapple-dump-car`.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
repo="$(cd "$root/.." && pwd)"

record() {
  local name="$1" src="$2"
  shift 2
  local dest="$root/fixtures/actool/$name/expected"
  rm -rf "$dest"
  mkdir -p "$dest"
  xcrun --sdk macosx actool "$repo/$src" \
    --compile "$dest" \
    --platform macosx \
    --minimum-deployment-target 14.0 \
    --output-partial-info-plist "$dest/partial.plist" \
    "$@" >/dev/null
  (cd "$dest" && shasum -a 256 Assets.car partial.plist > SHA256)
  echo "recorded $name -> $dest"
}

record simple   xapple_tools/fixtures/actool/simple/Simple.xcassets
record images   examples/macos_app_resources/Images.xcassets
record scales   examples/macos_app_resources/ImagesScales.xcassets
record colors   examples/macos_app_resources/Colors.xcassets
record appicon  examples/macos_app_resources/AppIcons.xcassets \
  --app-icon AppIcon --include-all-app-icons
record appearances examples/macos_app_resources/Appearances.xcassets
