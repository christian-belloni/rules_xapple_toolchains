# rules_xapple_toolchains

Bazel toolchains for building and bundling Apple targets (macOS, iOS) with
hermetic execution, built on top of
[hermetic-llvm](https://github.com/hermeticbuild/hermetic-llvm) and
[rules_apple](https://github.com/bazelbuild/rules_apple).

The scope is hermetic execution: every tool, SDK and runtime is a declared
input, so `macos_application` and `ios_application` targets - Swift
included - build without a Mac. Linux executors are supported as well. A Mac
is only needed to produce a portable, self-hostable SDK tarball when you want
to pin a specific Xcode SDK instead of hermetic-llvm's default Apple CDN
download.

## Status

- macOS and iOS device applications build on a macOS host, including Swift
  that imports Foundation (validated for both target platforms).
- On Linux executors, C/ObjC Apple targets and plain Swift libraries build;
  Foundation-importing Swift builds through the vendored Swift toolchain
  described under [Swift on Linux](#swift-on-linux) (validated on an x86_64
  remote worker for macOS and iOS targets).
- The resulting `.app` is code signed (ad-hoc identity by default, like
  rules_apple) and otherwise matches a native rules_apple build except for
  Xcode/SDK metadata fields in `Info.plist`.
- `//tools:codesigningtool` adapts rules_apple's signing tool to
  [rules_apple_codesign](https://github.com/christian-belloni/rules_apple_codesign):
  portable `rcodesign` on every host, including macOS.

## Setup

Add the module. It is not published on the Bazel Central Registry yet, so point
Bazel at a release archive or a checkout:

```starlark
# MODULE.bazel
bazel_dep(name = "rules_xapple_toolchains", version = "<version>")

archive_override(
    module_name = "rules_xapple_toolchains",
    urls = ["https://github.com/christian-belloni/rules_xapple_toolchains/releases/download/v<version>/rules_xapple_toolchains-<version>.tar.gz"],
    integrity = "sha256-...",
)
# or, for a local checkout:
# local_path_override(module_name = "rules_xapple_toolchains", path = "/path/to/rules_xapple_toolchains")
```

Each GitHub release's notes contain the exact snippet (with the version and
integrity filled in) for the current release.

Bazel only honors version overrides from the root module, and only applies
patches stored in your main repository, so your workspace has to vendor both.
Copy `overrides.MODULE.bazel` and the `patches/` directory from the module into
your workspace and include the overrides (or paste the blocks directly):

```starlark
include("//:overrides.MODULE.bazel")
```

Instead of vendoring `patches/`, you can use the patched module archives that
each release attaches: copy `overrides-archive.MODULE.bazel` from the release
assets into your workspace and include it the same way. It contains
`archive_override` blocks (with integrity) for every patched module.

The module registers its toolchains itself. Bazel 10 restricts registrations
from dependency modules (`--incompatible_restrict_non_root_registrations`), so
a root module should register them too: copy `toolchains.MODULE.bazel` into
your workspace and include it:

```starlark
include("//:toolchains.MODULE.bazel")
```

Copy `bazelrc.fragment` into your workspace and import it:

```text
# .bazelrc
try-import %workspace%/bazelrc.fragment
```

Then define Apple targets as usual:

```starlark
# BUILD
load("@rules_apple//apple:macos.bzl", "macos_application")
load("@rules_cc//cc:cc_library.bzl", "cc_library")

cc_library(name = "main", srcs = ["main.c"])

macos_application(
    name = "HelloApp",
    bundle_id = "com.example.hello",
    infoplists = ["Info.plist"],
    minimum_os_version = "14.0",
    deps = [":main"],
)
```

Build:

```sh
bazel build --config=macos @rules_xapple_toolchains//examples/macos_app:HelloApp
```

iOS device builds additionally need an iPhoneOS SDK archive, see
[The SDK tarball](#the-sdk-tarball-the-only-mac-only-step).

## Swift on Linux

Swift compiles on Linux through a vendored copy of rules_applecross's
`swift_toolchain` rule (`swift_toolchain/swift_toolchain_rule.bzl`). It reads an
Xcode-shaped developer tree that the `@xcode_stage_macos` repository assembles
from the packaged SDK with hardlinks (`swift_toolchain/xcode_stage.bzl`), so
nothing is duplicated on disk and no Xcode installation is needed.

The toolchain is not the default; select it with `--extra_toolchains`:

```sh
bazel build --config=macos \
  --extra_toolchains=@rules_xapple_toolchains//swift_toolchain:macos_swift_toolchain_vendored_linux_toolchain \
  //my/swift:target
```

Requirements and notes:

- The packaged SDK must carry the Xcode Swift resource directory
  (`usr/lib/xcode-swift`, written by `make_macos_sdk_tarball.sh`) and enough
  frameworks - use `osx.frameworks(all = True)` for Foundation.
- The Swift release is matched to the SDK's interfaces
  (`swift_toolchain/versions.bzl`); an unknown version fails with instructions.
- `@llvm_prebuilt` must map the LLVM prebuilt of the client host, because
  repository rules run there.
- The iOS target uses the same mechanism with an `iPhoneOS` stage.

### OpenAppleMacrosServer: prebuilt or from source

SwiftUI and Foundation macros are expanded by `OpenAppleMacrosServer`.
By default the prebuilt release archives are downloaded (`open_apple_macros`
in `MODULE.bazel`).
To build the server from source with Bazel instead, enable the source
backend and the config matching the execution host:

```sh
# macOS execution host
bazel build --config=macos \
  --config=open_apple_macros_source_macos \
  //my/swift:target

# NativeLink x86_64 Linux execution host
bazel build --config=macos --config=nativelink \
  --config=open_apple_macros_source_linux_x86_64 \
  //my/swift:target
```

Also available: `open_apple_macros_source_linux_aarch64`.
The direct flag is
`--//swift_toolchain:open_apple_macros_backend=source` (or
`--@rules_xapple_toolchains//swift_toolchain:open_apple_macros_backend=source`
from a consumer).

When building from source:

- The upstream sources are fetched from release archives, never a commit or
  branch: `OpenAppleMacros` `v1.5.0` and `swift-syntax` `604.0.0`, both pinned
  by SHA-256 in `MODULE.bazel`.
- `patches/open_apple_macros/0001-state-classes.patch` fixes `@State` inside
  classes (rules_apple-style patch applied to the release source).
- `swift_toolchain/open_apple_macros/open_apple_macros.BUILD.bazel` and
  `swift_syntax.BUILD.bazel` define the Bazel targets for the two source
  repositories.
- The host Swift toolchains in `swift_toolchain/BUILD` compile the server;
  they are scoped to the dedicated `host_platform_*` execution platforms so
  they never compete with the Apple target Swift toolchains.

## The SDK tarball (the only Mac-only step)

The SDKs are packaged by the `@rules_xapple_toolchains//tools:package_sdks`
executable rule. Besides
the SDK archive it records the ibtool device canvas table from the host
Xcode, so storyboard compilation knows the canvas size of each
`<device id="...">`:

```sh
# Package both SDKs into dist/ and record dist/ibtool_devices.json.
bazel run @rules_xapple_toolchains//tools:package_sdks

# Package only the iPhoneOS SDK and refresh the checked-in table.
bazel run @rules_xapple_toolchains//tools:package_sdks -- \
  --platform iphoneos \
  --device-table "$PWD/tools/ibtool_devices.json"
```

Options: `--platform iphoneos|macosx|all` (default `all`), `--output-dir
<dir>` (default `dist`), `--device-table <path>` (default
`<output-dir>/ibtool_devices.json`), `--archive-format gz|zst` (default `gz`;
`zst` is multithreaded and much faster for these multi-GB archives).

The packaged archive can also be referenced without environment variables,
either by URL or directly as a file in your workspace:

```starlark
osx = use_extension("@llvm//extensions:osx.bzl", "osx")
osx.ios_from_archive(
    archive = "//third_party:iPhoneOS.sdk.tar.gz",
    sha256 = "...",  # required (XAPPLE_ALLOW_UNPINNED_SDK=1 for local dev only)
)
use_repo(osx, "ios_sdk")
```

`osx.from_archive(...)` takes the same `archive` attribute for the macOS SDK.

The table is written into each SDK at `usr/share/xapple/ibtool_devices.json`
and read at runtime by the `@ibtool_device_table` repository, which the Mac
tools toolchain passes to `xctoolrunner` as `--xapple-device-table`. When no
SDK is configured, the checked-in `tools/ibtool_devices.json` is used, so
macOS-only builds work without an SDK archive.

The macOS SDK repository materialized by hermetic-llvm is shared: both the
C/C++ toolchain and the Swift toolchain read the Swift standard library from
it (`@macos_sdk//sysroot:usr/lib/swift`), so the SDK is configured and
extracted once. The Xcode Swift resource directory is packaged only in the
macOS SDK archive (`package_sdks` passes `--no-xcode-swift` for iPhoneOS), so
the two archives don't duplicate it.

Underneath, `tools/make_macos_sdk_tarball.sh` in the module packages the host
Xcode's SDK into a deterministic, self-hostable archive and prints the
matching `osx.from_archive(...)` snippet for hermetic-llvm. The archive
contains only Apple SDK content: it must be hosted privately, as Apple's
license does not allow redistribution.

By default hermetic-llvm downloads the macOS SDK from Apple's CDN, so no Mac
is involved at all unless you want a specific Xcode SDK.

The SDK repository is a filtered sysroot: it contains the headers of the
frameworks you list (plus `Combine`, `CoreGraphics`, `CoreFoundation`,
`CoreServices`, `DiskArbitration`, `Foundation`, `Kernel`, `OSLog`, `Security`
and `SystemConfiguration` by default - the closure Foundation needs). Extend it
when an import needs more:

```starlark
osx.frameworks(names = ["AppKit", "Metal", "QuartzCore"])
```

When you would rather not track them, include every framework of the SDK
(the sysroot gets much larger; applies to both the iOS and macOS SDK
repositories):

```starlark
osx.frameworks(all = True)
```

or set `BAZEL_MACOS_ALL_FRAMEWORKS=1`.


The macOS SDK is always required. iOS device builds add the iPhoneOS SDK on
top of it - there is no standalone iOS configuration: configure the macOS SDK
(hermetic-llvm's Apple CDN default or an archive) and then package the
iPhoneOS SDK the same way and point the llvm module at it (the SDK cannot be
redistributed):

```sh
bazel run @rules_xapple_toolchains//tools:package_sdks -- --platform iphoneos
XAPPLE_IPHONEOS_SDK_URL=file://$PWD/dist/iphoneos.sdk.tar.gz \
XAPPLE_IPHONEOS_SDK_SHA256=<sha256> \
  bazel build --config=ios @rules_xapple_toolchains//examples/ios_app:HelloIOS
```

### Storing the SDK in S3

`@rules_xapple_toolchains//tools:sdk_upload` uploads a packaged SDK archive to
S3 and prints the environment that consumes it. The AWS CLI is provided
hermetically by the rules_aws toolchain (`@aws//:aws`), so nothing has to be
installed (a system `aws` is only used outside of Bazel):

```sh
# Package the iPhoneOS SDK and upload it in one step.
bazel run @rules_xapple_toolchains//tools:sdk_upload -- \
  --bucket s3://my-bucket/sdks --package --sdk iphoneos

# Or upload an already packaged archive.
bazel run @rules_xapple_toolchains//tools:sdk_upload -- \
  --bucket s3://my-bucket/sdks \
  --file dist/iphoneos.sdk.tar.gz
```

`--package` invokes the SDK packaging (optionally with `--device-table
<json>`); `--sdk all` packages and uploads both SDKs in one run. After each
upload the tool prints the `MODULE.bazel` snippet that consumes the object
(`osx.ios_from_archive(...)` or `osx.from_archive(...)` with the URL, sha256
and strip prefix).

The upload reads its defaults from Bazel flags, so `.bazelrc` can configure it:

```text
build --//tools:s3_bucket=s3://my-bucket/sdks
build --//tools:s3_endpoint=https://s3.example.com   # S3-compatible stores
build --//tools:aws_profile=deploy
build --//tools:ca_bundle=/path/to/ca.pem            # extra CA roots
```

The hermetic AWS CLI ships its own CA store and does not read the macOS
keychain. `sdk_upload` therefore derives a CA bundle from the macOS keychains
when neither `ca_bundle` nor `AWS_CA_BUNDLE` is set, so endpoints trusted by
the system (Chrome accepts them) also work for the upload. Set
`ca_bundle`/`AWS_CA_BUNDLE` to override it, for example with only your
corporate CA.

Command-line flags to `sdk_upload` still override them, and AWS credentials
never enter the build: the upload reads them from the environment, `~/.aws`
(a `credential_process` or SSO profile works too), or - on macOS - the
keychain (it writes a private temporary credentials file for the run).
Before packaging it validates them with a cheap call (`sts
get-caller-identity`, or `s3api head-bucket` for stores without STS) and fails
fast with hints for missing or rejected credentials, expired tokens, IAM
permissions, a missing bucket, an untrusted CA or an unreachable endpoint;
`--no-check` skips that. Bazel's own `--credential_helper` only applies to its
downloader.

Downloading an `s3://` URL goes through Bazel's downloader, so add rules_s3 to
your MODULE.bazel and configure its credential helper (see the rules_s3
README), then export the printed `XAPPLE_IPHONEOS_SDK_URL` and
`XAPPLE_IPHONEOS_SDK_SHA256`. rules_s3's `s3_file` / `s3_archive` repository
rules can also pin individual artifacts in MODULE.bazel, and rules_aws'
`s3_sync` rule uploads Bazel-built artifacts declared in a BUILD file.

## Tutorial: consuming an SDK uploaded to S3

The complete flow: package and upload on a Mac, then consume from any host.

### 1. Package and upload (on a Mac)

```sh
bazel run @rules_xapple_toolchains//tools:sdk_upload -- \
  --bucket s3://my-bucket/sdks --package --sdk all
```

`--sdk all` packages and uploads both SDKs (use `iphoneos` or `macosx` for
one). Each upload prints its URL, sha256 and the `MODULE.bazel` snippet to
paste, for example:

```starlark
osx = use_extension("@llvm//extensions:osx.bzl", "osx")
osx.ios_from_archive(
    urls = ["s3://my-bucket/sdks/iPhoneOS.sdk.tar.gz"],
    sha256 = "<sha256 printed by the upload>",
    strip_prefix = "iPhoneOS.sdk",
)
use_repo(osx, "ios_sdk")
```

The macOS one uses `osx.from_archive(...)` and `strip_prefix = "MacOSX.sdk"`
with `use_repo(osx, "macos_sdk")`.

### 2. MODULE.bazel

```starlark
module(name = "my_app")

bazel_dep(name = "rules_xapple_toolchains", version = "<version>")
archive_override(
    module_name = "rules_xapple_toolchains",
    urls = ["https://github.com/christian-belloni/rules_xapple_toolchains/releases/download/v<version>/rules_xapple_toolchains-<version>.tar.gz"],
    integrity = "sha256-...",
)

# Patched modules: vendor overrides.MODULE.bazel and patches/, or include the
# release's overrides-archive.MODULE.bazel instead.
include("//:overrides.MODULE.bazel")

# Toolchain registrations (needed on Bazel 10, and for Linux Swift).
include("//:toolchains.MODULE.bazel")

# Bazel downloads s3:// URLs with its own downloader.
bazel_dep(name = "rules_s3", version = "<version>")

osx = use_extension("@llvm//extensions:osx.bzl", "osx")
osx.from_archive(
    urls = ["s3://my-bucket/sdks/MacOSX.sdk.tar.gz"],
    sha256 = "<sha256>",
    strip_prefix = "MacOSX.sdk",
)
osx.ios_from_archive(
    urls = ["s3://my-bucket/sdks/iPhoneOS.sdk.tar.gz"],
    sha256 = "<sha256>",
    strip_prefix = "iPhoneOS.sdk",
)
use_repo(osx, "ios_sdk", "macos_sdk")
```

Configure rules_s3's credential helper as its README describes (or use a
`--downloader_config` rewrite to an HTTP gateway). The macOS SDK is always
required; the iPhoneOS SDK is added on top for iOS targets.

### 3. .bazelrc

```text
try-import %workspace%/bazelrc.fragment

# Target platform
build --config=macos
# build --config=ios

# Remote execution (Linux executors)
build:remote --remote_executor=grpcs://<executor>
build:remote --remote_cache=grpcs://<executor>
build:remote --remote_instance_name=main
build:remote --remote_default_exec_properties=OSFamily=Linux
build:remote --remote_default_exec_properties=container-image=<worker image>

# Swift on Linux executors: select the vendored toolchains
build --extra_toolchains=@rules_xapple_toolchains//swift_toolchain:macos_swift_toolchain_vendored_linux_toolchain
build --extra_toolchains=@rules_xapple_toolchains//swift_toolchain:ios_swift_toolchain_vendored_linux_toolchain
```

On a Mac host use the `..._vendored_toolchain` instances instead (no
`_linux`); the `_linux` variants match Linux execution platforms.

### 4. Build

```sh
bazel build --config=remote --config=macos //:MyMacApp
bazel build --config=remote --config=ios   //:MyIOSApp
```

Supported configurations are macOS alone or macOS + iPhoneOS; there is no
standalone iOS setup. `XAPPLE_IPHONEOS_SDK_URL`/`_SHA256` (and the macOS
equivalents) work instead of the archive tags when you prefer environment
variables.

## Hermetic builds

`bazelrc.fragment` also provides `--config=hermetic-macos` and
`--config=hermetic-ios`. They combine the target platform with the hermetic
settings:

- `XAPPLE_HERMETIC=1`: the SDK repositories fail instead of falling back to
  the host Xcode, and archive tags must carry a `sha256`.
- `--xcode_version_config=@rules_xapple_toolchains//xcode:hermetic_xcode_config`:
  Xcode/SDK version metadata comes from a checked-in configuration instead of
  the host Xcode. Adjust `//xcode:hermetic_xcode_config`, or pass
  `--xcode_version` / `--macos_sdk_version` / `--ios_sdk_version`, to match
  the SDK archives you consume.

The Swift toolchain used on Mac hosts comes from swift.org's pinned macOS
package, never from the installed Xcode.

Limitation: `--xcode_version_config` cannot be set from `MODULE.bazel`.
Bazel's default configuration field points at `@local_config_xcode`, and only
a command-line flag (or a config in `.bazelrc`) can redirect it - the fragment
does that inside `--config=hermetic`. A root module can also `override_repo`
the generated `local_config_xcode` repository, but that is an explicit
MODULE edit as well.

## API stability and support

The public API is defined in [docs/api-stability.md](docs/api-stability.md).
From 0.1.0 the module sets `compatibility_level = 1` and follows the
versioning and deprecation policy described there: patch releases are fixes
and additions, minor releases may break the 0.x API (announced in
`CHANGELOG.md`), and everything not listed as stable is internal.

| | Supported |
| --- | --- |
| Execution hosts | Linux aarch64/x86_64 (remote execution via actiond or NativeLink); macOS aarch64 for local builds |
| Bazel | 9.4.0 (see `.bazelversion`); bzlmod required |
| Targets | macOS arm64 and iOS device arm64 (tested); macOS x86_64 is declared but untested |
| Apple inputs | SDK archives produced from Xcode (they carry the Xcode Swift resource directory); the swift.org Swift release is matched to the SDK |
| Not supported | iOS simulator, tvOS, watchOS, visionOS, Catalyst; provisioning-profile driven identity selection |

## Design

- `//toolchains:mac_tools` implements rules_apple's Mac tools toolchain. It
  forwards the portable Python tools from rules_apple's own toolchain and
  overrides the Xcode-bound tools:
  - `codesigningtool`: an adapter over `rules_apple_codesign` (portable
    `rcodesign` on every host, including macOS) that translates rules_apple's
    in-place CLI and copies the signed result back.
  - `environment_plist_tool`: generates the bundle environment plist from the
    platform/SDK version instead of shelling out to `xcrun`/`xcodebuild`.
  - `provisioning_profile_tool`: extracts the embedded plist from a
    provisioning profile with a pure-Python CMS SignedData DER parser instead
    of macOS `security cms` or `openssl`.
- The cc toolchain comes from hermetic-llvm (hermetic clang, `ld64.lld` and
  an SDK sysroot); Swift uses rules_swift, or for Linux execution the
  vendored rules_applecross rule reading an Xcode-shaped tree assembled from
  the SDK (`xcode_stage`).
- Apple targets are described by `@rules_xapple_toolchains//platforms`, which combine
  hermetic-llvm's target constraints with apple_support's Apple constraints.

## Patches

Patches are applied with `single_version_override` and are listed in
`MODULE.bazel`:

| Module | Patch | Why |
| --- | --- | --- |
| `llvm` | `0001-resource-directory-placeholder.patch` | actiond drops empty tree artifacts; stage a marker in the macOS resource directory |
| `llvm` | `0002-ios-device-support.patch` | iOS/Darwin target platform, iPhoneOS SDK repository, toolchain arguments, SDK include/exclude lists |
| `apple_support` | `0001-drop-requires-darwin.patch` | hermetic Apple tools don't need a Darwin execution platform |
| `rules_apple` | `0001-linux-execution.patch` | public toolchain types, move macOS exec constraints to toolchain declarations |
| `rules_apple` | `0002-linux-cc-toolchain-forwarder.patch` | the default cc toolchain forwarder is not macOS-only |
| `rules_apple` | `0003-plisttool-without-plutil.patch` | plisttool reads/writes XML and binary plists with `plistlib` instead of `plutil` |
| `rules_apple` | `0004-cpp-link-for-objc-executable.patch` | link through C++ variables; hermetic-llvm has no library expansion for `objc-executable` |
| `rules_apple` | `0005-bundletool-writable-tree.patch` | reuse a pre-created read-only output tree instead of removing it |
| `rules_apple` | `0007-remote-unsigned-bundling.patch` | unsigned device bundles may be built remotely |
| `rules_apple` | `0008-llvm-strip.patch` | binary stripping runs the hermetic `llvm-strip` instead of `xcrun strip` |
| `rules_apple` | `0009-ibtool-device-table.patch` | pass the SDK's ibtool device canvas table to the storyboard compiler |
| `rules_apple` | `0010-tree-artifacts-default.patch` | default Apple bundle rules to tree artifacts instead of archives |
| `rules_apple` | `0011-hermetic-plist-compiler.patch` | compile `.plist`/`.strings` resources with the hermetic `//tools:plist_compiler` instead of host `plutil` |
| `rules_python` | `0001-no-env-interpreter.patch` | invoke the Python interpreter directly; minimal action runtimes have no `env` dispatch |
| `rules_swift` | `0001-darwin-support.patch` | Darwin linkopts, staged standard library, resource directory, deployment target on the triple, Xcode SDK triple fallback, host Swift builds with the hermetic cc toolchain |
| `rules_swift` | `0002-macro-expansion-keep-file.patch` | actiond drops empty tree artifacts; keep a marker in the macro-expansion output |

OpenAppleMacros source builds additionally apply
`patches/open_apple_macros/0001-state-classes.patch` to the OpenAppleMacros
v1.5.0 release source.

## Testing

```sh
bazel test --config=nativelink --config=macos //...
```

`smoke/consumer` is a nested workspace that consumes this module the way
another project would (vendored `overrides.MODULE.bazel` and `patches/`,
`bazelrc.fragment`, `local_path_override`):

```sh
cd smoke/consumer
bazel build --config=macos //...
```

`--strategy=TestRunner=local` is only needed with the legacy actiond VM: Bazel's test wrapper is a shell script that needs a full Unix userland (`sed`, `awk`, `tr`), which actiond's minimal VM does not provide. NativeLink's Ubuntu worker runs it remotely.

## Known limitations

- Signing goes through `rules_apple_codesign`'s portable `rcodesign` backend on every host, including macOS. Ad-hoc signatures work everywhere; certificate-backed signing requires a PKCS#12 certificate and password file on the `codesigningtool` target. `rules_apple` embeds the provisioning profile, but the portable backend does not select an identity from it; a profile or non-ad-hoc identity without a configured certificate falls back to ad-hoc with a warning.
- `xctoolrunner` is provided by the Rust implementation in
  `@rules_xapple_toolchains//tools` and is
  wired into rules_apple's Mac tools toolchain, where it also acts as the
  `xctoolrunner` dispatcher. It covers image, color and app icon renditions;
  `ibtool` covers basic storyboards (views, image views, colors, layout
  guides, proxies, outlet connections); other Xcode resource tools (`momc`,
  `metal`, `coremlc`, App Intents) are not available on Linux yet and fail at
  execution.
- The `xctoolrunner` Rust binary is built hermetically with rules_rs from
  `tools/Cargo.lock`; plain `cargo` remains the local development loop.
- The `Info.plist` Xcode/SDK build metadata fields are empty until the SDK
  manifest is wired into the environment plist tool.
- Test execution requires a host with a full userland (see above).
- The Linux Swift toolchain is selected with `--extra_toolchains`; it is not
  the default. The iPhoneOS stage on Linux and the `@llvm_prebuilt` host
  mapping are deployment details documented in `AGENTS.md`.
