#!/bin/bash
# Exercises the rules_apple -> rules_apple_codesign argument translation of
# codesigningtool_template.sh with a stub wrapper that records its argv.
set -euo pipefail

template="$1"
stub="$2"

workdir="$(mktemp -d)"
trap 'chmod -R u+w "$workdir" 2>/dev/null || true; rm -rf "$workdir"' EXIT

# Fake runfiles tree: the template resolves the wrapper and credentials below
# its root. The wrapper sits under the canonical main-repository directory,
# which the template's short path does not include.
runfiles="$workdir/runfiles"
mkdir -p "$runfiles/_main/stub" "$runfiles/_main/certs"
cp "$stub" "$runfiles/_main/stub/wrapper"
chmod +x "$runfiles/_main/stub/wrapper"
printf 'certificate' > "$runfiles/_main/certs/test.p12"
printf 'password\n' > "$runfiles/_main/certs/password.txt"
export RUNFILES_DIR="$runfiles"

make_launcher() {
  local output="$1"
  local certificate="$2"
  local password="$3"
  sed -e 's|%{wrapper}|stub/wrapper|g' \
      -e "s|%{certificate}|${certificate}|g" \
      -e "s|%{password_path}|${password}|g" \
      "$template" > "$output"
  chmod +x "$output"
}

ad_hoc="$workdir/adapter-adhoc.sh"
certified="$workdir/adapter-cert.sh"
make_launcher "$ad_hoc" "" ""
make_launcher "$certified" "certs/test.p12" "certs/password.txt"

record="$workdir/record"
export RECORD_FILE="$record"

mkdir -p "$workdir/Frameworks/One.framework" "$workdir/Frameworks/Two.framework"
printf 'binary' > "$workdir/Frameworks/One.framework/One"
printf 'binary' > "$workdir/Frameworks/Two.framework/Two"
printf 'binary' > "$workdir/tool"
printf 'entitlements' > "$workdir/entitlements.plist"
printf 'profile' > "$workdir/profile.provisionprofile"

read_record() {
  lines=()
  if [[ -s "$record" ]]; then
    while IFS= read -r line; do lines+=("$line"); done < "$record"
  fi
}

# Missing directory: rules_apple's tool is a no-op.
"$ad_hoc" --codesign /usr/bin/codesign --identity - --force \
  --directory_to_sign "$workdir/Missing.frameworks" --
[[ ! -s "$record" ]] || { echo "missing directory was signed: $(<"$record")" >&2; exit 1; }

# Ad-hoc target: no identity or certificate is forwarded to rcodesign.
"$ad_hoc" --codesign /usr/bin/codesign --identity - \
  --target_to_sign "$workdir/tool" --
read_record
[[ ${#lines[@]} -eq 1 ]] || { echo "expected 1 ad-hoc invocation, got ${#lines[@]}: ${lines[*]}" >&2; exit 1; }
[[ "${lines[0]}" == "--input $workdir/tool --output"* ]] || {
  echo "unexpected ad-hoc invocation: ${lines[0]}" >&2; exit 1
}
for forbidden in --identity --certificate --password-path --entitlements; do
  if [[ "${lines[0]}" == *"$forbidden"* ]]; then
    echo "ad-hoc invocation unexpectedly forwarded $forbidden: ${lines[0]}" >&2; exit 1
  fi
done

# Profile + directory without entitlements (rules_apple's nested frameworks
# signing invocation): succeeds, warns about missing certificate, and does not
# forward the profile.
: > "$record"
"$ad_hoc" --codesign /usr/bin/codesign \
  --mobileprovision "$workdir/profile.provisionprofile" \
  --force \
  --directory_to_sign "$workdir/Frameworks" \
  -- --options runtime --timestamp 2> "$workdir/stderr"
grep -q "no certificate configured; signing ad-hoc" "$workdir/stderr" || {
  echo "missing warning for profile without certificate" >&2; exit 1
}
read_record
[[ ${#lines[@]} -eq 2 ]] || { echo "expected 2 directory invocations, got ${#lines[@]}: ${lines[*]}" >&2; exit 1; }
for index in 0 1; do
  line="${lines[$index]}"
  [[ "$line" == "--input $workdir/Frameworks/"*" --output"* ]] || {
    echo "unexpected directory invocation $index: $line" >&2; exit 1
  }
  if [[ "$line" == *"--mobileprovision"* || "$line" == *"--identity"* || "$line" == *"--entitlements"* ]]; then
    echo "profile invocation forwarded forbidden argument: $line" >&2; exit 1
  fi
done

# Configured certificate + profile: certificate is forwarded, no warning, and
# entitlements/timestamp are translated for the bundle.
: > "$record"
"$certified" --codesign /usr/bin/codesign \
  --mobileprovision "$workdir/profile.provisionprofile" \
  --entitlements "$workdir/entitlements.plist" \
  --force --disable_timestamp \
  --target_to_sign "$workdir/tool" -- 2> "$workdir/cert-stderr"
[[ ! -s "$workdir/cert-stderr" ]] || {
  echo "unexpected stderr in certificate test: $(<"$workdir/cert-stderr")" >&2; exit 1
}
read_record
[[ ${#lines[@]} -eq 1 ]] || { echo "expected 1 certified invocation, got ${#lines[@]}: ${lines[*]}" >&2; exit 1; }
line="${lines[0]}"
[[ "$line" == *"--certificate $runfiles/_main/certs/test.p12"* ]] || {
  echo "certificate not forwarded: $line" >&2; exit 1
}
[[ "$line" == *"--password-path $runfiles/_main/certs/password.txt"* ]] || {
  echo "password file not forwarded: $line" >&2; exit 1
}
[[ "$line" == *"--entitlements $workdir/entitlements.plist"* ]] || {
  echo "entitlements not forwarded: $line" >&2; exit 1
}
[[ "$line" == *"--timestamp-url none"* ]] || {
  echo "disable_timestamp not translated: $line" >&2; exit 1
}
if [[ "$line" == *"--identity"* || "$line" == *"--mobileprovision"* ]]; then
  echo "certified invocation forwarded native-only argument: $line" >&2; exit 1
fi

# A directory signs each non-hidden entry, not the directory itself; hidden
# entries are ignored.
rm -rf "$workdir/Frameworks"
mkdir -p "$workdir/Frameworks/One.framework" "$workdir/Frameworks/Two.framework" "$workdir/Frameworks/.hidden"
printf 'binary' > "$workdir/Frameworks/One.framework/One"
printf 'binary' > "$workdir/Frameworks/Two.framework/Two"
: > "$record"
"$ad_hoc" --codesign /usr/bin/codesign --identity - --force \
  --disable_timestamp \
  --entitlements "$workdir/entitlements.plist" \
  --directory_to_sign "$workdir/Frameworks" --
read_record
[[ ${#lines[@]} -eq 2 ]] || { echo "expected 2 invocations, got ${#lines[@]}: ${lines[*]}" >&2; exit 1; }
for index in 0 1; do
  line="${lines[$index]}"
  [[ "$line" == *"--entitlements $workdir/entitlements.plist"* ]] || {
    echo "entitlements not forwarded: $line" >&2; exit 1
  }
  [[ "$line" == *"--timestamp-url none"* ]] || {
    echo "disable_timestamp not translated: $line" >&2; exit 1
  }
done

# Non-ad-hoc identity without a certificate still warns and falls back to
# ad-hoc.
: > "$record"
"$ad_hoc" --codesign /usr/bin/codesign \
  --identity "Developer ID Application: Example" \
  --target_to_sign "$workdir/tool" -- 2> "$workdir/identity-stderr"
grep -q "no certificate configured; signing ad-hoc" "$workdir/identity-stderr" || {
  echo "missing warning for identity without certificate" >&2; exit 1
}
read_record
[[ ${#lines[@]} -eq 1 ]] || { echo "expected 1 identity fallback invocation, got ${#lines[@]}" >&2; exit 1; }
if [[ "${lines[0]}" == *"--identity"* ]]; then
  echo "identity was forwarded without certificate: ${lines[0]}" >&2; exit 1
fi

# A target signs directly; --signed_path entries are skipped.
: > "$record"
"$ad_hoc" --codesign /usr/bin/codesign --identity - \
  --target_to_sign "$workdir/tool" \
  --target_to_sign "$workdir/Frameworks/One.framework/One" \
  --signed_path "$workdir/Frameworks/One.framework/One" --
read_record
[[ ${#lines[@]} -eq 1 ]] || { echo "expected 1 invocation, got ${#lines[@]}: ${lines[*]}" >&2; exit 1; }
[[ "${lines[0]}" == "--input $workdir/tool --output"* ]] || {
  echo "unexpected target invocation: ${lines[0]}" >&2; exit 1
}

# Everything is already signed: no-op.
: > "$record"
"$ad_hoc" --codesign /usr/bin/codesign --identity - \
  --target_to_sign "$workdir/tool" --signed_path "$workdir/tool" --
[[ ! -s "$record" ]] || { echo "signed path was signed again" >&2; exit 1; }

# Read-only destination trees and files (Bazel outputs and earlier signing
# steps) are made writable before the signed output is copied back.
mkdir -p "$workdir/ReadOnly.bundle/Contents/_CodeSignature"
printf 'binary' > "$workdir/ReadOnly.bundle/Contents/MacOSBinary"
printf 'resource' > "$workdir/ReadOnly.bundle/Contents/_CodeSignature/CodeResources"
chmod 444 "$workdir/ReadOnly.bundle/Contents/MacOSBinary" \
  "$workdir/ReadOnly.bundle/Contents/_CodeSignature/CodeResources"
chmod 555 "$workdir/ReadOnly.bundle/Contents/_CodeSignature" \
  "$workdir/ReadOnly.bundle/Contents" "$workdir/ReadOnly.bundle"
printf 'binary' > "$workdir/readonly_tool"
chmod 444 "$workdir/readonly_tool"
: > "$record"
"$ad_hoc" --codesign /usr/bin/codesign --identity - --force \
  --target_to_sign "$workdir/ReadOnly.bundle" \
  --target_to_sign "$workdir/readonly_tool" --
read_record
[[ ${#lines[@]} -eq 2 ]] || {
  echo "expected 2 read-only copy-back invocations, got ${#lines[@]}: ${lines[*]}" >&2; exit 1
}

echo "codesigningtool adapter OK"
