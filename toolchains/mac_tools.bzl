"""Apple Mac tools toolchain for a Linux execution platform.

Forwards the portable tools from rules_apple's own Mac tools toolchain and
overrides the tools that require Xcode with platform-independent
implementations. Xcode-only binaries that have LLVM equivalents (lipo, strip,
install_name_tool, otool, bitcode_strip, dsymutil) are exposed from the
execution platform's hermetic LLVM toolchain.
"""

load("@rules_cc//cc:find_cc_toolchain.bzl", "find_cc_toolchain", "use_cc_toolchain")

# Field name in the Mac tools info struct -> LLVM tool binary name.
_LLVM_TOOLS = {
    "llvm_bitcode_strip": "llvm-bitcode-strip",
    "llvm_dsymutil": "dsymutil",
    "llvm_install_name_tool": "llvm-install-name-tool",
    "llvm_lipo": "llvm-lipo",
    "llvm_otool": "llvm-otool",
    "llvm_strip": "llvm-strip",
}

def _llvm_tools(ctx):
    """Returns the LLVM replacements available in the exec cc toolchain."""
    cc_toolchain = find_cc_toolchain(ctx)
    by_basename = {name: field for field, name in _LLVM_TOOLS.items()}
    tools = {}
    for file in cc_toolchain.all_files.to_list():
        field = by_basename.get(file.basename)
        if field and field not in tools:
            tools[field] = file
    return tools

def _xapple_mac_tools_toolchain_impl(ctx):
    upstream = ctx.attr._upstream[platform_common.ToolchainInfo].mac_tools_info
    overrides = {
        "codesigningtool": ctx.attr.codesigningtool.files_to_run,
        "environment_plist_tool": ctx.attr.environment_plist_tool.files_to_run,
        "provisioning_profile_tool": ctx.attr.provisioning_profile_tool.files_to_run,
        # xctoolrunner dispatches the Xcode tools: it accepts the "actool"
        # and "ibtool" subcommands and [ABSOLUTE] path prefixes, and reports
        # other Xcode tools as unavailable until they are implemented.
        "xctoolrunner": ctx.attr.xctoolrunner.files_to_run,
    }
    fields = {
        field: overrides.get(field, getattr(upstream, field))
        for field in dir(upstream)
    }
    fields.update(_llvm_tools(ctx))
    # Not an upstream field: the ibtool actions read it through this toolchain.
    fields["ibtool_device_table"] = ctx.file.ibtool_device_table
    # Not an upstream field: compile_plist uses it instead of host plutil.
    fields["plist_compiler"] = ctx.attr.plist_compiler.files_to_run
    return [platform_common.ToolchainInfo(mac_tools_info = struct(**fields))]

xapple_mac_tools_toolchain = rule(
    implementation = _xapple_mac_tools_toolchain_impl,
    attrs = {
        "_upstream": attr.label(
            default = Label("@rules_apple//apple/internal:mac_tools_toolchain"),
            cfg = "exec",
        ),
        "xctoolrunner": attr.label(
            cfg = "exec",
            executable = True,
            default = Label("@xapple_tools//:xctoolrunner"),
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
        "provisioning_profile_tool": attr.label(
            cfg = "exec",
            executable = True,
            default = Label("//tools:provisioning_profile_tool"),
        ),
        "ibtool_device_table": attr.label(
            allow_single_file = True,
            default = Label("@ibtool_device_table//:ibtool_devices.json"),
        ),
        "plist_compiler": attr.label(
            cfg = "exec",
            executable = True,
            default = Label("//tools:plist_compiler"),
        ),
    },
    doc = "Mac tools toolchain variant that can run on a Linux executor.",
    toolchains = use_cc_toolchain(),
)
