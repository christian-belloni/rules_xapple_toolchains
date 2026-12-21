#!/bin/bash
# Uploads a packaged SDK archive to S3 and prints the environment that makes
# the toolchain consume it (see the README).
#
# Run on a Mac (the SDK archives are Mac-only to produce):
#
#   bazel run @rules_xapple_toolchains//tools:sdk_upload -- \
#     --bucket s3://my-bucket/sdks --file dist/iphoneos.sdk.tar.gz
#
# Requires the AWS CLI; s3:// URLs are downloaded again through Bazel's
# downloader with rules_s3's credential helper.
set -euo pipefail

bucket=""
file=""
sdk="iphoneos"
endpoint=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --bucket) bucket="$2"; shift 2 ;;
    --file) file="$2"; shift 2 ;;
    --sdk) sdk="$2"; shift 2 ;;
    --endpoint-url) endpoint="$2"; shift 2 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done
if [[ -z "$bucket" || -z "$file" ]]; then
  echo "usage: sdk_upload --bucket s3://bucket/prefix --file <sdk.tar.gz> [--sdk iphoneos|macosx] [--endpoint-url URL]" >&2
  exit 2
fi
if [[ ! -f "$file" ]]; then
  echo "error: $file does not exist" >&2
  exit 1
fi
case "$sdk" in
  iphoneos | macosx) ;;
  *) echo "unknown sdk: $sdk (expected iphoneos or macosx)" >&2; exit 2 ;;
esac
if ! command -v aws >/dev/null 2>&1; then
  echo "error: the AWS CLI (aws) is required to upload; rclone works too if you adapt the command" >&2
  exit 1
fi

env_prefix="XAPPLE_$(echo "$sdk" | tr '[:lower:]' '[:upper:]')_SDK"
key="${bucket%/}/$(basename "$file")"
sha256=$(shasum -a 256 "$file" | cut -d' ' -f1)

if [[ -n "$endpoint" ]]; then
  aws --endpoint-url "$endpoint" s3 cp "$file" "$key"
else
  aws s3 cp "$file" "$key"
fi

cat <<EOF
uploaded $file -> $key

Consume it by pointing the toolchain at the S3 object:
  export ${env_prefix}_URL=$key
  export ${env_prefix}_SHA256=$sha256

Bazel downloads s3:// URLs through its downloader: add rules_s3 to your
MODULE.bazel and configure its credential helper (see the rules_s3 README).
EOF
