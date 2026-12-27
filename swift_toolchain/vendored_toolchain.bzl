"""Instances of the vendored rules_applecross Swift toolchain rule."""

load(":swift_toolchain_rule.bzl", "swift_toolchain")

def xapple_swift_toolchain(
        name,
        cpu,
        stage_repo,
        swift_tools,
        exec_cpu,
        exec_os,
        target_os,
        macro_plugin_server = None,
        macro_plugin_markers = [],
        swift_files = None):
    """Declares a Swift toolchain backed by an xcode_stage repository.

    Args:
      name: The toolchain name.
      cpu: Platform-prefixed Apple CPU, e.g. "darwin_arm64".
      stage_repo: The xcode_stage repository label (e.g. "@xcode_stage_macos").
      swift_tools: The SwiftToolsInfo target.
      exec_cpu: The execution platform CPU.
      exec_os: The execution platform OS.
      target_os: The target platform OS.
      macro_plugin_server: Clean-room macro plugin server for the execution
        platform (e.g. OpenAppleMacrosServer). Required for macOS executors.
      macro_plugin_markers: Empty lib<Module>Macros.{so,dylib} files
        registering the modules the server implements.
      swift_files: Files of the Swift distribution `swift_tools` uses (for
        swift-synthesize-interface). Defaults to `//swift_toolchain:swiftc`.
    """
    extra = {}
    if macro_plugin_server:
        extra = {
            "macro_plugin_markers": macro_plugin_markers,
            "macro_plugin_server": macro_plugin_server,
        }
    swift_toolchain(
        name = name,
        cpu = cpu,
        # The toolchain reads Xcode.app relative to the execution root, so
        # the prefix is the staged repository's canonical path.
        toolchain_path_prefix = "external/{}/".format(
            Label(stage_repo + "//:BUILD.bazel").workspace_name,
        ),
        toolchain_files = stage_repo + "//:all",
        swift_files = swift_files or "//swift_toolchain:swiftc",
        swift_linker_inputs = stage_repo + "//:swift_linker_inputs",
        swift_tools = swift_tools,
        default_unsupported_features = ["swift._supports_const_gather_protocols_list"],
        exec_os = exec_os,
        **extra
    )

    native.toolchain(
        name = name + "_toolchain",
        exec_compatible_with = [
            "@platforms//os:" + exec_os,
            "@platforms//cpu:" + exec_cpu,
        ],
        target_compatible_with = ["@platforms//os:" + target_os],
        toolchain = ":" + name,
        toolchain_type = "@rules_swift//toolchains:toolchain_type",
    )
