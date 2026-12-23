"""Swift toolchain with the Darwin standard libraries staged in.

rules_swift derives the compiler resource directory from the Swift driver
(`<root>/usr/lib/swift`). A Linux toolchain only ships `host` and `linux`
there, so a Darwin target cannot find its standard library. This rule
acquires a Swift toolchain and stages the Darwin standard libraries next to
it under Swift's platform directory names:

- `iphoneos` from the iPhoneOS SDK archive (`XAPPLE_IPHONEOS_SDK_URL` /
  `XAPPLE_IPHONEOS_SDK_SHA256`).
- `macosx` from the macOS SDK repository hermetic-llvm already materializes
  (`macos_sdk`, e.g. `@macos_sdk//sysroot`), so the SDK is configured and
  extracted once. Without it, the archive (`XAPPLE_MACOS_SDK_URL` /
  `XAPPLE_MACOS_SDK_SHA256`) or the host Xcode is used.

The toolchain itself comes from `urls`/`sha256` (e.g. the Linux Swift release,
or swift.org's macOS `.pkg`). Without an archive the targets fail with an
actionable message: the host Xcode toolchain is never used.
"""

load(":versions.bzl", "host_platform", "release_for")

def _extract_pkg(rctx, url, sha256):
    """Expands an Apple .pkg and keeps its installed payload tree."""
    if not rctx.os.name.startswith("mac os"):
        fail("extracting a .pkg Swift toolchain requires macOS (pkgutil)")
    rctx.download(url = url, sha256 = sha256, output = "swift.pkg")
    result = rctx.execute(["/usr/sbin/pkgutil", "--expand-full", "swift.pkg", "installed"])
    if result.return_code != 0:
        fail("expanding the Swift toolchain package failed: %s" % result.stderr)
    # The payload contains the installed tree (usr/bin, usr/lib, ...).
    find_usr = rctx.execute([
        "bash",
        "-c",
        "find installed -maxdepth 4 -type d -name usr | head -1",
    ])
    usr = find_usr.stdout.strip()
    if not usr:
        fail("no usr/ payload found in the Swift toolchain package")
    root = usr.rsplit("/", 1)[0]
    rctx.execute([
        "bash",
        "-c",
        "cp -a '{root}/.' . && rm -rf installed swift.pkg".format(root = root),
    ])

# What the SDK contributes when the Swift toolchain already ships its modules:
# the linker stubs (and back-deployment libraries) it lacks.
_LINK_STUBS = ["*.tbd", "libswiftCompatibility*"]

def _matches(name, patterns):
    if not patterns:
        return True
    for pattern in patterns:
        if pattern.startswith("*") and name.endswith(pattern[1:]):
            return True
        if pattern.endswith("*") and name.startswith(pattern[:-1]):
            return True
        if name == pattern:
            return True
    return False

def _stage_sdk_from_archive(rctx, env_prefix, platform_dir, patterns = None):
    url = rctx.os.environ.get(env_prefix + "_URL", "")
    sha256 = rctx.os.environ.get(env_prefix + "_SHA256", "")
    if not url or not sha256:
        return False

    archive = platform_dir + ".sdk.tar.gz"
    tmp = platform_dir + ".sdk.tmp"
    rctx.download(url = url, sha256 = sha256, output = archive)
    rctx.execute(["mkdir", "-p", tmp])
    result = rctx.execute([
        "tar",
        "-xzf",
        archive,
        "-C",
        tmp,
        # <SDK>.sdk/usr/lib/swift/<rest> -> <rest>
        "--strip-components=4",
        "*/usr/lib/swift",
    ])
    if result.return_code != 0:
        fail("extracting the %s Swift stdlib failed: %s" % (platform_dir, result.stderr))
    rctx.execute(["mkdir", "-p", "usr/lib/swift/" + platform_dir])
    for entry in rctx.path(tmp).readdir():
        name = entry if type(entry) == "string" else entry.basename
        if not _matches(name, patterns):
            continue
        target = "usr/lib/swift/" + platform_dir + "/" + name
        if rctx.path(target).exists:
            continue
        rctx.execute(["cp", "-a", tmp + "/" + name, target])
    rctx.execute(["rm", "-rf", tmp, archive])
    return True

def _stage_from_sdk(rctx, sdk, platform_dir, patterns = None):
    """Links the Swift standard library of an SDK repository into place."""
    if sdk == None:
        return False
    sdk_swift = rctx.path(sdk)
    if not sdk_swift.exists:
        return False
    # Directory artifacts are not part of this repository's cache key: watch
    # the tree so changed SDK contents invalidate the fetch.
    rctx.watch_tree(sdk_swift)
    rctx.execute(["mkdir", "-p", "usr/lib/swift/" + platform_dir])
    for entry in sdk_swift.readdir():
        name = entry if type(entry) == "string" else entry.basename
        if not _matches(name, patterns):
            continue
        target = "usr/lib/swift/" + platform_dir + "/" + name
        if rctx.path(target).exists:
            continue
        rctx.symlink(sdk_swift.get_child(name), target)
    return True

def _stage_host_macos_stdlib(rctx):
    if not rctx.os.name.startswith("mac os"):
        return False
    result = rctx.execute(
        ["/usr/bin/xcrun", "--sdk", "macosx", "--show-sdk-path"],
        environment = {
            "DEVELOPER_DIR": rctx.os.environ.get("DEVELOPER_DIR", ""),
        },
    )
    if result.return_code != 0 or not result.stdout.strip():
        return False
    sdk_path = result.stdout.strip()
    sdk_swift = rctx.path(sdk_path + "/usr/lib/swift")
    if not sdk_swift.exists:
        return False
    rctx.execute(["mkdir", "-p", "usr/lib/swift/macosx"])
    # The SDK's usr/lib/swift is the macOS standard library itself; the
    # compiler looks for it under the "macosx" platform directory. Link the
    # entries one by one so the toolchain-only resources below can be merged
    # in.
    for entry in sdk_swift.readdir():
        name = entry if type(entry) == "string" else entry.basename
        target = "usr/lib/swift/macosx/" + name
        if rctx.path(target).exists:
            continue
        rctx.symlink(sdk_swift.get_child(name), target)

    _stage_host_macos_toolchain_extras(rctx)
    return True

def _stage_host_macos_toolchain_extras(rctx):
    """Merges the Swift resources Xcode keeps in the toolchain, if hosted."""
    if not rctx.os.name.startswith("mac os"):
        return
    # Swift expects its legacy layouts, compatibility libraries and runtime
    # dylibs next to the standard library, but Xcode keeps them in the
    # toolchain rather than the SDK.
    find_swiftc = rctx.execute(
        ["/usr/bin/xcrun", "--find", "swiftc"],
        environment = {
            "DEVELOPER_DIR": rctx.os.environ.get("DEVELOPER_DIR", ""),
        },
    )
    if find_swiftc.return_code == 0 and find_swiftc.stdout.strip():
        toolchain_swift = rctx.path(find_swiftc.stdout.strip()).dirname.dirname.get_child("lib").get_child("swift").get_child("macosx")
        if toolchain_swift.exists:
            for entry in toolchain_swift.readdir():
                name = entry if type(entry) == "string" else entry.basename
                if name.startswith("layouts-") or name.endswith(".dylib") or name.startswith("libswiftCompatibility"):
                    if not rctx.path("usr/lib/swift/macosx/" + name).exists:
                        rctx.symlink(toolchain_swift.get_child(name), "usr/lib/swift/macosx/" + name)

def _stage_missing_toolchain(rctx):
    """Creates failing stubs; the real toolchain must come from an archive."""
    message = (
        "no Darwin Swift toolchain for this host: add the platform to " +
        "swift_toolchain/versions.bzl. The host Xcode toolchain is never used."
    )
    for name in ["swiftc", "swift-autolink-extract", "swift-symbolgraph-extract"]:
        rctx.file(
            "usr/bin/" + name,
            "#!/bin/sh\necho '%s' >&2\nexit 1\n" % message,
            executable = True,
        )
    rctx.file("usr/lib/swift/shims/module.modulemap", "")

def _swift_toolchain_repo_impl(rctx):
    # A refetch can reuse the repository directory (e.g. after a failed
    # fetch), so start from a clean slate.
    for entry in ["usr", "installed", "swift.pkg"]:
        if rctx.path(entry).exists:
            rctx.delete(entry)
    version = rctx.read(rctx.attr.swift_version).strip()
    # The artifact is per toolchain instance: the repository rules run on the
    # client host, which may differ from the execution platform.
    platform = rctx.attr.platform or host_platform(rctx)
    release = release_for(version, platform)
    urls = [release.url]
    sha256 = release.sha256
    strip_prefix = release.strip_prefix

    archive_type = rctx.attr.type
    if urls and not archive_type:
        archive_type = "pkg" if urls[0].split("?")[0].endswith(".pkg") else "tar.gz"

    if urls:
        if archive_type == "pkg":
            # swift.org publishes the macOS toolchain as a .pkg (xar + cpio).
            # Other hosts cannot expand it - and never select the Darwin
            # toolchains - so do not download it there.
            if rctx.os.name.startswith("mac os"):
                _extract_pkg(rctx, urls[0], sha256)
            else:
                _stage_missing_toolchain(rctx)
        else:
            rctx.download_and_extract(
                url = urls[0],
                sha256 = sha256,
                strip_prefix = strip_prefix,
            )
        rctx.file("BUILD.bazel", rctx.read(rctx.attr.build_file))

        # usr/lib/swift/clang is a directory symlink to usr/lib/clang/<version>,
        # and globs do not follow directory symlinks: replace it with a real
        # directory so the clang resource headers (stdarg.h, ...) can be staged.
        rctx.execute(["bash", "-c", """
if [ -L usr/lib/swift/clang ]; then
  cp -RL usr/lib/swift/clang usr/lib/swift/clang.real
  rm usr/lib/swift/clang
  mv usr/lib/swift/clang.real usr/lib/swift/clang
fi
"""])

        # Keep the repository usable for Linux-only builds when no SDK is
        # configured.
        patterns = _LINK_STUBS if rctx.attr.sdk_stdlibs == "link_stubs" else None
        if rctx.attr.sdk_stdlibs != "none":
            if _stage_sdk_from_archive(rctx, "XAPPLE_IPHONEOS_SDK", "iphoneos", patterns):
                if not patterns:
                    # rules_swift refers to the platform as "ios"; the
                    # compiler uses "iphoneos". Expose both names.
                    rctx.symlink("iphoneos", "usr/lib/swift/ios")

            if _stage_from_sdk(rctx, rctx.attr.macos_swift_stdlib, "macosx", patterns):
                # The SDK does not ship the toolchain-only resources (legacy
                # layouts, back-deployment libraries); merge them from the
                # host when there is one. Hermetic builds must not read it.
                if not patterns and rctx.os.environ.get("XAPPLE_HERMETIC") != "1":
                    _stage_host_macos_toolchain_extras(rctx)
            elif not _stage_sdk_from_archive(rctx, "XAPPLE_MACOS_SDK", "macosx", patterns):
                if rctx.os.environ.get("XAPPLE_HERMETIC") == "1":
                    fail("XAPPLE_HERMETIC=1 requires a macOS SDK for the Swift standard library")
                _stage_host_macos_stdlib(rctx)
    else:
        _stage_missing_toolchain(rctx)
        rctx.file("BUILD.bazel", rctx.read(rctx.attr.build_file))

    # The SwiftShims module map must match the SDK's Swift interfaces: replace
    # the compiler's bundled shims with the SDK's (a pinned input).
    if rctx.attr.macos_swift_stdlib != None:
        sdk_shims = rctx.path(rctx.attr.macos_swift_stdlib).get_child("shims")
        if sdk_shims.exists:
            rctx.execute(["rm", "-rf", "usr/lib/swift/shims"])
            rctx.execute(["mkdir", "-p", "usr/lib/swift/shims"])
            for entry in sdk_shims.readdir():
                name = entry if type(entry) == "string" else entry.basename
                rctx.symlink(sdk_shims.get_child(name), "usr/lib/swift/shims/" + name)

    # Assemble the Swift resource directory Darwin compiles need: the Xcode
    # toolchain's host runtime and clang headers (packaged in the SDK under
    # usr/lib/xcode-swift) plus the SDK's shims and platform standard
    # libraries (already staged above). Nothing is duplicated in the SDK
    # archive.
    if rctx.attr.macos_swift_stdlib != None:
        stdlib = rctx.path(rctx.attr.macos_swift_stdlib)
        xcode_swift = stdlib.dirname.dirname.dirname.get_child("usr").get_child("lib").get_child("xcode-swift")
        if xcode_swift.exists:
            rctx.execute(["mkdir", "-p", "usr/lib/swift/xcode"])
            rctx.execute(["bash", "-c", "cp -a -l '{src}/.' 'usr/lib/swift/xcode/' || cp -a '{src}/.' 'usr/lib/swift/xcode/'".format(src = xcode_swift)])
            shims = stdlib.get_child("shims")
            if shims.exists:
                rctx.execute(["bash", "-c", "mkdir -p usr/lib/swift/xcode/shims && cp -a '{src}/.' usr/lib/swift/xcode/shims/".format(src = shims)])
            for platform in ["iphoneos", "macosx"]:
                platform_dir = rctx.path("usr/lib/swift/" + platform)
                if platform_dir.exists:
                    # The Xcode resource directory wins; the SDK only fills
                    # in what it lacks.
                    rctx.execute([
                        "bash",
                        "-c",
                        "mkdir -p 'usr/lib/swift/xcode/{p}' && cp -a -n -l '{src}/.' 'usr/lib/swift/xcode/{p}/' || cp -a -n '{src}/.' 'usr/lib/swift/xcode/{p}/'".format(p = platform, src = platform_dir),
                    ])

    # The compiler's RUNPATH includes usr/lib/swift/linux: stage the C++
    # runtime there so minimal worker userlands (no libstdc++/libgcc_s/ncurses/
    # sqlite3) can run it. The files are declared inputs via the essentials
    # filegroup.
    if rctx.attr.runtime_libs:
        rctx.execute(["mkdir", "-p", "usr/lib/swift/linux"])
        rctx.extract(rctx.path(rctx.attr.runtime_libs), output = "cxx_runtime")
        rctx.execute(["bash", "-c", "cp -a cxx_runtime/. usr/lib/swift/linux/ && rm -rf cxx_runtime"])

    # Darwin toolchains do not ship swift-autolink-extract (it is only used
    # for ELF autolinking), but rules_swift requires a label for it.
    if not rctx.path("usr/bin/swift-autolink-extract").exists:
        rctx.file(
            "usr/bin/swift-autolink-extract",
            "#!/bin/sh\necho 'swift-autolink-extract is not used on Darwin' >&2\nexit 1\n",
            executable = True,
        )

swift_toolchain_repo = repository_rule(
    implementation = _swift_toolchain_repo_impl,
    attrs = {
        "build_file": attr.label(allow_single_file = True, mandatory = True),
        "sdk_stdlibs": attr.string(
            default = "all",
            values = ["all", "link_stubs", "none"],
            doc = "What to stage from the SDK into the toolchain: all standard " +
                  "library modules, only linker stubs (when the toolchain ships " +
                  "its own modules), or nothing.",
        ),
        "macos_swift_stdlib": attr.label(
            doc = "The Swift standard library directory of the macOS SDK " +
                  "repository (e.g. @macos_sdk//sysroot:usr/lib/swift).",
        ),
        "platform": attr.string(
            doc = "Release platform key (macos, linux_aarch64, linux_x86_64); " +
                  "defaults to the host. Set it so a Linux toolchain does not " +
                  "get the host's macOS toolchain.",
        ),
        "runtime_libs": attr.label(
            allow_single_file = True,
            doc = "Archive of C++ runtime libraries staged into " +
                  "usr/lib/swift/linux (e.g. @xapple_cxx_runtime//:libs.tar.gz).",
        ),
        "swift_version": attr.label(
            allow_single_file = True,
            mandatory = True,
            doc = "File containing the Swift version that built the SDK " +
                  "(e.g. @swift_sdk_version//:version.txt); selects the " +
                  "matching swift.org release from versions.bzl.",
        ),
        "type": attr.string(
            doc = "Archive type; inferred from the URL (.pkg or tar.gz) when empty.",
        ),
    },
    environ = [
        "DEVELOPER_DIR",
        "XAPPLE_HERMETIC",
        "XAPPLE_IPHONEOS_SDK_SHA256",
        "XAPPLE_IPHONEOS_SDK_URL",
        "XAPPLE_MACOS_SDK_SHA256",
        "XAPPLE_MACOS_SDK_URL",
    ],
    doc = "A Swift toolchain with the Darwin standard libraries staged in.",
)
