#!/bin/bash
# Packages the iOS and macOS SDK archives and records the ibtool device table.
#
# Must run on a Mac (it drives xcrun and ibtool):
#
#   bazel run //tools:package_sdks -- \
#     --device-table "$PWD/tools/ibtool_devices.json"
#
# Options:
#   --platform iphoneos|macosx|all   SDK archives to build (default: all)
#   --output-dir <dir>              where the SDK archives go (default: dist)
#   --device-table <path>           where to write the ibtool device table
#                                   (default: <output-dir>/ibtool_devices.json)
set -euo pipefail

resolve_runfile() {
  local path="$1"
  # The top-level runfiles directory is named after the main repository
  # (the consumer's workspace when run as @rules_xapple_toolchains//...), and
  # this module's files live under its own repository name.
  local root candidate
  for root in "${RUNFILES_DIR:-}" "$0.runfiles"; do
    [[ -n "$root" && -d "$root" ]] || continue
    for candidate in "$root/$path" "$root"/*/"$path"; do
      if [[ -e "$candidate" ]]; then
        echo "$candidate"
        return 0
      fi
    done
  done
  echo "$path"
}

platform=all
output_dir=dist
device_table=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --platform) platform="$2"; shift 2 ;;
    --output-dir) output_dir="$2"; shift 2 ;;
    --device-table) device_table="$2"; shift 2 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done
if [[ -z "$device_table" ]]; then
  device_table="$output_dir/ibtool_devices.json"
fi

tool="$(resolve_runfile tools/crates/xctoolrunner/xctoolrunner)"
mkdir -p "$output_dir"
"$(resolve_runfile tools/ibtool_device_table.sh)" "$tool" "$device_table"

case "$platform" in
  all) platforms=(iphoneos macosx) ;;
  iphoneos|macosx) platforms=("$platform") ;;
  *) echo "unknown platform: $platform" >&2; exit 2 ;;
esac
for sdk_platform in "${platforms[@]}"; do
  extra=()
  # The Swift toolchain reads the Xcode resource directory from the macOS
  # SDK for every target, so the iPhoneOS archive does not carry it.
  if [[ "$sdk_platform" == "iphoneos" ]]; then
    extra+=(--no-xcode-swift)
  fi
  "$(resolve_runfile tools/make_macos_sdk_tarball.sh)" \
    --platform "$sdk_platform" \
    --device-table "$device_table" \
    "${extra[@]}" \
    --output "$output_dir/$sdk_platform.sdk.tar.gz"
done
