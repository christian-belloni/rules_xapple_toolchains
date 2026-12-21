"""Linux Swift toolchain with the Darwin standard libraries staged in.

rules_swift derives the compiler resource directory from the Swift driver
(`<root>/usr/lib/swift`). The Linux toolchain only ships `host` and `linux`
there, so a Darwin target cannot find its standard library. This rule
downloads the Linux toolchain and stages the Darwin standard libraries next
to it under Swift's platform directory names:

- `iphoneos` from the iPhoneOS SDK archive (`XAPPLE_IPHONEOS_SDK_URL` /
  `XAPPLE_IPHONEOS_SDK_SHA256`).
- `macosx` from the macOS SDK repository hermetic-llvm already materializes
  (`macos_sdk`, e.g. `@macos_sdk//sysroot`), so the SDK is configured and
  extracted once. Without it, the archive (`XAPPLE_MACOS_SDK_URL` /
  `XAPPLE_MACOS_SDK_SHA256`) or the host Xcode is used.
"""

def _stage_sdk_from_archive(rctx, env_prefix, platform_dir):
    url = rctx.os.environ.get(env_prefix + "_URL", "")
    sha256 = rctx.os.environ.get(env_prefix + "_SHA256", "")
    if not url or not sha256:
        return False

    archive = platform_dir + ".sdk.tar.gz"
    rctx.download(url = url, sha256 = sha256, output = archive)
    rctx.execute(["mkdir", "-p", "usr/lib/swift/" + platform_dir])
    result = rctx.execute([
        "tar",
        "-xzf",
        archive,
        "-C",
        "usr/lib/swift/" + platform_dir,
        # <SDK>.sdk/usr/lib/swift/<rest> -> <rest>
        "--strip-components=4",
        "*/usr/lib/swift",
    ])
    if result.return_code != 0:
        fail("extracting the %s Swift stdlib failed: %s" % (platform_dir, result.stderr))
    rctx.execute(["rm", "-f", archive])
    return True

def _stage_from_sdk(rctx, sdk, platform_dir):
    """Links the Swift standard library of an SDK repository into place."""
    if sdk == None:
        return False
    sdk_swift = rctx.path(sdk)
    if not sdk_swift.exists:
        return False
    rctx.execute(["mkdir", "-p", "usr/lib/swift/" + platform_dir])
    for entry in sdk_swift.readdir():
        name = entry if type(entry) == "string" else entry.basename
        rctx.symlink(sdk_swift.get_child(name), "usr/lib/swift/" + platform_dir + "/" + name)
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
        rctx.symlink(sdk_swift.get_child(name), "usr/lib/swift/macosx/" + name)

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

def _swift_toolchain_repo_impl(rctx):
    rctx.download_and_extract(
        url = rctx.attr.urls[0],
        sha256 = rctx.attr.sha256,
        strip_prefix = rctx.attr.strip_prefix,
    )
    rctx.symlink(rctx.attr.build_file, "BUILD.bazel")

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
    if _stage_sdk_from_archive(rctx, "XAPPLE_IPHONEOS_SDK", "iphoneos"):
        # rules_swift refers to the platform as "ios"; the compiler uses
        # "iphoneos". Expose both names.
        rctx.symlink("iphoneos", "usr/lib/swift/ios")

    if _stage_from_sdk(rctx, rctx.attr.macos_swift_stdlib, "macosx"):
        # The SDK does not ship the toolchain-only resources (legacy layouts,
        # back-deployment libraries); merge them from the host when there is
        # one.
        _stage_host_macos_toolchain_extras(rctx)
    elif not _stage_sdk_from_archive(rctx, "XAPPLE_MACOS_SDK", "macosx"):
        _stage_host_macos_stdlib(rctx)

swift_toolchain_repo = repository_rule(
    implementation = _swift_toolchain_repo_impl,
    attrs = {
        "build_file": attr.label(allow_single_file = True, mandatory = True),
        "macos_swift_stdlib": attr.label(
            doc = "The Swift standard library directory of the macOS SDK " +
                  "repository (e.g. @macos_sdk//sysroot:usr/lib/swift).",
        ),
        "sha256": attr.string(mandatory = True),
        "strip_prefix": attr.string(mandatory = True),
        "urls": attr.string_list(mandatory = True),
    },
    environ = [
        "DEVELOPER_DIR",
        "XAPPLE_IPHONEOS_SDK_SHA256",
        "XAPPLE_IPHONEOS_SDK_URL",
        "XAPPLE_MACOS_SDK_SHA256",
        "XAPPLE_MACOS_SDK_URL",
    ],
    doc = "Downloads the Linux Swift toolchain and stages the Darwin stdlibs.",
)
