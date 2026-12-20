"""Linux Swift toolchain with the iPhoneOS standard library staged in.

rules_swift derives the compiler resource directory from the Swift driver
(`<root>/usr/lib/swift`). The Linux toolchain only ships `host` and `linux`
there, so a Darwin target cannot find its standard library. This rule
downloads the Linux toolchain and extracts `iPhoneOS.sdk/usr/lib/swift` from
the SDK archive into `usr/lib/swift/iphoneos`, which is where the frontend
looks for an iOS target.
"""

def _swift_toolchain_repo_impl(rctx):
    rctx.download_and_extract(
        url = rctx.attr.urls[0],
        sha256 = rctx.attr.sha256,
        strip_prefix = rctx.attr.strip_prefix,
    )
    rctx.symlink(rctx.attr.build_file, "BUILD.bazel")

    sdk_url = rctx.os.environ.get("XAPPLE_IPHONEOS_SDK_URL", "")
    sdk_sha256 = rctx.os.environ.get("XAPPLE_IPHONEOS_SDK_SHA256", "")
    if not sdk_url or not sdk_sha256:
        # Keep the repository usable for Linux-only builds.
        return

    rctx.download(
        url = sdk_url,
        sha256 = sdk_sha256,
        output = "iPhoneOS.sdk.tar.gz",
    )
    rctx.execute(["mkdir", "-p", "usr/lib/swift/iphoneos"])
    result = rctx.execute([
        "tar",
        "-xzf",
        "iPhoneOS.sdk.tar.gz",
        "-C",
        "usr/lib/swift/iphoneos",
        # iPhoneOS.sdk/usr/lib/swift/<rest> -> <rest>
        "--strip-components=4",
        "iPhoneOS.sdk/usr/lib/swift",
    ])
    if result.return_code != 0:
        fail("extracting the iPhoneOS Swift stdlib failed: %s" % result.stderr)
    # rules_swift refers to the platform as "ios"; the compiler may use
    # "iphoneos". Expose both names.
    rctx.symlink("iphoneos", "usr/lib/swift/ios")
    rctx.execute(["rm", "-f", "iPhoneOS.sdk.tar.gz"])

swift_toolchain_repo = repository_rule(
    implementation = _swift_toolchain_repo_impl,
    attrs = {
        "build_file": attr.label(allow_single_file = True, mandatory = True),
        "sha256": attr.string(mandatory = True),
        "strip_prefix": attr.string(mandatory = True),
        "urls": attr.string_list(mandatory = True),
    },
    doc = "Downloads the Linux Swift toolchain and stages the iPhoneOS stdlib.",
)
