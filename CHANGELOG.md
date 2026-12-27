# Changelog

Notable changes per release; the GitHub releases carry the full notes.

## 0.1.16 (2026-12-27)
- Provisioning-profile extraction now uses the hermetic
  `//tools:provisioning_profile_tool` instead of rules_apple's tool that shells
  out to macOS `security cms` or `openssl`. It parses raw XML profiles and
  CMS SignedData DER (including BER indefinite lengths and constructed OCTET
  STRING chunks) in pure Python.
- Removed the remaining `__BAZEL_XCODE_DEVELOPER_DIR__` linker placeholder from
  the vendored Swift toolchain. Linker flags now use the staged developer
  directory, stage the referenced Swift runtime/back-deployment linker inputs,
  and only emit directories that actually contain staged inputs, eliminating
  missing-directory linker warnings.

## 0.1.15 (2026-12-27)
- `OpenAppleMacrosServer` can now be built from source with Bazel in addition
  to the prebuilt release. Select it with
  `--//swift_toolchain:open_apple_macros_backend=source` (or the host configs
  `open_apple_macros_source_macos`, `open_apple_macros_source_linux_x86_64`,
  `open_apple_macros_source_linux_aarch64`). The source comes from the
  OpenAppleMacros `v1.5.0` and swift-syntax `604.0.0` release archives, pinned
  by SHA-256, with `patches/open_apple_macros/0001-state-classes.patch` applied
  and Bazel BUILD definitions under `swift_toolchain/open_apple_macros/`.
- Added host Swift toolchains (`host_swift_macos_aarch64`,
  `host_swift_linux_x86_64`, `host_swift_linux_aarch64`) scoped to dedicated
  execution platforms for compiling the macro server. The rules_swift patch now
  supports macOS entry-point linking, ignores the hermetic `/dev/null` sysroot
  placeholder, forwards cc include paths to ClangImporter, disables Mach-O AST
  embedding on ELF, and enables ELF autolink extraction.
- Fixed `@State` expansion inside Swift classes: the synthesized setter is
  `set` (not the invalid `nonmutating set`) and backing `_`/`__` storage is not
  marked `private`, matching Apple's expansion. Prebuilt macro server assets
  are refreshed to v1.5.1 (`open-apple-macros-v1.5.1`).

## 0.1.14 (2026-12-27)
- `xcode_stage_ios` now reads the Xcode Swift resource directory (including
  per-platform prebuilt Swift modules) from the shared macOS SDK archive
  instead of falling back to the iPhoneOS SDK's textual Swift interface. This
  fixes `no such module 'SwiftShims'` and "this SDK is not supported by the
  compiler" errors on iOS Swift builds.
- The macOS and iOS SDK views now stage `System/Library/SubFrameworks/**`,
  fixing UIKit/SwiftUI header imports such as `<UIUtilities/UIDefines.h>`.

## 0.1.13 (2026-12-26)
- Patched `plisttool.py` now parses the non-XML plist forms that macOS
  `plutil` used to normalize, without invoking `plutil`: empty/whitespace
  input, XML with leading whitespace/BOM or a DOCTYPE without an XML
  declaration, JSON, and old-style OpenStep plists/`.strings` entries. This
  fixes `CompileRootInfoPlist` failing with `Invalid file` on non-XML plist
  fragments such as `Info_additional_plist.plist`. `//tools:plist_compiler`
  uses the same parser.

## 0.1.12 (2026-12-26)
- Package assembly no longer shells out to macOS-only `plutil`. The
  `rules_apple` `compile_plist` action for `.plist`/`.strings` resources now
  runs the hermetic `//tools:plist_compiler`: XML/binary plists are rewritten
  as binary plists with Python `plistlib`, and `.strings` files are preserved
  verbatim. `plisttool.py` also uses `plistlib` only, with no `plutil`
  fallback.

## 0.1.11 (2026-12-26)
- The codesigning adapter restores owner-write permissions on the destination
  before copying signed output back. Bazel outputs and earlier signing steps
  can leave nested bundles read-only, which made final bundle signing fail
  with `Permission denied` when overwriting nested apps and extensions. The
  adapter's temporary work directory cleanup also handles read-only files.

## 0.1.10 (2026-12-26)
- Codesigning now uses the portable `rcodesign` backend on every host,
  including macOS, through `rules_apple_codesign 2.0.0`. The native Apple
  `codesign`/`productsign` backend and keychain identities are no longer
  supported; `@rules_apple_codesign//toolchains:portable` is the only
  registered codesign toolchain.
- The codesigning adapter accepts rules_apple's `--mobileprovision` on nested
  framework directory signing without requiring entitlements and does not
  forward the profile or `--identity` to `rcodesign` (rules_apple embeds the
  profile itself). A configured PKCS#12 certificate and password are
  forwarded; without a certificate it signs ad-hoc, warning when a profile or
  non-ad-hoc identity was requested.

## 0.1.9 (2026-12-24)
- The hermetic `compiler-rt` builtins no longer compile
  `lib/builtins/cpu_model/aarch64.c` for macOS or iOS. It defined
  `__init_cpu_features_resolver`, `__aarch64_have_lse_atomics` and
  `__aarch64_cpu_features`, which collide with the Rust standard library's
  `compiler_builtins` when linking force-loaded Rust libraries
  (`librust_core.a`) into C/C++/Swift binaries. Non-Rust C/C++ links keep
  working, and other platforms keep FMV support.

## 0.1.8 (2026-12-24)
- The macOS and iOS SDK views now stage `System/Cryptexes/OS` framework,
  private framework and Swift overlay stubs. In Xcode 27 SDKs, WebKit and
  related frameworks are symlinks into that directory; `osx.frameworks(all =
  True)` (and explicit framework selection) now resolves WebKit,
  JavaScriptCore, SafariServices, AuthenticationServices, `_WebKit_SwiftUI`
  and `_AuthenticationServices_SwiftUI` instead of dropping the dangling
  links.

## 0.1.7 (2026-12-24)
- The macOS/iOS host toolchains (`macos_swift_darwin`, `ios_swift_darwin`)
  now use the vendored rule backed by the staged Xcode tree, and wire the
  OpenAppleMacros plugin server like the Linux toolchains. SwiftUI macros
  (`@State`, ...) no longer depend on the host Xcode's plugin server, so
  macOS-executor builds stay hermetic; only the macOS prebuilt server
  (arm64 and x86_64) is added to the prebuilt tools.
- `--config=hermetic-macos` no longer fails fetching the Linux aarch64 Swift
  toolchain: the Darwin toolchains point `swift_files` at the Darwin Swift
  distribution instead of the Linux `//swift_toolchain:swiftc`, and
  `swift_linux_aarch64` reads its macOS standard library from `@macos_sdk`
  like the x86_64 toolchain, so hermetic builds need no host Xcode.

## 0.1.6 (2026-12-23)
- SwiftUI macros (`@State`, ...) expand on Linux executors through the
  OpenAppleMacros plugin server (prebuilt static Linux binary, v1.5.0),
  wired as `-external-plugin-path` with empty `lib<Module>Macros.so` module
  markers. Apple's macro plugins are macOS dylibs and cannot run there.

## 0.1.5 (2026-12-23)
- The macOS SDK view keeps `usr/include/Spatial` and `libSpatial.tbd` when
  every framework is staged. SwiftUI's interface imports Spatial, and the
  Clang module only exists there - the upstream minimal-sysroot list dropped
  it, so `import SwiftUI` failed with a missing underlying module.
- `sdk_upload` infers the SDK from the archive name when `--sdk` is omitted:
  a macOS archive uploaded with `--file` is no longer described as iPhoneOS
  (wrong `strip_prefix`, archive tag and `use_repo`).
- `make_macos_sdk_tarball.sh` prints the matching consumption snippet:
  `ios_from_archive`/`ios_sdk` for iPhoneOS, `from_archive`/`macos_sdk` for
  macOS, and `type = "tar.zst"` for `.zst` archives.
- Repositories that consume SDK directories (`xcode_stage`, the Swift
  toolchain repository) now watch the SDK trees they read. A changed SDK -
  new archive, changed framework include list - invalidates them instead of
  silently reusing the previously fetched tree from the repository cache.
- Code signing is no longer a no-op: `//tools:codesigningtool` adapts
  rules_apple's signing tool to `rules_apple_codesign` (Apple `codesign` on
  macOS hosts, portable `rcodesign` elsewhere), signing in place by copying
  the signed output back. Ad-hoc identity, entitlements and PKCS#12
  certificate/password files are forwarded; provisioning profiles are not
  applied.
- The adapter matches rules_apple's CLI semantics: `--directory_to_sign`
  signs each entry of the directory and is a no-op when it is missing,
  `--signed_path` entries are skipped, and `--disable_timestamp` is
  translated.

## 0.1.4
- `package_sdks` gained `--archive-format gz|zst`, and `sdk_upload
  --package` now produces `.tar.zst` (multithreaded zstd is much faster than
  gzip for the multi-GB SDK archives); the printed MODULE snippet carries
  `type = "tar.zst"` when needed.

## 0.1.3
- Pin Swift 6.4.4 (Xcode 27.3 SDKs).
- Fix `--no-xcode-swift` parsing in the SDK packaging script (it shifted
  twice and swallowed the next argument).

## 0.1.2
- New ObjC Foundation build test, and IOKit added to the default frameworks
  (DiskArbitration headers include it).
- `package_sdks` no longer expands an empty array under `set -u`, which
  fails on macOS's bash 3.2.

## 0.1.1
- `sdk_upload` validates S3 credentials before packaging (fail fast) and
  diagnoses failures with actionable hints that need no installed AWS CLI;
  on macOS it can read keychain-stored credentials.
- README: tutorial for consuming an S3-hosted SDK.

## 0.1.0
First release under the API stability policy (`docs/api-stability.md`,
`compatibility_level = 1`).
- Foundation-importing Swift compiles on Linux executors for macOS and iOS
  targets, through a vendored rules_applecross `swift_toolchain` rule backed by
  hermetic `xcode_stage` repositories assembled from the packaged SDK.
- iOS Swift toolchains for Linux executors; the Xcode Swift resource directory
  is packaged once, in the macOS SDK archive, and shared by both stages.
- The swift.org Swift release is selected to match the SDK's interfaces.
- `sdk_upload` can package and upload in one invocation (`--package`,
  `--sdk all`) and prints the `MODULE.bazel` snippet to consume the uploaded
  object; the README has a tutorial for the S3 flow.
- Fixes and hardening: per-instance Swift toolchain artifacts, the Foundation
  framework closure (Combine, CoreServices, DiskArbitration),
  `SDKSettings.json` staging, a shared Swift module cache and lifted stderr
  cap for remote builds, and a CA bundle for the hermetic AWS CLI.

## 0.0.26
- Hermetic Mac-host builds: Darwin-exec Swift toolchains for macOS and iOS
  device from swift.org's pinned macOS package (never the host Xcode), an
  explicit `xcode_config`, and `--config=hermetic-macos` / `-ios` (see the
  README).
- x86_64 Linux Swift toolchains (compiler and C++ runtime) and explicit CPU
  constraints on every Swift toolchain.
- The Linux Swift compiler gets its C++ runtime (pinned Ubuntu debs) as
  declared action inputs.
- `sdk_upload` passes a CA bundle to the hermetic AWS CLI
  (`//tools:ca_bundle`), derived from the macOS keychain when unset.
- `SDKSettings.json` is staged in the SDK repositories (Darwin module maps
  need it) and `Combine` is in the default frameworks.
- Remote configs keep the Swift module cache in the worker's TMPDIR and lift
  the action stderr cap.
- Docs: `AGENTS.md` replaces `docs/HANDOFF.md`, plus an API stability policy
  and a 0.1.0 readiness review.

## 0.0.25
- Swift toolchains carry explicit execution CPU constraints, and x86_64 Linux
  hosts get their own Swift compiler and C++ runtime. Previously an x86_64
  remote worker selected the aarch64 Swift compiler and failed with
  "Exec format error".

## 0.0.24
- Hermetic Mac-host builds: `--config=hermetic-macos` / `--config=hermetic-ios`
  (from `bazelrc.fragment`) disable host Xcode metadata and tools, require
  sha256 on SDK archives, and fail instead of falling back to the host SDK.
  `--xcode_version_config` selects the checked-in
  `//xcode:hermetic_xcode_config`.
- The Darwin Swift toolchain comes from swift.org's pinned macOS package
  instead of the installed Xcode, and Darwin-exec Swift toolchains are
  registered for macOS and iOS device.
- A Darwin aarch64 exec platform is declared for hermetic-llvm, so Mac hosts
  use the hermetic cc toolchain instead of Xcode's clang.
- `osx.frameworks(all = True)` keeps the framework-conditional headers
  (`device/` for IOKit, `libDER`, Tcl/Tk, cups).

## 0.0.23
- `sdk_upload` passes a CA bundle to the hermetic AWS CLI: set
  `//tools:ca_bundle` (or `AWS_CA_BUNDLE`), or on macOS let the script derive
  one from the keychains. The CLI ships its own CA store and does not read
  the system trust store, so endpoints trusted by the OS previously failed
  TLS verification.

## 0.0.22
- macOS SDK keeps the framework-conditional header sets (`device/` for
  IOKit, `libDER` for Security, Tcl/Tk, cups) when
  `osx.frameworks(all = True)` stages every framework. Previously IOKit's
  headers were included while `device/device_types.h` was excluded, breaking
  any target that includes `<IOKit/IOKitLib.h>`.
- `usr/include/device.modulemap` is now kept together with the `device/`
  headers.

## 0.0.20
- SDK extraction prunes dangling symlinks (framework stubs of frameworks the
  minimal sysroot lacks), fixing "file type ... not supported" failures with
  packaged SDK tarballs.
- `sdk_upload` reads `//tools:s3_bucket`, `s3_endpoint` and `aws_profile`
  flags, so `.bazelrc` configures it.

## 0.0.19
- SDK archive extraction tolerates include patterns that match nothing
  (bsdtar exits non-zero for them even though the extraction succeeded).

## 0.0.18
- `package_sdks` resolves its runfiles from any main repository, not only
  this one.

## 0.0.17
- SDK archives can be referenced by label with
  `osx.from_archive(archive = ...)` / `osx.ios_from_archive(archive = ...)`.

## 0.0.16
- The release workflow keeps the patched-archive attach job alive when tests
  are skipped.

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
