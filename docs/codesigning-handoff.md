# Handoff: rules_apple_codesign integration

Status: the adapter is in place and validated on macOS. The
`rules_apple_codesign` change it needs is released as `v1.0.3`.

## Goal

Replace the no-op `//tools:codesigningtool` with an adapter backed by
[`rules_apple_codesign`](https://github.com/christian-belloni/rules_apple_codesign)
(native `codesign` on macOS, portable `rcodesign` elsewhere). Decisions taken:
both backends, both credential models (keychain on macOS, PKCS#12 + password
file on Linux), copy-out/copy-back for in-place signing, and the CAS-exposure
risk documented rather than patched.

## What landed

- `tools/codesigningtool.bzl` - adapter rule; depends on
  `@rules_apple_codesign//:codesign_toolchain_type`, generates a launcher from
  `tools/codesigningtool_template.sh`, and merges the toolchain's
  `codesign_runfiles` into its own runfiles.
- `tools/codesigningtool_template.sh` - translates rules_apple's CLI
  (`--identity`, `--entitlements`, `--mobileprovision`, `--force`,
  `--disable_timestamp`, `--signed_path`,
  `--directory_to_sign`/`--target_to_sign`) to the wrapper's
  (`--input/--output/--identity/--certificate/--password-path/--entitlements`)
  and copies the signed output back over the input. Semantics follow
  rules_apple's tool: `--directory_to_sign` signs each non-hidden entry and is
  a no-op when the directory is missing, `--signed_path` entries are skipped.
- `tools/BUILD` - `//tools:codesigningtool` is the adapter; the old no-op is
  `//tools:codesigningtool_noop`.
- `overrides.MODULE.bazel` - `rules_apple_codesign` 1.0.3 pinned with
  `archive_override` (release archive + integrity); the consumer copy in
  `smoke/consumer/` is in sync.
- `toolchains.MODULE.bazel` - `register_toolchains("@rules_apple_codesign//toolchains:all")`,
  registered for both backends (the native one is macOS-exec only).
- `rules_apple_codesign` v1.0.3 - `codesign_toolchain` exposes
  `codesign_runfiles` (the wrapper target's `DefaultInfo.default_runfiles`) in
  addition to `codesign`: `FilesToRunProvider` alone exposes neither `files`
  nor runfiles in Bazel 9. Also disables implicit `__init__.py` creation.
- `tests/codesigning/adapter_test.sh` - adapter unit test with a stub wrapper
  recording the translated argv.

## Validation

- `bazel build --config=macos //examples/macos_app:HelloApp`, then
  `codesign -dvvv` (ad-hoc identity `-` preserved) and
  `codesign --verify --deep --strict` both succeed.
- `bazel test --config=macos //tests/app:macos_application_smoke_test` passes.
- `bazel test --config=macos //tools/... //tests/codesigning:adapter_test`
  passes.
- Portable backend on macOS with a generated p12:
  `@rules_apple_codesign//tools:portable -- --input ... --output ...
  --certificate cert.p12 --password-path password.txt` signs a Mach-O that
  Apple's `codesign` then reads. Note: `rcodesign` rejected an OpenSSL 3
  default-encoded p12 ("incorrect password"); `openssl pkcs12 -export -legacy`
  worked.
- `smoke/consumer`: `bazel build --config=macos //...` passes.
- Linux worker (NativeLink, x86_64):
  `bazel test --config=macos --config=nativelink //tests/codesigning:portable_signing_test`
  signs a Mach-O fixture through the adapter with the checked-in test p12 and
  verifies it with `rcodesign verify`; the adapter resolves the portable
  wrapper and the Linux rcodesign. `--config=nativelink` is the worker
  configuration in `.bazelrc`; trust the company root CA with
  `--tls_certificate` (`.user.bazelrc`).

## Remaining

- `//tools:codesigningtool` has no certificate/password configured, so the
  portable backend only works for consumers that instantiate the adapter with
  `certificate`/`password` and point the Mac tools toolchain's
  `codesigningtool` attribute at it. Ad-hoc identities work on macOS only.
- Provisioning profiles are not applied (entitlements are forwarded; a
  profile without entitlements is rejected by the adapter).
- CAS exposure: the certificate and password file are action inputs, so
  remote execution uploads them to the CAS. rules_apple already marks
  device+profile signing `no-remote`, but other signing actions are not
  forced local; treat certificate distribution accordingly.
