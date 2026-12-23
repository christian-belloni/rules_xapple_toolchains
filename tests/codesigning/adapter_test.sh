#!/bin/bash
# Exercises the rules_apple -> rules_apple_codesign argument translation of
# codesigningtool_template.sh with a stub wrapper that records its argv.
set -euo pipefail

template="$1"
stub="$2"

workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT

# Fake runfiles tree: the template resolves the wrapper below its root. The
# wrapper sits under the canonical main-repository directory, which the
# template's short path does not include.
runfiles="$workdir/runfiles"
mkdir -p "$runfiles/_main/stub"
cp "$stub" "$runfiles/_main/stub/wrapper"
chmod +x "$runfiles/_main/stub/wrapper"
export RUNFILES_DIR="$runfiles"

launcher="$workdir/adapter.sh"
sed -e 's|%{wrapper}|stub/wrapper|g' \
    -e 's|%{identity}||g' \
    -e 's|%{certificate}||g' \
    -e 's|%{password_path}||g' \
    "$template" > "$launcher"
chmod +x "$launcher"

record="$workdir/record"
export RECORD_FILE="$record"

mkdir -p "$workdir/Frameworks/One.framework" "$workdir/Frameworks/Two.framework"
printf 'binary' > "$workdir/Frameworks/One.framework/One"
printf 'binary' > "$workdir/Frameworks/Two.framework/Two"
printf 'binary' > "$workdir/tool"
printf 'entitlements' > "$workdir/entitlements.plist"

# Missing directory: rules_apple's tool is a no-op.
"$launcher" --codesign /usr/bin/codesign --identity - --force \
  --directory_to_sign "$workdir/Missing.frameworks" --
[[ ! -s "$record" ]] || { echo "missing directory was signed: $(<"$record")" >&2; exit 1; }

# A directory signs each non-hidden entry, not the directory itself; hidden
# entries are ignored.
mkdir -p "$workdir/Frameworks/.hidden"
"$launcher" --codesign /usr/bin/codesign --identity - --force \
  --disable_timestamp \
  --entitlements "$workdir/entitlements.plist" \
  --directory_to_sign "$workdir/Frameworks" --

expected_entries=(
  "--input $workdir/Frameworks/One.framework --output"
  "--input $workdir/Frameworks/Two.framework --output"
)
lines=()
while IFS= read -r line; do lines+=("$line"); done < "$record"
[[ ${#lines[@]} -eq 2 ]] || { echo "expected 2 invocations, got ${#lines[@]}: ${lines[*]}" >&2; exit 1; }
for index in "${!expected_entries[@]}"; do
  line="${lines[$index]}"
  [[ "$line" == "${expected_entries[$index]}"* ]] || {
    echo "unexpected invocation $index: $line" >&2; exit 1
  }
  [[ "$line" == *"--identity -"* ]] || { echo "identity not forwarded: $line" >&2; exit 1; }
  [[ "$line" == *"--entitlements $workdir/entitlements.plist"* ]] || {
    echo "entitlements not forwarded: $line" >&2; exit 1
  }
  [[ "$line" == *"--timestamp-url none"* ]] || {
    echo "disable_timestamp not translated: $line" >&2; exit 1
  }
done

# A target signs directly; --signed_path entries are skipped.
: > "$record"
"$launcher" --codesign /usr/bin/codesign --identity - \
  --target_to_sign "$workdir/tool" \
  --target_to_sign "$workdir/Frameworks/One.framework/One" \
  --signed_path "$workdir/Frameworks/One.framework/One" --

lines=()
while IFS= read -r line; do lines+=("$line"); done < "$record"
[[ ${#lines[@]} -eq 1 ]] || { echo "expected 1 invocation, got ${#lines[@]}: ${lines[*]}" >&2; exit 1; }
[[ "${lines[0]}" == "--input $workdir/tool --output"* ]] || {
  echo "unexpected target invocation: ${lines[0]}" >&2; exit 1
}

# Everything is already signed: no-op.
: > "$record"
"$launcher" --codesign /usr/bin/codesign --identity - \
  --target_to_sign "$workdir/tool" --signed_path "$workdir/tool" --
[[ ! -s "$record" ]] || { echo "signed path was signed again" >&2; exit 1; }

echo "codesigningtool adapter OK"
