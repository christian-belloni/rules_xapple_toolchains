# Handoff: rules_apple_codesign integration

Status: the adapter is in place and uses the portable `rcodesign` backend on
every host, including macOS. It consumes `rules_apple_codesign v2.0.0`.

## Goal

Replace the no-op `//tools:codesigningtool` with an adapter backed by
[`rules_apple_codesign`](https://github.com/christian-belloni/rules_apple_codesign)
using only the hermetic portable `rcodesign` backend. The Apple native
`codesign`/`productsign` backend and keychain identities are intentionally not
supported. Copy-out/copy-back is used for in-place signing, and the CAS
exposure risk is documented rather than patched.

## What landed

- `tools/codesigningtool.bzl` - adapter rule; depends on
  `@rules_apple_codesign//:codesign_toolchain_type`, generates a launcher from
  `tools/codesigningtool_template.sh`, and merges the toolchain's
  `codesign_runfiles` into its own runfiles. `certificate` and `password` are
  optional: omitted signs ad-hoc.
- `tools/codesigningtool_template.sh` - translates rules_apple's CLI
  (`--entitlements`, `--force`, `--disable_timestamp`, `--signed_path`,
  `--directory_to_sign`/`--target_to_sign`) to the portable wrapper's
  (`--input/--output/--certificate/--password-path/--entitlements`) and copies
  the signed output back over the input.
  - `--mobileprovision` is consumed but not forwarded and does not require
    entitlements: rules_apple embeds the profile itself, and `rcodesign` signs
    with the configured PKCS#12 certificate or ad-hoc.
  - `--identity` is not forwarded to `rcodesign`.
  - When `--mobileprovision` or a non-`-` identity is supplied without a
    configured certificate, the adapter warns and signs ad-hoc.
  - `--directory_to_sign` signs each non-hidden entry and is a no-op when the
    directory is missing; `--signed_path` entries are skipped.
- `tools/BUILD` - `//tools:codesigningtool` is the adapter; the old no-op is
  `//tools:codesigningtool_noop`.
- `overrides.MODULE.bazel` - `rules_apple_codesign` 2.0.0 pinned with
  `archive_override` (release archive + integrity); the consumer copy in
  `smoke/consumer/` is in sync.
- `toolchains.MODULE.bazel` / root `MODULE.bazel` -
  `register_toolchains("@rules_apple_codesign//toolchains:portable")`.
- `rules_apple_codesign` v2.0.0 - portable `rcodesign` is the only codesign
  toolchain; the native backend and `tools/native.py` were removed.
  `codesign_toolchain` exposes `codesign_runfiles` (the wrapper target's
  `DefaultInfo.default_runfiles`) in addition to `codesign`: `FilesToRunProvider`
  alone exposes neither `files` nor runfiles in Bazel 9.
- `tests/codesigning/adapter_test.sh` - adapter unit test with a stub wrapper
  recording the translated argv, including profile + directory without
  entitlements, certificate forwarding, ad-hoc fallback warnings and copy-back.
- `tests/codesigning/portable_signing_test.sh` - signs a Mach-O fixture through
  the adapter with the checked-in test certificate and ad-hoc, on Linux and
  macOS executors, and verifies the result with `rcodesign`.

## Validation

- `cd ../rules_apple_codesign && bazel test //...` passes.
- `bazel test --config=macos //tests/codesigning:adapter_test
  //tests/codesigning:portable_signing_test` passes (portable backend selected
  on macOS).
- `bazel build --config=macos //examples/macos_app:HelloApp` passes and signs
  ad-hoc with `rcodesign`.
- `bazel test --config=macos //tests/app:macos_application_smoke_test
  //tests/tools:tool_check_test` passes.
- Linux worker (NativeLink): run
  `bazel test --config=macos --config=nativelink
  //tests/codesigning:portable_signing_test` to exercise the same test on the
  remote worker. `--config=nativelink` is the worker configuration in
  `.bazelrc`; trust the company root CA with `--tls_certificate`
  (`.user.bazelrc`).

## Remaining

- `//tools:codesigningtool` has no certificate/password configured, so it
  signs ad-hoc; certificate-backed signing requires consumers to instantiate
  `codesigningtool(certificate = ..., password = ...)` and point the Mac tools
  toolchain's `codesigningtool` attribute at it.
- Provisioning profiles are embedded by rules_apple but are not used to select
  or validate a signing identity in the portable backend.
- CAS exposure: the certificate and password file are action inputs, so
  remote execution uploads them to the CAS. rules_apple already marks
  device+profile signing `no-remote`, but other signing actions are not forced
  local; treat certificate distribution accordingly.
