"""An SDK view for the Swift toolchains.

Mirrors an SDK repository's sysroot, optionally hiding `SDKSettings.json`:
Darwin's module maps need the file, but the Linux Swift compiler cannot
resolve `SwiftShims` when the driver knows the SDK version. The Swift
toolchains select the view through their `sdkroot_label` attribute.
"""

def _sdk_view_repo_impl(rctx):
    sdk = rctx.path(rctx.attr.sdk)
    # The exported SDK directory target can resolve one level below the actual
    # sysroot; walk up to the directory that contains usr/.
    for _ in range(8):
        if sdk.exists and sdk.get_child("usr").exists:
            break
        sdk = sdk.dirname
    if not (sdk.exists and sdk.get_child("usr").exists):
        fail("could not find the SDK root for {} (started at {})".format(
            rctx.attr.sdk,
            rctx.path(rctx.attr.sdk),
        ))

    rctx.execute(["mkdir", "-p", "sysroot"])
    for entry in sdk.readdir():
        name = entry if type(entry) == "string" else entry.basename
        if name == "SDKSettings.json" and not rctx.attr.include_sdksettings:
            continue
        # Hardlink (fall back to copy) so the view is a real tree: directory
        # symlinks would not be materialized into action sandboxes.
        result = rctx.execute([
            "bash",
            "-c",
            "cp -a -l '{src}' 'sysroot/{name}' || cp -a '{src}' 'sysroot/{name}'".format(
                src = sdk.get_child(name),
                name = name,
            ),
        ])
        if result.return_code != 0:
            fail("mirroring {} failed: {}".format(name, result.stderr))

    rctx.file("BUILD.bazel", 'exports_files(["sysroot"])\n')

sdk_view = repository_rule(
    implementation = _sdk_view_repo_impl,
    attrs = {
        "include_sdksettings": attr.bool(
            default = True,
            doc = "Whether the view exposes SDKSettings.json.",
        ),
        "sdk": attr.label(
            allow_single_file = True,
            mandatory = True,
            doc = "The SDK sysroot directory to mirror (e.g. @ios_sdk//sysroot).",
        ),
    },
    doc = "A filtered view of an SDK sysroot.",
)
