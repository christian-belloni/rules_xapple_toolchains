#!/bin/bash
# Packages a portable, self-hostable macOS SDK tarball from a local Xcode.
#
# This is the only step that needs a Mac. The resulting archive is consumed on
# any host through hermetic-llvm's osx.from_archive(...) tag, for example:
#
#   osx = use_extension("@llvm//extensions:osx.bzl", "osx")
#   osx.from_archive(
#       urls = ["https://example.invalid/MacOSX.sdk.tar.gz"],
#       sha256 = "<printed by this script>",
#       strip_prefix = "MacOSX.sdk",
#       type = "tar.gz",
#   )
#   use_repo(osx, "macos_sdk")
#
# Apple's SDK license does not allow redistribution: host the archive yourself.
set -euo pipefail

platform="macosx"
output=""
device_table=""
include_xcode_swift=1
while [[ $# -gt 0 ]]; do
  case "$1" in
    --platform) platform="$2"; shift ;;
    --output) output="$2"; shift ;;
    --device-table) device_table="$2"; shift ;;
    --no-xcode-swift) include_xcode_swift=0 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
  shift
done

sdk_path=$(xcrun --sdk "$platform" --show-sdk-path)
sdk_dir=$(cd "$sdk_path" && pwd -P)
sdk_name=$(basename "$sdk_dir")
parent_dir=$(dirname "$sdk_dir")

if [[ -z "$output" ]]; then
  output="$PWD/dist/${sdk_name}.tar.gz"
fi
mkdir -p "$(dirname "$output")"

sdk_version=$(xcrun --sdk "$platform" --show-sdk-version)
sdk_build=$(xcrun --sdk "$platform" --show-sdk-build-version 2>/dev/null || true)
xcode_version=$(xcodebuild -version 2>/dev/null | head -1 | cut -d' ' -f2 || true)

echo "Packaging $sdk_dir" >&2

# Swift compiler resources that Xcode keeps in the toolchain rather than the
# SDK: legacy layout descriptions, back-deployment compatibility libraries and
# the runtime dylibs. Merged into the SDK's Swift standard library directory
# so consumers see one Darwin resource directory.
developer_dir="${DEVELOPER_DIR:-$(xcode-select -p)}"
toolchain_swift_dir="$developer_dir/Toolchains/XcodeDefault.xctoolchain/usr/lib/swift/$platform"
staging_dir=""
if [[ -d "$toolchain_swift_dir" || -n "$device_table" ]]; then
  staging_dir=$(mktemp -d "${TMPDIR:-/tmp}/sdk-staging.XXXXXX")
  trap 'rm -rf "$staging_dir"' EXIT
  # Hardlink the SDK tree; only the merged files take real space.
  if ! cp -a -l "$sdk_dir" "$staging_dir/$sdk_name" 2>/dev/null; then
    rm -rf "$staging_dir/$sdk_name"
    cp -a "$sdk_dir" "$staging_dir/$sdk_name"
  fi
fi
if [[ -d "$toolchain_swift_dir" ]]; then
  mkdir -p "$staging_dir/$sdk_name/usr/lib/swift"
  shopt -s nullglob
  toolchain_swift_files=(
    "$toolchain_swift_dir"/layouts-*.yaml
    "$toolchain_swift_dir"/libswiftCompatibility*.a
    "$toolchain_swift_dir"/*.dylib
  )
  shopt -u nullglob
  echo "Merging ${#toolchain_swift_files[@]} Swift toolchain file(s) from $toolchain_swift_dir" >&2
  cp -a "${toolchain_swift_files[@]}" "$staging_dir/$sdk_name/usr/lib/swift/"
fi
# Swift resource directory of the Xcode toolchain (shims, clang headers, host
# modules and this platform's modules). The Linux Swift compiler needs it to
# build the SDK's Darwin modules; kept apart from the SDK's own standard
# library so the two are never mixed.
toolchain_swift_root="$developer_dir/Toolchains/XcodeDefault.xctoolchain/usr/lib/swift"
if [[ -d "$toolchain_swift_root" && "$include_xcode_swift" == "1" ]]; then
  xcode_swift="$staging_dir/$sdk_name/usr/lib/xcode-swift"
  mkdir -p "$xcode_swift"
  # The complete Xcode Swift resource directory (clang headers, shims, host
  # runtime and platform modules): the importer sees exactly what a Mac build
  # gives it.
  cp -a -l "$toolchain_swift_root/." "$xcode_swift/" 2>/dev/null || \
    cp -a "$toolchain_swift_root/." "$xcode_swift/"
  if [[ -L "$xcode_swift/clang" ]]; then
    # Resolve against the source tree: the staged copy's target is not there.
    rm "$xcode_swift/clang"
    cp -RL "$toolchain_swift_root/clang" "$xcode_swift/clang"
  fi
  echo "Staged the Xcode Swift resource directory in $xcode_swift" >&2
fi
if [[ -n "$device_table" ]]; then
  # Canvas sizes for the ibtool storyboard compiler, consumed by the
  # xctoolrunner toolchain via --xapple-device-table.
  mkdir -p "$staging_dir/$sdk_name/usr/share/xapple"
  cp -a "$device_table" "$staging_dir/$sdk_name/usr/share/xapple/ibtool_devices.json"
fi
if [[ -n "$staging_dir" ]]; then
  parent_dir="$staging_dir"
fi

# Deterministic ordering and ownership. Extended attributes (resource forks)
# are dropped so Linux extraction sees a plain POSIX tree; symlinks inside the
# SDK are relative and preserved.
(
  cd "$parent_dir"
  find "$sdk_name" -print | LC_ALL=C sort | \
    COPYFILE_DISABLE=1 tar \
      --format=pax \
      --uid 0 --gid 0 --uname root --gname wheel \
      --exclude '*.DS_Store' \
      -cf - -T -
) | if [[ "$output" == *.zst ]]; then
  zstd -T0 -12 -q > "$output"
else
  gzip -9 > "$output"
fi

sha256=$(shasum -a 256 "$output" | cut -d' ' -f1)

manifest="${output%.tar.gz}.manifest.json"
cat > "$manifest" <<EOF
{
  "archive": "$(basename "$output")",
  "platform": "$platform",
  "sdk_name": "$sdk_name",
  "sdk_version": "$sdk_version",
  "sdk_build_version": "$sdk_build",
  "sha256": "$sha256",
  "strip_prefix": "$sdk_name",
  "xcode_version": "$xcode_version"
}
EOF

echo "archive:  $output" >&2
echo "manifest: $manifest" >&2
echo "sha256:   $sha256" >&2
echo "" >&2
if [[ "$platform" == "iphoneos" ]]; then
  archive_tag="ios_from_archive"
  consume_repo="ios_sdk"
else
  archive_tag="from_archive"
  consume_repo="macos_sdk"
fi
archive_type="tar.gz"
if [[ "$output" == *.zst ]]; then
  archive_type="tar.zst"
fi
echo "MODULE.bazel snippet:" >&2
cat >&2 <<EOF
osx = use_extension("@llvm//extensions:osx.bzl", "osx")
osx.${archive_tag}(
    urls = ["file://$(cd "$(dirname "$output")" && pwd)/$(basename "$output")"],
    sha256 = "$sha256",
    strip_prefix = "$sdk_name",
    type = "$archive_type",
)
use_repo(osx, "$consume_repo")
EOF
