# Handoff: rules_apple_codesign integration

## Goal

Replace the no-op `//tools:codesigningtool` with an adapter backed by
[`rules_apple_codesign`](https://github.com/christian-belloni/rules_apple_codesign)
(native `codesign` on macOS, portable `rcodesign` elsewhere). Decisions taken:
both backends, both credential models (keychain on macOS, PKCS#12 + password
file on Linux), copy-out/copy-back for in-place signing, and the CAS-exposure
risk documented rather than patched.

## Current state (uncommitted, working tree of rules_xapple_toolchains)

- `tools/codesigningtool.bzl` - new adapter rule; depends on
  `@rules_apple_codesign//:codesign_toolchain_type`, generates a launcher from
  `tools/codesigningtool_template.sh`, translating rules_apple's CLI
  (`--identity`, `--entitlements`, `--mobileprovision`, `--force`,
  `--directory_to_sign`/`--target_to_sign`) to the wrapper's
  (`--input/--output/--identity/--certificate/--password-path/--entitlements`)
  and copying the signed output back over the input.
- `tools/codesigningtool_template.sh` - the launcher template.
- `tools/BUILD` - `//tools:codesigningtool` is now the adapter rule; the old
  no-op is `//tools:codesigningtool_noop`.
- `overrides.MODULE.bazel` - `bazel_dep(rules_apple_codesign, 1.0.2)` plus a
  `git_override` to the GitHub repository at `9acdd4c` (Release 1.0.2).
- `toolchains.MODULE.bazel` - `register_toolchains("@rules_apple_codesign//toolchains:all")`.

## Blocker

`FilesToRunProvider` in Bazel 9 exposes neither `files` nor useful `runfiles`
for the toolchain's wrapper, so the wrapper's Python entry point is missing from
the adapter's runfiles (`AssertionError: Cannot exec() .../tools/native.py`).

## Next step

Expose the wrapper target in `rules_apple_codesign`'s toolchain
(`private/toolchain.bzl`: add `codesign_target = ctx.attr.codesign` to the
`ToolchainInfo`), use `codesign_target[DefaultInfo].default_runfiles` in the
adapter, and cut a new rules_apple_codesign release to pin. Until then a
`local_path_override` to `../rules_apple_codesign` (with that one-line change)
unblocks testing.

## Validation once unblocked

- macOS: `bazel build --config=macos //examples/macos_app:HelloApp`, then
  `codesign -dvvv bazel-bin/examples/macos_app/HelloApp.app` (ad-hoc identity
  `-` from rules_apple should be preserved).
- Linux worker: sign with a generated test p12 via rcodesign and verify with
  `rcodesign verify`.
- Adapter unit test with a stub wrapper recording the translated argv.

## Environment notes

- Build/test on this Mac needs `XAPPLE_IPHONEOS_SDK_URL`/`_SHA256` for `//...`.
- `~/apple-sdks/` holds the Xcode 27.3 SDK archives (macOS and iPhoneOS).
- The repo is at `49553b3` (v0.1.4) before the uncommitted codesigning work.
