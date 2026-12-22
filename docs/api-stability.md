# API stability

This document defines what `rules_xapple_toolchains` promises from `0.1.0`
on. Anything not listed under "Stable" is internal and may change without a
version bump.

## Stable surface

Covered by the versioning policy below:

- **Module entry points:** the module name `rules_xapple_toolchains`, the
  `//platforms:*` platform labels and the toolchain targets the module
  registers (`//toolchains:*`, `//swift_toolchain:*`).
- **Extension tags documented in the README:** `osx.from_archive`,
  `osx.ios_from_archive`, `osx.frameworks` (including `all = True`),
  `prebuilt.tool`.
- **Build settings:** `//tools:s3_bucket`, `//tools:s3_endpoint`,
  `//tools:aws_profile`, `//tools:ca_bundle`.
- **Environment variables:** `XAPPLE_IPHONEOS_SDK_URL/SHA256`,
  `XAPPLE_MACOS_SDK_URL/SHA256`, `XAPPLE_IPHONEOS_SDK_STRIP_PREFIX`,
  `XAPPLE_ALLOW_UNPINNED_SDK`, `XAPPLE_HERMETIC`, `BAZEL_MACOS_USE_HOST_SDK`,
  `BAZEL_MACOS_ALL_FRAMEWORKS`, `BAZEL_MACOS_FRAMEWORKS`,
  `BAZEL_MACOS_EXPERIMENTAL_INCLUDE_ALL_SDK_LIBS`.
- **`bazelrc.fragment` config names:** `macos`, `ios`, `hermetic`,
  `hermetic-macos`, `hermetic-ios`, `remote`, `minimal-runtime`.
- **Release layout:** the source archive, `overrides.MODULE.bazel`,
  `toolchains.MODULE.bazel`, the `patches/<module>/` file names,
  `overrides-archive.MODULE.bazel`, and the
  `xctoolrunner-<version>-<triple>.tar.gz` assets.
- **Documented `//tools` executables:** `package_sdks`, `sdk_upload`,
  `codesigningtool`, `environment_plist`.

## Internal surface

May change at any time, including in patch releases:

- Rust internals under `//tools/crates/**` (the `xctoolrunner` CLI contract,
  not its Rust API, is what matters).
- Toolchain implementation rules: `toolchains/mac_tools.bzl`,
  `toolchains/test_toolchain.bzl`, `swift_toolchain/*.bzl`, `//xcode:*`.
- The contents of the patch hunks (`patches/**`): the file names are stable,
  their hunks are not.
- `@ibtool_device_table`, `@swift_darwin_aarch64`, `@swift_linux_aarch64`,
  `@xapple_tools` repository internals and generated BUILD targets.

## Versioning policy

- Versions follow `MAJOR.MINOR.PATCH`.
- `0.x`: a minor release may contain breaking changes (they are called out in
  `CHANGELOG.md`); patch releases are fixes and additions only.
- From `1.0.0`: semantic versioning - breaking changes only in major
  releases.
- `compatibility_level = 1` in `MODULE.bazel` lets a consumer graph contain
  modules from different compatibility levels side by side.

## Deprecation policy

- A deprecated API is announced in `CHANGELOG.md` and the release notes.
- It keeps working for at least one minor release after the announcement,
  then is removed.
- Renames provide an overlapping shim where possible (for example the
  `artifact` attribute of `prebuilt.tool`).
