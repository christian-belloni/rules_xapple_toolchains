#!/bin/bash
# Signs a Mach-O fixture through the codesigning adapter with rcodesign,
# both with the checked-in test certificate and ad-hoc, then verifies the
# result. Runs on Linux and macOS executors.
set -euo pipefail

adapter_certificate="$1"
adapter_adhoc="$2"
fixture="$3"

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

# Certificate-backed signing.
cp "$fixture" "$workdir/binary"
chmod +w "$workdir/binary"
"$adapter_certificate" --codesign /usr/bin/codesign --identity - --force \
  --disable_timestamp \
  --target_to_sign "$workdir/binary" --

rcodesign=$(find -L "${RUNFILES_DIR:-}" -type f -name rcodesign | head -1)
if [[ -z "$rcodesign" ]]; then
  echo "rcodesign not found in the adapter runfiles" >&2
  exit 1
fi
"$rcodesign" verify "$workdir/binary"
"$rcodesign" print-signature-info "$workdir/binary" | grep -q "CN=Test Signer" || {
  echo "signed binary does not carry the test certificate" >&2
  exit 1
}

# Ad-hoc signing (no certificate configured).
cp "$fixture" "$workdir/adhoc"
chmod +w "$workdir/adhoc"
"$adapter_adhoc" --codesign /usr/bin/codesign --identity - --force \
  --target_to_sign "$workdir/adhoc" -- 2> "$workdir/adhoc-stderr"
if grep -q "no certificate configured" "$workdir/adhoc-stderr"; then
  echo "unexpected ad-hoc warning: $(<"$workdir/adhoc-stderr")" >&2
  exit 1
fi
"$rcodesign" print-signature-info "$workdir/adhoc" | grep -q "ADHOC" || {
  echo "ad-hoc binary does not carry an ad-hoc signature" >&2
  exit 1
}

echo "portable signing OK"
