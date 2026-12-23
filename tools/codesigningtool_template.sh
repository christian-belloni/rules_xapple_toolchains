#!/bin/bash
# Generated adapter: rules_apple's codesigning tool CLI ->
# rules_apple_codesign's wrapper. rules_apple signs in place; the wrapper
# signs a copy, which is copied back.
set -euo pipefail

runfiles_root="${RUNFILES_DIR:-}"
if [[ -z "$runfiles_root" ]]; then
  if [[ -d "$0.runfiles" ]]; then
    runfiles_root="$0.runfiles"
  else
    echo "codesigningtool: runfiles not found" >&2
    exit 1
  fi
fi
resolve() {
  local path="$1"
  if [[ "$path" == ../* ]]; then
    path="${path#../}"
  fi
  echo "$runfiles_root/$path"
}

wrapper="$(resolve "%{wrapper}")"
identity="%{identity}"
certificate=""
if [[ -n "%{certificate}" ]]; then
  certificate="$(resolve "%{certificate}")"
fi
password_path=""
if [[ -n "%{password_path}" ]]; then
  password_path="$(resolve "%{password_path}")"
fi

input=""
entitlements=""
profile=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --codesign) shift 2 ;;
    --identity) identity="$2"; shift 2 ;;
    --entitlements) entitlements="$2"; shift 2 ;;
    --mobileprovision) profile="$2"; shift 2 ;;
    --force | --disable_timestamp | --disable_provisioning_profile) shift ;;
    --directory_to_sign | --target_to_sign) input="$2"; shift 2 ;;
    *) shift ;;
  esac
done
if [[ -z "$input" ]]; then
  echo "codesigningtool: no --directory_to_sign/--target_to_sign path" >&2
  exit 2
fi
if [[ -n "$profile" && -z "$entitlements" ]]; then
  echo "codesigningtool: entitlements must be provided when signing with a provisioning profile" >&2
  exit 2
fi

workdir=$(mktemp -d "${TMPDIR:-/tmp}/xapple-codesign.XXXXXX")
trap 'rm -rf "$workdir"' EXIT
output="$workdir/output"

args=(--input "$input" --output "$output")
if [[ -n "$identity" ]]; then
  args+=(--identity "$identity")
fi
if [[ -n "$certificate" ]]; then
  args+=(--certificate "$certificate")
fi
if [[ -n "$password_path" ]]; then
  args+=(--password-path "$password_path")
fi
if [[ -n "$entitlements" ]]; then
  args+=(--entitlements "$entitlements")
fi

"$wrapper" "${args[@]}"

# Sign in place: copy the signed output back over the original.
if [[ -d "$input" ]]; then
  cp -a "$output/." "$input/"
else
  cp -p "$output" "$input"
fi
