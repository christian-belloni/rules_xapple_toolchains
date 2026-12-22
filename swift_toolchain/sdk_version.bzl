"""Reads the Swift compiler version that built an SDK.

The `.swiftinterface` files of the SDK's Swift modules start with

    // swift-compiler-version: Apple Swift version 6.4.2 effective-5.10 (...)

The version selects the matching swift.org toolchain (see versions.bzl), so
the compiler and the SDK's modules come from the same release.
"""

def _version_from_interface(rctx, path):
    for line in rctx.read(path).splitlines():
        if line.startswith("// swift-compiler-version:"):
            marker = "Apple Swift version "
            index = line.find(marker)
            if index == -1:
                fail("cannot parse {}".format(line))
            return line[index + len(marker):].strip().split(" ")[0]
    return None

def _swift_sdk_version_repo_impl(rctx):
    sdk = rctx.path(rctx.attr.sdk)
    # The exported directory target can resolve one level below the sysroot.
    for _ in range(8):
        if sdk.exists and sdk.get_child("usr").exists:
            break
        sdk = sdk.dirname
    if not (sdk.exists and sdk.get_child("usr").exists):
        fail("not an SDK sysroot: {}".format(rctx.attr.sdk))

    module_dir = sdk.get_child("usr/lib/swift/Swift.swiftmodule")
    if not module_dir.exists:
        fail("no Swift.swiftmodule in {}".format(sdk))

    versions = {}
    for entry in module_dir.readdir():
        name = entry if type(entry) == "string" else entry.basename
        if not name.endswith(".swiftinterface"):
            continue
        version = _version_from_interface(rctx, module_dir.get_child(name))
        if version:
            versions[version] = True
    if not versions:
        fail("no swift-compiler-version found in {}".format(module_dir))
    if len(versions) > 1:
        fail("the SDK mixes Swift versions: {}".format(", ".join(sorted(versions))))

    rctx.file("version.txt", list(versions)[0] + "\n")
    rctx.file("BUILD.bazel", 'exports_files(["version.txt"])\n')

swift_sdk_version = repository_rule(
    implementation = _swift_sdk_version_repo_impl,
    attrs = {
        "sdk": attr.label(
            allow_single_file = True,
            mandatory = True,
            doc = "The SDK sysroot (e.g. @macos_sdk//sysroot).",
        ),
    },
    doc = "The Swift compiler version recorded in an SDK's Swift interfaces.",
)
