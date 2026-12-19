"""Apple Mac tools toolchain for a Linux execution platform.

Forwards the portable tools from rules_apple's own Mac tools toolchain and
overrides the tools that require Xcode with platform-independent
implementations.
"""

def _xapple_mac_tools_toolchain_impl(ctx):
    upstream = ctx.attr._upstream[platform_common.ToolchainInfo].mac_tools_info
    overrides = {
        "codesigningtool": ctx.attr.codesigningtool.files_to_run,
        "environment_plist_tool": ctx.attr.environment_plist_tool.files_to_run,
    }
    info = struct(**{
        field: overrides.get(field, getattr(upstream, field))
        for field in dir(upstream)
    })
    return [platform_common.ToolchainInfo(mac_tools_info = info)]

xapple_mac_tools_toolchain = rule(
    implementation = _xapple_mac_tools_toolchain_impl,
    attrs = {
        "_upstream": attr.label(
            default = Label("@rules_apple//apple/internal:mac_tools_toolchain"),
            cfg = "exec",
        ),
        "codesigningtool": attr.label(
            cfg = "exec",
            executable = True,
            default = Label("//tools:codesigningtool"),
        ),
        "environment_plist_tool": attr.label(
            cfg = "exec",
            executable = True,
            default = Label("//tools:environment_plist"),
        ),
    },
    doc = "Mac tools toolchain variant that can run on a Linux executor.",
)
