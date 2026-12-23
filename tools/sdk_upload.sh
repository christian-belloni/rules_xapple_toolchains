#!/bin/bash
# Uploads an SDK archive to S3 and prints the MODULE.bazel snippet that makes
# the toolchain consume it (see the README).
#
# Run on a Mac (the SDK archives are Mac-only to produce):
#
#   # Package the iPhoneOS SDK and upload it in one step:
#   bazel run @rules_xapple_toolchains//tools:sdk_upload -- \
#     --bucket s3://my-bucket/sdks --package --sdk iphoneos
#
#   # Or upload an already packaged archive:
#   bazel run @rules_xapple_toolchains//tools:sdk_upload -- \
#     --bucket s3://my-bucket/sdks --file dist/iphoneos.sdk.tar.gz
#
# The AWS CLI comes from the hermetic rules_aws toolchain (@aws//:aws); a
# system install is only used when the script runs outside of Bazel. s3://
# URLs are downloaded again through Bazel's downloader with rules_s3's
# credential helper.
set -euo pipefail

# Defaults from the Bazel build settings (//tools:s3_bucket, s3_endpoint,
# aws_profile, ca_bundle); command line flags below override them.
find_runfile() {
  local path="$1" root candidate
  for root in "${RUNFILES_DIR:-}" "$0.runfiles"; do
    [[ -n "$root" && -d "$root" ]] || continue
    for candidate in "$root/$path" "$root"/*/"$path"; do
      if [[ -e "$candidate" ]]; then
        echo "$candidate"
        return 0
      fi
    done
  done
  return 1
}
config=$(find_runfile tools/sdk_config.sh || true)
if [[ -n "$config" ]]; then
  # shellcheck disable=SC1090
  source "$config"
fi
if [[ -n "${AWS_PROFILE:-}" ]]; then
  export AWS_PROFILE
fi
# The hermetic AWS CLI does not read the macOS keychain, so when no CA bundle
# is configured derive one from the keychains: endpoints trusted by the system
# then work like they do for other tools.
ca_bundle_tmp=""
if [[ -z "${AWS_CA_BUNDLE:-}" && "$(uname -s)" == "Darwin" ]] && command -v security >/dev/null 2>&1; then
  ca_bundle_tmp=$(mktemp "${TMPDIR:-/tmp}/xapple-ca-bundle.XXXXXX")
  for keychain in \
    /System/Library/Keychains/SystemRootCertificates.keychain \
    /Library/Keychains/System.keychain \
    "$HOME"/Library/Keychains/login.keychain*; do
    [[ -f "$keychain" ]] || continue
    security find-certificate -a -p "$keychain" >>"$ca_bundle_tmp" 2>/dev/null || true
  done
  if [[ -s "$ca_bundle_tmp" ]]; then
    export AWS_CA_BUNDLE="$ca_bundle_tmp"
    echo "using a CA bundle derived from the macOS keychain" >&2
  else
    rm -f "$ca_bundle_tmp"
    ca_bundle_tmp=""
  fi
fi
if [[ -n "${AWS_CA_BUNDLE:-}" ]]; then
  export AWS_CA_BUNDLE
fi
package_dir=""
trap 'if [[ -n "$ca_bundle_tmp" ]]; then rm -f "$ca_bundle_tmp"; fi; if [[ -n "$package_dir" ]]; then rm -rf "$package_dir"; fi' EXIT

bucket="${S3_BUCKET:-}"
file=""
package=false
device_table=""
sdk="iphoneos"
endpoint="${S3_ENDPOINT:-}"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --bucket) bucket="$2"; shift 2 ;;
    --device-table) device_table="$2"; shift 2 ;;
    --endpoint-url) endpoint="$2"; shift 2 ;;
    --file) file="$2"; shift 2 ;;
    --package) package=true; shift ;;
    --sdk) sdk="$2"; shift 2 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done
usage="usage: sdk_upload --bucket s3://bucket/prefix (--package [--device-table <json>] | --file <sdk.tar.gz>) [--sdk iphoneos|macosx|all] [--endpoint-url URL]"
if [[ -z "$bucket" ]]; then
  echo "$usage" >&2
  exit 2
fi
if $package && [[ -n "$file" ]]; then
  echo "error: --package and --file are mutually exclusive" >&2
  exit 2
fi
if ! $package && [[ -z "$file" ]]; then
  echo "$usage" >&2
  exit 2
fi
case "$sdk" in
  iphoneos | macosx) ;;
  all)
    if ! $package; then
      echo "error: --sdk all packages both SDKs; pass --package instead of --file" >&2
      exit 2
    fi
    for platform in iphoneos macosx; do
      platform_args=(--bucket "$bucket" --package --sdk "$platform")
      if [[ -n "$endpoint" ]]; then
        platform_args+=(--endpoint-url "$endpoint")
      fi
      if [[ -n "$device_table" ]]; then
        platform_args+=(--device-table "$device_table")
      fi
      "$0" "${platform_args[@]}"
    done
    exit 0
    ;;
  *) echo "unknown sdk: $sdk (expected iphoneos, macosx or all)" >&2; exit 2 ;;
esac

if $package; then
  packager=$(find_runfile tools/make_macos_sdk_tarball.sh || true)
  if [[ -z "$packager" ]]; then
    echo "error: tools/make_macos_sdk_tarball.sh is not in runfiles" >&2
    exit 1
  fi
  package_dir=$(mktemp -d "${TMPDIR:-/tmp}/xapple-sdk.XXXXXX")
  file="$package_dir/$sdk.sdk.tar.gz"
  package_args=(--platform "$sdk" --output "$file")
  if [[ -n "$device_table" ]]; then
    package_args+=(--device-table "$device_table")
  fi
  echo "packaging $sdk SDK into $file" >&2
  "$packager" "${package_args[@]}"
fi
if [[ ! -f "$file" ]]; then
  echo "error: $file does not exist" >&2
  exit 1
fi
find_aws() {
  local runfiles=""
  if [[ -n "${RUNFILES_DIR:-}" ]]; then
    runfiles="$RUNFILES_DIR"
  elif [[ -d "$0.runfiles" ]]; then
    runfiles="$0.runfiles"
  fi
  if [[ -n "$runfiles" ]]; then
    # The runfiles directory is named after the repository's canonical name.
    for candidate in "$runfiles"/*/aws; do
      if [[ -x "$candidate" ]]; then
        echo "$candidate"
        return 0
      fi
    done
  fi
  if command -v aws >/dev/null 2>&1; then
    echo "$(command -v aws)"
    return 0
  fi
  return 1
}
if ! aws=$(find_aws); then
  echo "error: the AWS CLI is not available (expected @aws//:aws in runfiles, or aws on PATH)" >&2
  exit 1
fi

env_prefix="XAPPLE_$(echo "$sdk" | tr '[:lower:]' '[:upper:]')_SDK"
key="${bucket%/}/$(basename "$file")"
sha256=$(shasum -a 256 "$file" | cut -d' ' -f1)

if [[ -n "$endpoint" ]]; then
  "$aws" --endpoint-url "$endpoint" s3 cp "$file" "$key"
else
  "$aws" s3 cp "$file" "$key"
fi

if [[ "$sdk" == "iphoneos" ]]; then
  archive_tag="ios_from_archive"
  consume_repo="ios_sdk"
  strip_prefix="iPhoneOS.sdk"
else
  archive_tag="from_archive"
  consume_repo="macos_sdk"
  strip_prefix="MacOSX.sdk"
fi

cat <<EOF
uploaded $file -> $key

Add this to your MODULE.bazel to consume it:

osx = use_extension("@llvm//extensions:osx.bzl", "osx")
osx.${archive_tag}(
    urls = ["$key"],
    sha256 = "$sha256",
    strip_prefix = "$strip_prefix",
)
use_repo(osx, "$consume_repo")

The environment equivalent is ${env_prefix}_URL / ${env_prefix}_SHA256.
Bazel downloads s3:// URLs through its downloader: add rules_s3 to your
MODULE.bazel and configure its credential helper (see the rules_s3 README).
EOF
