"""Provides the ibtool device canvas table for the xctoolrunner toolchain.

The table ships inside the packaged iPhoneOS SDK
(`usr/share/xapple/ibtool_devices.json`, written by `//tools:package_sdks`).
When that SDK archive is configured, the table is extracted from it; otherwise
the checked-in default table is used so macOS-only builds keep working.
"""

def _device_table_repo_impl(rctx):
    url = rctx.os.environ.get("XAPPLE_IPHONEOS_SDK_URL", "")
    sha256 = rctx.os.environ.get("XAPPLE_IPHONEOS_SDK_SHA256", "")
    table = None
    if url and sha256:
        rctx.download(url = url, sha256 = sha256, output = "sdk.tar.gz")
        result = rctx.execute([
            "tar",
            "-xzf",
            "sdk.tar.gz",
            "-O",
            "*/usr/share/xapple/ibtool_devices.json",
        ])
        rctx.delete("sdk.tar.gz")
        if result.return_code == 0 and result.stdout.strip():
            table = result.stdout
    if table == None:
        table = rctx.read(rctx.attr.default_table)
    rctx.file("ibtool_devices.json", table)
    rctx.file(
        "BUILD.bazel",
        'exports_files(["ibtool_devices.json"])\n',
    )

device_table_repo = repository_rule(
    implementation = _device_table_repo_impl,
    attrs = {
        "default_table": attr.label(
            allow_single_file = True,
            mandatory = True,
        ),
    },
    environ = [
        "XAPPLE_IPHONEOS_SDK_SHA256",
        "XAPPLE_IPHONEOS_SDK_URL",
    ],
    local = True,
    doc = "The ibtool device canvas table, read from the iPhoneOS SDK when configured.",
)
