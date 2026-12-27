"""An Xcode-shaped developer tree assembled from a pinned SDK archive.

The vendored rules_applecross Swift toolchain rule expects
`Xcode.app/Contents/Developer/{Platforms,Toolchains}` by path. This repository
provides exactly those paths from our SDK repositories (which already contain
the platform SDK, the platform Developer trees and the Xcode Swift resource
directory), using hardlinks so nothing is duplicated on disk.
"""

def _sdk_root(rctx, path):
    # The exported directory target can resolve one level below the sysroot.
    for _ in range(8):
        if path.exists and path.get_child("usr").exists:
            return path
        path = path.dirname
    fail("not an SDK sysroot: {}".format(rctx.attr.sdk))

def _mirror(rctx, src, dst):
    result = rctx.execute([
        "bash",
        "-c",
        "mkdir -p '{dst}' && cp -a -l '{src}/.' '{dst}/' || cp -a '{src}/.' '{dst}/'".format(
            dst = dst,
            src = src,
        ),
    ])
    if result.return_code != 0:
        fail("mirroring {} failed: {}".format(src, result.stderr))

def _xcode_stage_repo_impl(rctx):
    sdk = _sdk_root(rctx, rctx.path(rctx.attr.sdk))
    # The SDK is a directory artifact, so its contents are not part of this
    # repository's cache key unless they are watched: without this, a changed
    # SDK (new archive, changed framework include list) silently reuses the
    # old staged tree.
    rctx.watch_tree(sdk)
    platform = rctx.attr.platform
    developer = "Xcode.app/Contents/Developer"
    platform_dir = "{}/Platforms/{}.platform/Developer".format(developer, platform)

    # The platform SDK (headers, module maps, frameworks, libraries, stubs).
    _mirror(rctx, sdk, "{}/SDKs/{}.sdk".format(platform_dir, platform))

    # The platform Developer trees (XCTest and friends), packaged beside usr/.
    platform_developer = sdk.get_child("Developer")
    for entry in ["Library", "usr"]:
        if platform_developer.get_child(entry).exists:
            _mirror(rctx, platform_developer.get_child(entry), "{}/{}".format(platform_dir, entry))
        else:
            rctx.execute(["mkdir", "-p", "{}/{}".format(platform_dir, entry)])

    # The Xcode Swift resource directory (clang headers, shims, host runtime,
    # platform modules), packaged as usr/lib/xcode-swift.
    resource_sdk = sdk
    if rctx.attr.swift_resource_sdk:
        resource_sdk = _sdk_root(rctx, rctx.path(rctx.attr.swift_resource_sdk))
        if resource_sdk != sdk:
            rctx.watch_tree(resource_sdk)
    xcode_swift = resource_sdk.get_child("usr").get_child("lib").get_child("xcode-swift")
    if not xcode_swift.exists:
        # The Apple CDN SDK (or an older archive) carries no Xcode resource
        # directory; fall back to the staged SDK's own Swift standard library.
        xcode_swift = sdk.get_child("usr").get_child("lib").get_child("swift")
    toolchain_usr = "{}/Toolchains/XcodeDefault.xctoolchain/usr".format(developer)
    _mirror(rctx, xcode_swift, toolchain_usr + "/lib/swift")
    rctx.execute(["mkdir", "-p", toolchain_usr + "/bin"])

    rctx.file(
        "BUILD.bazel",
        """filegroup(
    name = "all",
    srcs = glob(["Xcode.app/**"], exclude_directories = 1),
    visibility = ["//visibility:public"],
)

# The Swift runtime/back-deployment libraries and developer frameworks that
# link actions need staged into their sandboxes.
filegroup(
    name = "swift_linker_inputs",
    srcs = glob([
        "Xcode.app/Contents/Developer/Toolchains/XcodeDefault.xctoolchain/usr/lib/swift/**/*.tbd",
        "Xcode.app/Contents/Developer/Toolchains/XcodeDefault.xctoolchain/usr/lib/swift/**/*.a",
        "Xcode.app/Contents/Developer/Toolchains/XcodeDefault.xctoolchain/usr/lib/swift/**/*.dylib",
        "Xcode.app/Contents/Developer/Toolchains/XcodeDefault.xctoolchain/usr/lib/swift-6.2/**/*.a",
        "Xcode.app/Contents/Developer/Toolchains/XcodeDefault.xctoolchain/usr/lib/swift-6.2/**/*.dylib",
        "Xcode.app/Contents/Developer/Platforms/*.platform/Developer/usr/lib/**",
        "Xcode.app/Contents/Developer/Platforms/*.platform/Developer/Library/Frameworks/**",
    ], allow_empty = True),
    visibility = ["//visibility:public"],
)
""",
    )

xcode_stage = repository_rule(
    implementation = _xcode_stage_repo_impl,
    attrs = {
        "platform": attr.string(
            default = "MacOSX",
            doc = "The platform whose SDK is staged (MacOSX, iPhoneOS).",
        ),
        "swift_resource_sdk": attr.label(
            allow_single_file = True,
            doc = "SDK to take the Xcode Swift resource directory from; " +
                  "defaults to the staged SDK (the resource dir is shared).",
        ),
        "sdk": attr.label(
            allow_single_file = True,
            mandatory = True,
            doc = "The SDK sysroot to assemble the Xcode tree from.",
        ),
    },
    doc = "An Xcode-shaped developer tree from a pinned SDK archive.",
)
