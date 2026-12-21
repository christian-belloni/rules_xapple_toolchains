# Changelog

Notable changes per release; the GitHub releases carry the full notes.

## 0.0.15
- The macOS SDK is shared with hermetic-llvm's `@macos_sdk`: the Swift
  toolchain no longer resolves the SDK separately.
- Staged the clang resource headers (`stdarg.h`, ...) and the SDK `bank`
  headers, fixing Darwin module builds.
- Tree-artifact bundling is the default (no more
  `use_tree_artifacts_outputs` flag).
- The Swift deployment target follows `--ios_minimum_os` /
  `--macos_minimum_os`.
- Added an MIT LICENSE and a hermetic AWS CLI (`rules_aws`) for SDK uploads.

## 0.0.14
- `//tools:package_sdks` packages the iOS/macOS SDKs and records the ibtool
  device table, which the tool reads at runtime.

## 0.0.13
- Releases attach patched module archives (`*-xapple.tar.gz`) and a generated
  `overrides-archive.MODULE.bazel`.

## 0.0.12
- Renamed the tool to `xctoolrunner` and hardened the release workflow
  (LICENSE in archives, script-driven packaging, verified attaches, skip
  inputs, tests job).

## 0.0.11
- The Windows binary cross-compiles on a Linux runner.

## Earlier releases
See the GitHub release notes.
