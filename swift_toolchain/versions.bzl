"""swift.org releases used by the Swift toolchains, keyed by version.

The version is read from the configured SDK's Swift interfaces
(`swift_sdk_version`), so the compiler always matches the SDK that was
packaged. Add an entry when moving to a new Xcode/SDK.
"""

_SWIFT_RELEASES = {
    "6.4.4": {
        "linux_aarch64": struct(
            sha256 = "7c3c966b31d94e26f526cf47d930b2915f7c1019e1090a84051b02eae689c211",
            strip_prefix = "swift-6.4.4-RELEASE-ubuntu24.04-aarch64",
            url = "https://download.swift.org/swift-6.4.4-release/ubuntu2404-aarch64/swift-6.4.4-RELEASE/swift-6.4.4-RELEASE-ubuntu24.04-aarch64.tar.gz",
        ),
        "linux_x86_64": struct(
            sha256 = "d43c5cd756284117b617ffc7a2bfa262073c2777eb13c26ef5f2fc68b6e28ef6",
            strip_prefix = "swift-6.4.4-RELEASE-ubuntu24.04",
            url = "https://download.swift.org/swift-6.4.4-release/ubuntu2404/swift-6.4.4-RELEASE/swift-6.4.4-RELEASE-ubuntu24.04.tar.gz",
        ),
        "macos": struct(
            sha256 = "8ecb914aee986ea04776d845a1c9409293ff125e212945763bb6890756c005e1",
            strip_prefix = "",
            url = "https://download.swift.org/swift-6.4.4-release/xcode/swift-6.4.4-RELEASE/swift-6.4.4-RELEASE-osx.pkg",
        ),
    },
    "6.3.2": {
        "linux_aarch64": struct(
            sha256 = "34ef6e0b78bc264321c701b20de452a8a0740f493e1849eab18c7b6a91a57e50",
            strip_prefix = "swift-6.3.2-RELEASE-ubuntu24.04-aarch64",
            url = "https://download.swift.org/swift-6.3.2-release/ubuntu2404-aarch64/swift-6.3.2-RELEASE/swift-6.3.2-RELEASE-ubuntu24.04-aarch64.tar.gz",
        ),
        "linux_x86_64": struct(
            sha256 = "827b2e935b52425068729d277148f286b37886231299d71f9136bcffd7084339",
            strip_prefix = "swift-6.3.2-RELEASE-ubuntu24.04",
            url = "https://download.swift.org/swift-6.3.2-release/ubuntu2404/swift-6.3.2-RELEASE/swift-6.3.2-RELEASE-ubuntu24.04.tar.gz",
        ),
        "macos": struct(
            sha256 = "3dd8da736318b6f0a5d7c01b039dd8511f7994cababf9b10534dce1b19ccdca7",
            strip_prefix = "",
            url = "https://download.swift.org/swift-6.3.2-release/xcode/swift-6.3.2-RELEASE/swift-6.3.2-RELEASE-osx.pkg",
        ),
    },
    "6.4.2": {
        "linux_aarch64": struct(
            sha256 = "307772afcc0b9501faa4797eb4197076facf5768593a0d8d2b83615c95b0040e",
            strip_prefix = "swift-6.4.2-RELEASE-ubuntu24.04-aarch64",
            url = "https://download.swift.org/swift-6.4.2-release/ubuntu2404-aarch64/swift-6.4.2-RELEASE/swift-6.4.2-RELEASE-ubuntu24.04-aarch64.tar.gz",
        ),
        "linux_x86_64": struct(
            sha256 = "2e9ebec040ad459dd89a6d093a02d8314939135104850fae4d5c0f174fb3ba8c",
            strip_prefix = "swift-6.4.2-RELEASE-ubuntu24.04",
            url = "https://download.swift.org/swift-6.4.2-release/ubuntu2404/swift-6.4.2-RELEASE/swift-6.4.2-RELEASE-ubuntu24.04.tar.gz",
        ),
        "macos": struct(
            sha256 = "0a7d8489900d21dbf5f0187cb570e646a4c0226d0ddef2cbde8c7f54dfe79736",
            strip_prefix = "",
            url = "https://download.swift.org/swift-6.4.2-release/xcode/swift-6.4.2-RELEASE/swift-6.4.2-RELEASE-osx.pkg",
        ),
    },
}

def release_for(version, platform):
    """Returns the swift.org release ({url, sha256, strip_prefix}) to use."""
    releases = _SWIFT_RELEASES.get(version)
    if not releases:
        fail(
            "the SDK was built with Swift {}, which is not in SWIFT_RELEASES " +
            "(known: {}). Add its swift.org URLs and sha256s to " +
            "swift_toolchain/versions.bzl." % (
                version,
                ", ".join(sorted(_SWIFT_RELEASES)),
            ),
        )
    if platform not in releases:
        fail(
            "no Swift {} toolchain for {} (have: {}). Add it to " +
            "swift_toolchain/versions.bzl." % (
                version,
                platform,
                ", ".join(sorted(releases)),
            ),
        )
    return releases[platform]

def host_platform(rctx):
    """Returns the release platform key for the host running a repository rule."""
    arch = rctx.os.arch
    if arch in ("arm64", "aarch64"):
        arch = "aarch64"
    elif arch in ("amd64", "x86_64", "x64"):
        arch = "x86_64"
    if rctx.os.name.startswith("mac os"):
        return "macos"
    if rctx.os.name.startswith("linux"):
        return "linux_" + arch
    fail("unsupported Swift toolchain host: {} {}".format(rctx.os.name, rctx.os.arch))
