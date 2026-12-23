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
  if [[ -e "$runfiles_root/$path" ]]; then
    echo "$runfiles_root/$path"
    return
  fi
  # Main repository files live under the canonical repository directory
  # (_main), which short_path does not include; the repository name is not
  # known at generation time.
  local candidate
  for candidate in "$runfiles_root"/*/"$path"; do
    if [[ -e "$candidate" ]]; then
      echo "$candidate"
      return
    fi
  done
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

targets=()
directories=()
signed=()
entitlements=""
profile=""
disable_timestamp=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --codesign) shift 2 ;;
    --identity) identity="$2"; shift 2 ;;
    --entitlements) entitlements="$2"; shift 2 ;;
    --mobileprovision) profile="$2"; shift 2 ;;
    --signed_path) signed+=("$2"); shift 2 ;;
    --force | --disable_provisioning_profile) shift ;;
    --disable_timestamp) disable_timestamp=1; shift ;;
    --directory_to_sign) directories+=("$2"); shift 2 ;;
    --target_to_sign) targets+=("$2"); shift 2 ;;
    --) shift; break ;;
    *) shift ;;
  esac
done

if [[ -n "$profile" && -z "$entitlements" ]]; then
  echo "codesigningtool: entitlements must be provided when signing with a provisioning profile" >&2
  exit 2
fi

# rules_apple's --directory_to_sign signs each non-hidden entry of the
# directory, and does nothing when the directory does not exist (an empty
# Frameworks directory, for example).
paths=("${targets[@]+"${targets[@]}"}")
for directory in "${directories[@]+"${directories[@]}"}"; do
  [[ -d "$directory" ]] || continue
  for entry in "$directory"/*; do
    [[ -e "$entry" ]] || continue
    paths+=("$entry")
  done
done

# --signed_path entries were signed by an earlier invocation; signing them
# again could attach the bundle's entitlements to a framework.
unsigned=()
for path in "${paths[@]+"${paths[@]}"}"; do
  already_signed=0
  for signed_path in "${signed[@]+"${signed[@]}"}"; do
    if [[ "$path" == "$signed_path" ]]; then
      already_signed=1
      break
    fi
  done
  if (( ! already_signed )); then
    unsigned+=("$path")
  fi
done

if [[ ${#unsigned[@]} -eq 0 ]]; then
  exit 0
fi

workdir=$(mktemp -d "${TMPDIR:-/tmp}/xapple-codesign.XXXXXX")
trap 'rm -rf "$workdir"' EXIT

index=0
for input in "${unsigned[@]}"; do
  index=$((index + 1))
  output="$workdir/output-$index"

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
  if (( disable_timestamp )); then
    args+=(--timestamp-url none)
  fi

  "$wrapper" "${args[@]}"

  # Sign in place: copy the signed output back over the original.
  if [[ -d "$input" ]]; then
    cp -a "$output/." "$input/"
  else
    cp -p "$output" "$input"
  fi
done
