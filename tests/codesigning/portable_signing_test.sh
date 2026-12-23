#!/bin/bash
# Signs a Mach-O fixture through the codesigning adapter with the checked-in
# test certificate, then verifies it with rcodesign.
#
# Needs a Linux executor so the portable backend is selected:
#   bazel test --config=macos --config=nativelink \
#     //tests/codesigning:portable_signing_test
set -euo pipefail

adapter="$1"
fixture="$2"

# The portable backend only runs on Linux; elsewhere the adapter uses the
# native backend, which this test does not cover.
if [[ "$(uname -s)" != Linux ]]; then
  echo "skipping: the portable signing test needs a Linux executor"
  exit 0
fi

# cc_binary only produces Mach-O for an Apple target platform.
magic=$(od -An -tx1 -N4 "$fixture" | tr -d ' \n')
case "$magic" in
  cffaedfe | cefaedfe | cafebabe | feedface | feedfacf) ;;
  *)
    echo "skipping: fixture is not Mach-O (magic $magic)"
    exit 0
    ;;
esac

workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT
cp "$fixture" "$workdir/binary"
chmod +w "$workdir/binary"

"$adapter" --codesign /usr/bin/codesign --identity - --force \
  --target_to_sign "$workdir/binary" --

rcodesign=$(find "${RUNFILES_DIR:-}" -type f -name rcodesign | head -1)
if [[ -z "$rcodesign" ]]; then
  echo "rcodesign not found in the adapter runfiles" >&2
  exit 1
fi
"$rcodesign" verify "$workdir/binary"
"$rcodesign" print-signature-info "$workdir/binary" | grep -q "CN=Test Signer" || {
  echo "signed binary does not carry the test certificate" >&2
  exit 1
}

echo "portable signing OK"
