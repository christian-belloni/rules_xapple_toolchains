# AGENTS

Instructions and context for agents working in `rules_xapple_toolchains`.

## Repository

Bazel toolchains for cross-compiling and bundling Apple targets from a
non-Apple host (Linux), built on hermetic-llvm, rules_apple and rules_swift.
The long-term goal is compiling the Apple client targets (macOS desktop and
iOS mobile apps, Swift) on a Linux executor.

## Status

What works:

- `macos_application` builds end to end on Linux (validated through actiond).
- `ios_application` **device** bundles build end to end on Linux (C-only
  example `//examples/ios_app:HelloIOS`, Mach-O arm64 output).
- Swift cross-compilation: `swift_library` compiles for iOS device (arm64)
  and macOS arm64 with the Linux Swift compiler; `//swift_toolchain:HelloSwiftIOS`
  and `:HelloSwiftMac` link full `.app` bundles (see the Swift notes below).
- `xctoolrunner` is a full Rust implementation in `//tools` and is wired into
  rules_apple's Mac tools toolchain as the `xctoolrunner` dispatcher. It
  compiles image sets, color sets, appearances, macOS/iOS app icons, packed
  atlases (`KLNI`), `SISM`, `BITMAPKEYS`, `.icns`, loose iOS icon PNGs and
  partial Info.plists, with structural parity to actool for client-shaped
  catalogs.
- Prebuilt `xctoolrunner` releases are consumed through
  `//tools:prebuilt_tools.bzl`; the latest published release is `v0.1.16`.
- `OpenAppleMacrosServer` is consumed prebuilt by default; it can also be
  built from release-pinned source archives (`patches/open_apple_macros/` +
  `swift_toolchain/open_apple_macros/`) by selecting
  `--//swift_toolchain:open_apple_macros_backend=source` with the matching
  host config (`--config=open_apple_macros_source_macos`,
  `_linux_x86_64` or `_linux_aarch64`).

Known gaps:

- `ibtool` covers the LaunchScreen shape (UIView/UIImageView trees, colors,
  layout guides, proxies, class swapper, outlet connections, `.storyboardc`
  and `Info.plist`) with object-graph parity against Xcode, recorded by
  `tools/record_ibtool_expected.sh`. Other UIKit elements fail loudly.
  `UIBounds`/`UICenter` follow ibtool: the root view is encoded at the
  `<device>` screen size (orientation-aware), other views at their rect.
  The device canvas table is generated from the host Xcode by
  `bazel run //tools:package_sdks` and written into packaged SDKs at
  `usr/share/xapple/ibtool_devices.json`. The `@ibtool_device_table` repo
  (`tools/device_table.bzl`) reads it from the configured SDK archive, with a
  checked-in fallback for macOS-only builds, and the Mac tools toolchain
  passes it as `--xapple-device-table`.
- No `momc`/`metal`/`coremlc`, no `xcstringstool`.
- Xcode-only tools still dispatched through `xctoolrunner`: `momc`/`mapc`,
  `metal`/`metallib`, `coremlc`, `intentbuilderc`, `xcstrings`, `pngcrush`,
  `docc`, `alticonstool`, `dossier_codesigningtool`, `main_thread_checker_tool`,
  `app_intents_nl_training_tool`, `clangrttool`, `swift_stdlib_tool`.
- Binary utilities: `strip` runs the hermetic `llvm-strip`
  (`patches/rules_apple/0008-llvm-strip.patch`). Multi-arch dSYM merging still
  calls Xcode `lipo`; wiring `llvm-lipo` means threading a tool through
  rules_apple's debug symbols partial. `install_name_tool` only appears in a
  docstring, so there is nothing to wire there.
- Code signing runs through `//tools:codesigningtool`, an adapter over
  rules_apple_codesign's portable `rcodesign` backend on every host,
  including macOS: ad-hoc and PKCS#12 certificate signing work. Provisioning
  profile metadata/entitlements are extracted by
  `//tools:provisioning_profile_tool`, a pure-Python CMS SignedData DER
  parser (no `security`/`openssl`). rules_apple embeds the provisioning
  profile, but no identity is derived from it; a profile/identity without a
  configured certificate falls back to ad-hoc with a warning. App groups are
  not supported.
- iOS simulator, tvOS, watchOS, visionOS and Catalyst are not supported.
- Asset identifier hash is unknown (a placeholder is used consistently).
- The Swift toolchain relies on the worker userland for libgcc_s, libstdc++,
  libncurses6 and libsqlite3 (actiond's runtime image lacks them;
  `swift_toolchain/cxx_runtime.bzl` has the per-action workaround).

Open work:

1. Integrate the toolchain into the Client build.
2. Provide the Xcode-toolchain pieces (layouts, compatibility libraries,
   Swift dylibs) through a supported archive so the workaround flags can go.
3. Resolve the `SDKSettings.json`/`SwiftShims` interaction (see below).

## Key files

- `MODULE.bazel` - module graph, toolchain registrations,
  `llvm`/`rules_apple`/`apple_support`/`rules_python` overrides.
- `patches/llvm/0001-resource-directory-placeholder.patch` - actiond empty
  tree-artifact workaround.
- `patches/llvm/0002-ios-device-support.patch` - iOS/Darwin target platform,
  iPhoneOS SDK repository, toolchain args, compiler-rt fixes, and the
  `osx` extension changes (SDK include/exclude lists, `all_frameworks`).
- `patches/apple_support/0001-drop-requires-darwin.patch`
- `patches/rules_apple/0007-remote-unsigned-bundling.patch`
- `toolchains/mac_tools.bzl` - Mac tools toolchain; `xctoolrunner` dispatches
  actool and ibtool. Registered for both Linux executors
  (`//toolchains/mac_tools/linux`) and Mac hosts
  (`//toolchains/mac_tools/darwin`) so Xcode's tools are never a fallback:
  ibtool actions fail loudly if the toolchain does not provide the device
  table.
- `tools/prebuilt_tools.bzl` - downloads the prebuilt `xctoolrunner` binary
  (published as `xctoolrunner-<version>-<triple>.tar.gz`).
- `tools/` - the Rust `xctoolrunner` workspace (Cargo + rules_rs), the Python
  tools and the prebuilt tool extension.
- `swift_toolchain/` - Swift cross-compilation toolchains (iOS + macOS).

## Environment

- NativeLink RBE worker (nativelink-rbe stack): `--config=nativelink` points
  at `grpcs://nativelink-rbe.babyloncloud.com` with exec properties
  `OSFamily=Linux` and the worker's container image (`.bazelrc`). The
  frontend certificate is issued by the company root CA, which the JDK does
  not trust: set `--tls_certificate` from `.user.bazelrc` (git-ignored). The
  legacy local actiond VM config is `--config=actiond`.
- Xcode 27.2 / Swift 6.4.2 on the Mac.
- Supported SDK configurations: macOS alone, or macOS + iPhoneOS. The macOS
  SDK is always required (the Swift toolchain reads the shared Xcode resource
  directory from it); there is no standalone iOS configuration.
- iPhoneOS SDK is Mac-only to produce and not redistributable:
  `tools/make_macos_sdk_tarball.sh --platform iphoneos --output dist/iPhoneOS.sdk.tar.gz`,
  then set `XAPPLE_IPHONEOS_SDK_URL`/`XAPPLE_IPHONEOS_SDK_SHA256` or use
  `osx.ios_from_archive(...)`.
  The script merges the matching Xcode toolchain Swift resources
  (`layouts-*.yaml`, `libswiftCompatibility*.a`, dylibs) into the SDK's
  `usr/lib/swift`, because Swift needs them but they are not part of the SDK.
  The macOS Swift stdlib is read from `@macos_sdk` (host Xcode with
  `BAZEL_MACOS_USE_HOST_SDK=1`, an `osx.from_archive` tag, or Apple's CDN), so
  the SDK is configured and extracted once. Without it,
  `XAPPLE_MACOS_SDK_URL`/`_SHA256` or the host Xcode is used.
- `.bazelrc`: `--config=nativelink` (remote exec on the NativeLink worker),
  `--config=macos` /
  `--config=ios` (target platforms), `--config=hermetic` (no host Xcode:
  sets `XAPPLE_HERMETIC=1` and
  `--xcode_version_config=//xcode:hermetic_xcode_config`). SDK upload settings come from
  `//tools:s3_bucket`, `s3_endpoint`, `aws_profile` and `ca_bundle` flags.
- Repository cache caveat: directory artifacts are keyed by name, not
  contents. `xcode_stage` and the Swift toolchain repository watch their SDK
  trees (`watch_tree`), so changed SDK contents refetch them; other
  repositories may still reuse a stale fetch: after SDK repositories change
  content (new SDK archive, changed include list), drop the dependent repos -
  or the whole `external/` entry - before rebuilding, or the old fetch is
  reused. `bazelrc.fragment` is the copy-paste version for consumers;
  `overrides.MODULE.bazel` holds the root-module overrides they must include.
- Dependency versions track BCR latest (`platforms` 1.1.0, `apple_support`
  2.14.0, `bazel_skylib` 1.9.2, `rules_cc` 0.2.31, `rules_shell` 0.10.0,
  `rules_swift` 4.5.0, `rules_apple` 5.5.0, `rules_python` 2.5.2, `llvm`
  0.8.27, `rules_rs` 0.2.7).
- NativeLink is the REAPI worker (`--config=nativelink`, see `.bazelrc`). It
  routes actions by platform properties only (see below); a local deployment
  can still be run from the `nativelink` release binary inside a normal Linux
  container (the official Docker image has no userland, so actions cannot run
  in it).
- Validating on a remote Linux worker from a Mac needs
  `--extra_toolchains=//swift_toolchain:macos_swift_x86_64` (and the iOS one):
  with the Darwin toolchains registered, the host execution platform wins
  over `--extra_execution_platforms` and actions run locally.
- NativeLink routes actions by platform properties only (the scheduler's
  `supported_platform_properties` types them; workers advertise them; actions
  request them with `--remote_default_exec_properties`). On a fleet with
  mixed CPU architectures, declare an architecture key (e.g. `cpu_arch` as
  `exact`), advertise it on every worker (`platform_properties: {cpu_arch:
  {query_cmd: "uname -m"}}` or static values), and request it from Bazel
  (`--remote_default_exec_properties=cpu_arch=x86_64`): `platform()`
  constraints select toolchains, they do not schedule actions. A requested
  key no worker advertises leaves actions queued forever - use the
  scheduler's `worker_match_logging_interval_s` to debug.
- The Swift compiler needs `libncurses6` and `libsqlite3-0` in the worker
  userland (`apt-get install -y libncurses6 libsqlite3-0` in the container);
  libgcc_s/libstdc++ come from the base image. For minimal runtimes like
  actiond's, `swift_toolchain/cxx_runtime.bzl` can ship them as action inputs.
- `bazel test //tools/... --config=actiond` fails in the worker runtime with
  `rustc: libgcc_s.so.1: cannot open shared object file`; run those tests
  locally instead.

## Building and testing

```sh
cargo test --manifest-path tools/Cargo.toml
bazel test //tools/...
bazel build --config=macos //...
# Foundation import tests (need a packaged SDK; all frameworks covers the
# framework closure):
BAZEL_MACOS_ALL_FRAMEWORKS=1 bazel test --config=macos //tests/swift_foundation:foundation_compiles_test
BAZEL_MACOS_ALL_FRAMEWORKS=1 bazel test --config=macos //tests/objc_foundation:objc_foundation_compiles_test
BAZEL_MACOS_ALL_FRAMEWORKS=1 bazel test --config=macos //tests/swift_swiftui:swiftui_compiles_test
bazel build //examples/macos_app_resources:HelloImageset --config=actiond --config=macos
XAPPLE_IPHONEOS_SDK_URL=... XAPPLE_IPHONEOS_SDK_SHA256=... \
  bazel build //examples/ios_app:HelloIOS --config=actiond --config=ios
XAPPLE_IPHONEOS_SDK_URL=... XAPPLE_IPHONEOS_SDK_SHA256=... \
  bazel build //swift_toolchain:hello_swift --config=actiond --config=ios
XAPPLE_IPHONEOS_SDK_URL=... XAPPLE_IPHONEOS_SDK_SHA256=... \
  bazel build //swift_toolchain:HelloSwiftIOS --config=actiond --config=ios
XAPPLE_IPHONEOS_SDK_URL=... XAPPLE_IPHONEOS_SDK_SHA256=... \
  bazel build //swift_toolchain:hello_swift --config=actiond --config=macos
```

- On a Mac, `//...` also builds the iOS targets (rules_apple transitions them
  to the iOS platform), so it needs the iPhoneOS SDK archive
  (`XAPPLE_IPHONEOS_SDK_URL`/`_SHA256` or `osx.ios_from_archive`). Scope the
  build to a package for macOS-only work.
- `//tests/app:macos_application_smoke_test` fails under a plain
  `bazel test //...`: the `.app` bundle only exists with `--config=macos`,
  and a macOS target platform has no registered test toolchain. Pre-existing;
  release CI does not run it.

## Releases

Checklist for a release:

1. Review `patches/`: drop patches upstream now provides, regenerate ones
   that no longer apply, re-read each justification.
2. Keep `overrides.MODULE.bazel` in sync with the patches (`MODULE.bazel`
   includes it); re-copy it, `toolchains.MODULE.bazel` and `patches/` into
   `smoke/consumer/` when they change.
3. Check BCR `metadata.json` for new versions of each `bazel_dep` and bump
   `MODULE.bazel`.
4. Build the examples on both platforms, run `bazel test //...`, and build the
   consumer smoke module (`cd smoke/consumer && bazel build --config=macos
   //...`).
5. Bump `module(version=...)`, the prebuilt version and its `sha256s`
   entries (from the release assets) together; a stale hash fails the
   download.
6. Update `CHANGELOG.md`, tag `v<version>` and push the tag.
7. Seed the prebuilt archives for a new version before any build at it can
   work: cancel the tag-triggered run, dispatch the release with
   `skip_tests` + `skip_binaries` (creates the release and source archive),
   then copy the previous release's `xctoolrunner-*` assets with the version
   renamed (or attach locally built ones), and only then let binaries run.
   `force_binaries` rebuilds even when change detection says nothing changed.
   Once assets exist, re-pin `sha256s` in `MODULE.bazel`.
8. Verify the published notes: `bazel run //ci:verify_release -- v<version>`.

Mechanics:

- Tag `v*` triggers `.github/workflows/release.yaml`.
- `ci/binaries_changed.py` detects whether `//tools` Rust inputs changed;
  unchanged binaries are reused from the previous release.
- `ci/patched_modules.py` packages patched copies of the overridden modules
  from BCR and generates `overrides-archive.MODULE.bazel`; the release
  workflow attaches both to the release.
- `MODULE.bazel` references a tools version through
  `prebuilt.tool(name = "xapple_tools", version = ...)`.

## Swift cross-compilation notes

Goal: compile Swift for iOS (then macOS) with a Linux Swift compiler and the
Darwin Swift stdlib from Xcode.

Working setup:

- Swift 6.4.2 for Linux aarch64 matches Xcode's Swift exactly.
- Linux `swiftc` runs on minimal worker userlands: `swift_toolchain_repo`
  stages a pinned C++ runtime (`swift_toolchain/cxx_runtime.bzl` downloads
  Ubuntu debs: libstdc++, libgcc_s, ncurses, tinfo, sqlite3, uuid, z) into
  `usr/lib/swift/linux`, which is on the compiler's RUNPATH and part of the
  declared inputs.
- rules_swift's hermetic hook (`swift_tools` + `swift_toolchain(swift_tools = ...)`)
  is used, so the compiler is a declared input.
- `//swift_toolchain:ios_swift` and `:macos_swift` are registered;
  `swift_library` compiles for iOS device (arm64) and macOS arm64.
- `//swift_toolchain:HelloSwiftIOS` and `:HelloSwiftMac` build complete
  `.app` bundles: Swift compile, link against SDK Swift runtime stubs, bundle
  (Mach-O arm64 executables). Works in `-c opt` and fastbuild.

Wiring:

- `swift_toolchain/swift_toolchain_repo.bzl` stages Darwin standard libraries
  under `<swift>/usr/lib/swift/{iphoneos,macosx}` (the compiler's resource
  directory). iPhoneOS comes from `XAPPLE_IPHONEOS_SDK_URL`/`_SHA256`; macOS
  from `XAPPLE_MACOS_SDK_URL`/`_SHA256` or the host Xcode.
- The Swift toolchain is selected to match the SDK: `@swift_sdk_version`
  reads the `swift-compiler-version` of `@macos_sdk`'s interfaces, and
  `swift_toolchain/versions.bzl` pins the swift.org release for it. Add an
  entry there when moving to a new Xcode/SDK; a mismatch fails loudly. Both
  SDKs must come from the same Xcode (the Apple CDN CLTools SDK can be one
  Swift release behind a locally packaged iPhoneOS SDK).
- The Linux Swift toolchain uses the vendored rules_applecross
  `swift_toolchain` rule (`swift_toolchain/swift_toolchain_rule.bzl`) backed by
  `@xcode_stage_macos`: an Xcode-shaped developer tree assembled with
  hardlinks from the packaged SDK (`swift_toolchain/xcode_stage.bzl`). That
  combination compiles Foundation-importing Swift on the Linux worker.
  `@llvm_prebuilt` must map the LLVM prebuilt of the client host (the
  repository rules run there; darwin-arm64 in this checkout).
- The Darwin Swift compiler itself comes from swift.org's macOS `.pkg`
  (pinned by sha256, expanded with `pkgutil`), not from the host Xcode: the
  `swift_toolchain_repo` instance for `swift_darwin_aarch64` is archive-only
  and fails loudly when no archive is configured.
- `patches/rules_swift/0001-darwin-support.patch` - for `os` macos/ios:
  emits Darwin linkopts instead of the Linux/ELF ones (`-lstdc++`, `-lrt`,
  `swiftrt.o`, `-static-libgcc`, GNU ld flags), points `-L` at the staged
  platform stdlib, and appends `minimum_os_version` to the target triple
  (Swift rejects the implied deployment minimum otherwise).
- `patches/rules_swift/0002-macro-expansion-keep-file.patch` - the worker
  writes a `.keep` marker into the macro-expansion tree artifact because
  actiond drops empty tree artifacts (otherwise fastbuild fails with
  "mandatory output ... was not created").
- `patches/llvm/0002-ios-device-support.patch` - iOS platform, iPhoneOS SDK
  repository (also excludes the duplicate libxml2 extern module map), and
  iOS-aware link flags (`-dead_strip`, no `--icf`).

Constraints:

- `SDKSettings.json` is staged in the SDK repositories. Without it Darwin's
  module maps report incompatible header search paths
  (`module '_c_standard_library_obsolete' requires feature
  'found_incompatible_headers__check_search_paths'`) and the compiler prints
  the misleading "this SDK is not supported by the compiler". It also lets
  `LC_BUILD_VERSION` record the real SDK version.
  History: it was excluded because the Linux Swift compiler combined with
  the Darwin SDK's textual interfaces failed to resolve `SwiftShims`; that
  path must be re-checked on a Linux worker (the Darwin Swift toolchain
  works with it).
- rules_apple's `swift_stdlib_tool` (bundles Swift dylibs for back-deployment)
  needs `DEVELOPER_DIR` and the runtime dylibs, which the SDK archive does
  not provide. Examples use `minimum_os_version = "26.0"` so rules_apple
  skips it.
- Darwin deployment targets follow `--ios_minimum_os` / `--macos_minimum_os`
  when set, else `minimum_os_version` on the `swift_toolchain` (18.0 iOS,
  14.0 macOS).

## Recent additions (0.0.14 - 0.1.0)

- Swift toolchains are CPU-constrained per execution host; x86_64 Linux hosts
  have their own Swift compiler and C++ runtime.
- `--config=hermetic-macos` / `--config=hermetic-ios` build without host
  Xcode metadata or tools; the Darwin Swift toolchain comes from swift.org's
  pinned macOS package.
- `sdk_upload` supplies a CA bundle to the hermetic AWS CLI
  (`//tools:ca_bundle`/`AWS_CA_BUNDLE`, derived from the macOS keychain when
  unset).
- `osx.frameworks(all = True)` keeps the framework-conditional headers
  (`device/` for IOKit, `libDER` for Security, Tcl/Tk, cups); they were
  dropped even though the frameworks were staged.
- SDKs are referenced by label: `osx.from_archive(archive = ...)` /
  `osx.ios_from_archive(archive = ...)` (no env var, no hosting needed).
- `osx.frameworks(all = True)` (or `BAZEL_MACOS_ALL_FRAMEWORKS=1`) includes
  every framework of the iOS and macOS SDK repos; `CoreGraphics` is in the
  default set because Foundation imports it.
- The macOS SDK repository from hermetic-llvm is shared by the cc and Swift
  toolchains (`@macos_sdk//sysroot:usr/lib/swift`).
- `//tools:sdk_upload` uses rules_aws' hermetic AWS CLI and reads
  `//tools:s3_bucket`, `s3_endpoint`, `aws_profile`, `ca_bundle` flags. The
  hermetic CLI uses its bundled CA store, not the macOS keychain, so the
  script derives a CA bundle from the keychains when none is configured.
- Releases attach patched module archives and `overrides-archive.MODULE.bazel`
  for consumers (`rules_apple`, `rules_swift`, `apple_support`,
  `rules_python`, `llvm`).
- `MODULE.bazel` depends on rules_aws and rules_s3.
