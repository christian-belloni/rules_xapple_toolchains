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
# The AWS CLI comes from the hermetic rules_aws toolchain (@aws//:aws), so
# nothing has to be installed. Credentials are never part of the build: the
# script reads them from the environment, ~/.aws, a credential_process/SSO
# profile, or the macOS keychain (written to a private temporary file).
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

aws=""
find_aws() {
  local runfiles="" candidate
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

bucket="${S3_BUCKET:-}"
file=""
package=false
device_table=""
sdk=""
endpoint="${S3_ENDPOINT:-}"
check=true
while [[ $# -gt 0 ]]; do
  case "$1" in
    --bucket) bucket="$2"; shift 2 ;;
    --device-table) device_table="$2"; shift 2 ;;
    --endpoint-url) endpoint="$2"; shift 2 ;;
    --file) file="$2"; shift 2 ;;
    --no-check) check=false; shift ;;
    --package) package=true; shift ;;
    --sdk) sdk="$2"; shift 2 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done
usage="usage: sdk_upload --bucket s3://bucket/prefix (--package [--device-table <json>] | --file <sdk.tar.gz>) [--sdk iphoneos|macosx|all] [--endpoint-url URL] [--no-check]"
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
# Infer the SDK from the archive name when --sdk is not given: a --file
# upload used to be described as iPhoneOS even for the macOS archive.
if [[ -z "$sdk" ]]; then
  if [[ -n "$file" ]]; then
    case "$(basename "$file")" in
      MacOSX* | macosx* | *[Mm]ac[Oo][Ss][Xx]*) sdk="macosx" ;;
      *) sdk="iphoneos" ;;
    esac
  else
    sdk="iphoneos"
  fi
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
      if ! $check; then
        platform_args+=(--no-check)
      fi
      "$0" "${platform_args[@]}"
    done
    exit 0
    ;;
  *) echo "unknown sdk: $sdk (expected iphoneos, macosx or all)" >&2; exit 2 ;;
esac

if [[ -n "${AWS_PROFILE:-}" ]]; then
  export AWS_PROFILE
fi

# Credentials are host state, never build inputs. On macOS, fall back to the
# keychain when neither the environment nor the shared credentials file
# provides them, writing a private temporary file the CLI reads.
keychain_credentials_tmp=""
if [[ "$(uname -s)" == "Darwin" ]] && command -v security >/dev/null 2>&1 \
  && [[ -z "${AWS_ACCESS_KEY_ID:-}" && -z "${AWS_SECRET_ACCESS_KEY:-}" ]] \
  && ! grep -qs "^\[${AWS_PROFILE:-default}\]" \
    "${AWS_SHARED_CREDENTIALS_FILE:-$HOME/.aws/credentials}"; then
  profile="${AWS_PROFILE:-default}"
  key_id=$(security find-generic-password -s aws-access-key-id -a "$profile" -w 2>/dev/null || true)
  secret=$(security find-generic-password -s aws -a "$profile" -w 2>/dev/null || true)
  session_token=$(security find-generic-password -s aws-session-token -a "$profile" -w 2>/dev/null || true)
  if [[ -n "$key_id" && -n "$secret" ]]; then
    keychain_credentials_tmp=$(mktemp "${TMPDIR:-/tmp}/xapple-aws-credentials.XXXXXX")
    chmod 600 "$keychain_credentials_tmp"
    {
      printf '[%s]\n' "$profile"
      printf 'aws_access_key_id = %s\n' "$key_id"
      printf 'aws_secret_access_key = %s\n' "$secret"
      if [[ -n "$session_token" ]]; then
        printf 'aws_session_token = %s\n' "$session_token"
      fi
    } >"$keychain_credentials_tmp"
    export AWS_SHARED_CREDENTIALS_FILE="$keychain_credentials_tmp"
    echo "using AWS credentials from the macOS keychain" >&2
  fi
fi

# The hermetic AWS CLI does not read the macOS keychain for TLS either, so when
# no CA bundle is configured derive one from the keychains: endpoints trusted
# by the system then work like they do for other tools.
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
trap 'if [[ -n "$ca_bundle_tmp" ]]; then rm -f "$ca_bundle_tmp"; fi; if [[ -n "$package_dir" ]]; then rm -rf "$package_dir"; fi; if [[ -n "$keychain_credentials_tmp" ]]; then rm -f "$keychain_credentials_tmp"; fi' EXIT

# diagnose prints hints for a failed AWS call. Hints must work without a
# system AWS CLI: the CLI used here comes from the rules_aws toolchain.
diagnose() {
  local output="$1"
  local hints=""
  case "$output" in
    *"Unable to locate credentials"* | *NoCredentials* | *"Could not load credentials"*)
      hints=$(cat <<'EOF'
No AWS credentials were found. Provide them in one of these ways:

  # ~/.aws/credentials (chmod 600)
  [deploy]
  aws_access_key_id = ...
  aws_secret_access_key = ...

  # or the environment
  export AWS_PROFILE=deploy
  # or
  export AWS_ACCESS_KEY_ID=... AWS_SECRET_ACCESS_KEY=... [AWS_SESSION_TOKEN=...]

  # or the macOS keychain (read automatically when nothing else is set)
  security add-generic-password -s aws-access-key-id -a deploy -w '<access key id>'
  security add-generic-password -s aws -a deploy -w '<secret access key>'

If you have the AWS CLI installed, `aws configure --profile deploy` does the same.
EOF
)
      ;;
    *InvalidAccessKeyId* | *SignatureDoesNotMatch* | *InvalidToken*)
      hints="The credentials were rejected. Check the access key and secret (they may have been rotated); re-create them for the profile you use."
      ;;
    *ExpiredToken* | *TokenRefresh* | *SSO* | *"expired"*)
      hints="The session token expired. Refresh it (for SSO: run your SSO login again) or use long-lived credentials."
      ;;
    *AccessDenied* | *"403"* | *Forbidden*)
      hints=$(cat <<'EOF'
The credentials are valid but this identity may not write to the bucket. The
upload needs s3:PutObject (and s3:ListBucket for the check) on the prefix:

  {
    "Effect": "Allow",
    "Action": ["s3:PutObject", "s3:ListBucket"],
    "Resource": [
      "arn:aws:s3:::my-bucket",
      "arn:aws:s3:::my-bucket/prefix/*"
    ]
  }
EOF
)
      ;;
    *NoSuchBucket* | *"404"* | *NotFound*)
      hints="The bucket does not exist. Set //tools:s3_bucket (or --bucket) to an existing bucket, e.g. s3://my-bucket/prefix."
      ;;
    *"SSL validation failed"* | *"certificate verify failed"* | *CERTIFICATE_VERIFY_FAILED*)
      hints="The endpoint's certificate is not trusted by the AWS CLI. Set //tools:ca_bundle (or AWS_CA_BUNDLE) to a PEM with its CA; on macOS the keychain certificates are used automatically when unset."
      ;;
    *"Could not connect to the endpoint URL"* | *Connection* | *timeout* | *Timeout* | *NetworkingError*)
      hints="The endpoint is unreachable. Check //tools:s3_endpoint (or --endpoint-url) and the network."
      ;;
  esac
  if [[ -n "$hints" ]]; then
    printf '\nHow to fix it:\n%s\n' "$hints" >&2
  fi
}

# Validate credentials before the (long) packaging step.
if ! aws=$(find_aws); then
  echo "error: the AWS CLI is not available (expected @aws//:aws in runfiles, or aws on PATH)" >&2
  exit 1
fi
# bash 3.2 (macOS /bin/bash) cannot expand empty arrays under set -u.
run_aws() {
  if [[ -n "$endpoint" ]]; then
    "$aws" --endpoint-url "$endpoint" "$@"
  else
    "$aws" "$@"
  fi
}
if $check; then
  bucket_name="${bucket#s3://}"
  bucket_name="${bucket_name%%/*}"
  check_output=$(run_aws sts get-caller-identity 2>&1) || {
    # S3-compatible stores often have no STS; probe the bucket instead.
    head_output=$(run_aws s3api head-bucket --bucket "$bucket_name" 2>&1) || {
      if grep -qE '403|AccessDenied|Forbidden' <<<"$head_output"; then
        echo "warning: cannot read the bucket, but the credentials are accepted" >&2
      elif grep -qiE 'not implemented|UnsupportedOperation|unknown api|InvalidAction' <<<"$head_output"; then
        echo "warning: skipping the S3 credential check (not supported by this endpoint)" >&2
      else
        echo "$head_output" >&2
        diagnose "$head_output"
        exit 1
      fi
    }
  }
fi

if $package; then
  packager=$(find_runfile tools/make_macos_sdk_tarball.sh || true)
  if [[ -z "$packager" ]]; then
    echo "error: tools/make_macos_sdk_tarball.sh is not in runfiles" >&2
    exit 1
  fi
  package_dir=$(mktemp -d "${TMPDIR:-/tmp}/xapple-sdk.XXXXXX")
  # zstd is multithreaded and much faster than gzip for these multi-GB
  # archives.
  file="$package_dir/$sdk.sdk.tar.zst"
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

env_prefix="XAPPLE_$(echo "$sdk" | tr '[:lower:]' '[:upper:]')_SDK"
key="${bucket%/}/$(basename "$file")"
sha256=$(shasum -a 256 "$file" | cut -d' ' -f1)

if ! upload_output=$(run_aws s3 cp "$file" "$key" 2>&1); then
  echo "$upload_output" >&2
  diagnose "$upload_output"
  exit 1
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
    strip_prefix = "$strip_prefix",$( [[ "$key" == *.zst ]] && printf '\n    type = "tar.zst",' )
)
use_repo(osx, "$consume_repo")

The environment equivalent is ${env_prefix}_URL / ${env_prefix}_SHA256.
Bazel downloads s3:// URLs through its downloader: add rules_s3 to your
MODULE.bazel and configure its credential helper (see the rules_s3 README).
EOF
