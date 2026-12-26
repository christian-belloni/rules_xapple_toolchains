#!/bin/bash
# Smoke test for the macOS application bundle. Uses bash builtins only.
set -euo pipefail

app=""
for candidate in "$TEST_SRCDIR/$TEST_WORKSPACE"/examples/macos_app/*.app; do
  if [[ -d "$candidate" ]]; then
    app="$candidate"
  fi
done

if [[ -z "$app" ]]; then
  echo "no .app bundle in runfiles" >&2
  exit 1
fi
if [[ ! -f "$app/Contents/Info.plist" ]]; then
  echo "missing Contents/Info.plist in $app" >&2
  exit 1
fi
if [[ ! -f "$app/Contents/MacOS/HelloApp" ]]; then
  echo "missing Contents/MacOS/HelloApp in $app" >&2
  exit 1
fi
for resource in Extra.plist Localizable.strings; do
  if [[ ! -f "$app/Contents/Resources/$resource" ]]; then
    echo "missing Contents/Resources/$resource in $app" >&2
    exit 1
  fi
done

echo "macOS application bundle OK: $app"
