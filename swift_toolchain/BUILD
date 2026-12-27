load("@bazel_skylib//rules:common_settings.bzl", "string_flag")
load("@rules_swift//swift:swift.bzl", "swift_library")
load("@rules_swift//swift/toolchains:swift_toolchain.bzl", "swift_toolchain")
load("@rules_swift//swift/toolchains:swift_tools.bzl", "swift_tools")
load("@rules_apple//apple:ios.bzl", "ios_application")
load("@rules_apple//apple:macos.bzl", "macos_application")
load(":vendored_toolchain.bzl", "xapple_swift_toolchain")

package(default_visibility = ["//visibility:public"])

# Empty `lib<Module>Macros.{so,dylib}` markers: swiftc registers each module as
# a macro plugin and delegates expansion to the OpenAppleMacros plugin server.
# Apple's own plugins come from the host Xcode; the server keeps every executor
# hermetic and uniform. Linux executors scan `.so` plugin files and macOS
# executors scan `.dylib`; the toolchain rule picks the matching directory.
genrule(
    name = "open_apple_macros_plugins_linux",
    outs = [
        "open_apple_macros_plugins_linux/libFoundationMacros.so",
        "open_apple_macros_plugins_linux/libFoundationModelsMacros.so",
        "open_apple_macros_plugins_linux/libPreviewsMacros.so",
        "open_apple_macros_plugins_linux/libSwiftDataMacros.so",
        "open_apple_macros_plugins_linux/libSwiftUIMacros.so",
    ],
    cmd = "touch $(OUTS)",
)

genrule(
    name = "open_apple_macros_plugins_macos",
    outs = [
        "open_apple_macros_plugins_macos/libFoundationMacros.dylib",
        "open_apple_macros_plugins_macos/libFoundationModelsMacros.dylib",
        "open_apple_macros_plugins_macos/libPreviewsMacros.dylib",
        "open_apple_macros_plugins_macos/libSwiftDataMacros.dylib",
        "open_apple_macros_plugins_macos/libSwiftUIMacros.dylib",
    ],
    cmd = "touch $(OUTS)",
)

filegroup(
    name = "open_apple_macros_plugins",
    srcs = [
        ":open_apple_macros_plugins_linux",
        ":open_apple_macros_plugins_macos",
    ],
)

# The Linux Swift compiler and everything it needs at action time. rules_swift
# derives the toolchain root from `swift_driver`, so no string path is needed.
swift_tools(
    name = "linux_swift_tools_ios",
    additional_inputs = [
        ":essentials",
    ],
    swift_autolink_extract = "@swift_linux_aarch64//:swift_autolink_extract",
    swift_driver = "@swift_linux_aarch64//:swiftc",
    swift_symbolgraph_extract = "@swift_linux_aarch64//:swift_symbolgraph_extract",
)

swift_tools(
    name = "linux_swift_tools_macos",
    additional_inputs = [
        ":essentials",
    ],
    swift_autolink_extract = "@swift_linux_aarch64//:swift_autolink_extract",
    swift_driver = "@swift_linux_aarch64//:swiftc",
    swift_symbolgraph_extract = "@swift_linux_aarch64//:swift_symbolgraph_extract",
)

# The same Linux compiler for x86_64 execution hosts.
swift_tools(
    name = "linux_swift_tools_ios_x86_64",
    additional_inputs = [
        ":essentials_x86_64",
    ],
    swift_autolink_extract = "@swift_linux_x86_64//:swift_autolink_extract",
    swift_driver = "@swift_linux_x86_64//:swiftc",
    swift_symbolgraph_extract = "@swift_linux_x86_64//:swift_symbolgraph_extract",
)

swift_tools(
    name = "linux_swift_tools_macos_x86_64",
    additional_inputs = [
        ":essentials_x86_64",
    ],
    swift_autolink_extract = "@swift_linux_x86_64//:swift_autolink_extract",
    swift_driver = "@swift_linux_x86_64//:swiftc",
    swift_symbolgraph_extract = "@swift_linux_x86_64//:swift_symbolgraph_extract",
)

filegroup(
    name = "essentials_x86_64",
    srcs = ["@swift_linux_x86_64//:essentials"],
)

# The same toolchain staged from Xcode (or a packaged Darwin archive), for
# Mac-host builds.
swift_tools(
    name = "darwin_swift_tools",
    additional_inputs = [":essentials_darwin"],
    swift_autolink_extract = "@swift_darwin_aarch64//:swift_autolink_extract",
    swift_driver = "@swift_darwin_aarch64//:swiftc",
    swift_symbolgraph_extract = "@swift_darwin_aarch64//:swift_symbolgraph_extract",
)

filegroup(
    name = "essentials_darwin",
    srcs = ["@swift_darwin_aarch64//:essentials"],
)

filegroup(
    name = "swiftc",
    srcs = ["@swift_linux_aarch64//:swiftc"],
)

filegroup(
    name = "essentials",
    srcs = ["@swift_linux_aarch64//:essentials"],
)

genrule(
    name = "swiftc_version",
    srcs = [":essentials"],
    tools = [":swiftc"],
    outs = ["swiftc_version.txt"],
    cmd = """
        $(location :swiftc) --version > $@ 2>&1 || true
    """,
    tags = ["manual"],
)

genrule(
    name = "hello_ios_object",
    srcs = [
        "hello.swift",
        ":essentials",
        "@ios_sdk//sysroot",
    ],
    tools = [":swiftc"],
    outs = ["hello.o"],
    cmd = """
        sdk=$(location @ios_sdk//sysroot)
        $(location :swiftc) \
            -target arm64-apple-ios18.0 \
            -sdk "$$sdk" \
            -parse-as-library -emit-object \
            $(location hello.swift) -o $@
    """,
    tags = ["manual"],
)

swift_toolchain(
    name = "ios_swift_toolchain",
    arch = "aarch64",
    resource_dir = "lib/swift/xcode",
    linker_inputs = ["@swift_linux_aarch64//:ios_runtime"],
    minimum_os_version = "18.0",
    os = "ios",
    parsed_version = "6.4.2",
    swift_tools = ":linux_swift_tools_ios",
    version_file = "@swift_sdk_version//:version.txt",
)

toolchain(
    name = "ios_swift",
    exec_compatible_with = [
        "@platforms//os:linux",
        "@platforms//cpu:aarch64",
    ],
    target_compatible_with = ["@platforms//os:ios"],
    toolchain = ":ios_swift_toolchain",
    toolchain_type = "@rules_swift//toolchains:toolchain_type",
)

swift_toolchain(
    name = "macos_swift_toolchain",
    arch = "aarch64",
    resource_dir = "lib/swift/xcode",
    linker_inputs = ["@swift_linux_aarch64//:macos_runtime"],
    minimum_os_version = "14.0",
    os = "macos",
    parsed_version = "6.4.2",
    swift_tools = ":linux_swift_tools_macos",
    version_file = "@swift_sdk_version//:version.txt",
)

toolchain(
    name = "macos_swift",
    exec_compatible_with = [
        "@platforms//os:linux",
        "@platforms//cpu:aarch64",
    ],
    target_compatible_with = ["@platforms//os:macos"],
    toolchain = ":macos_swift_toolchain",
    toolchain_type = "@rules_swift//toolchains:toolchain_type",
)

# x86_64 Linux hosts: the same targets with the x86_64 Swift compiler.
swift_toolchain(
    name = "ios_swift_toolchain_x86_64",
    arch = "aarch64",
    resource_dir = "lib/swift/xcode",
    linker_inputs = ["@swift_linux_x86_64//:ios_runtime"],
    minimum_os_version = "18.0",
    os = "ios",
    parsed_version = "6.4.2",
    swift_tools = ":linux_swift_tools_ios_x86_64",
    version_file = "@swift_sdk_version//:version.txt",
)

toolchain(
    name = "ios_swift_x86_64",
    exec_compatible_with = [
        "@platforms//os:linux",
        "@platforms//cpu:x86_64",
    ],
    target_compatible_with = ["@platforms//os:ios"],
    toolchain = ":ios_swift_toolchain_x86_64",
    toolchain_type = "@rules_swift//toolchains:toolchain_type",
)

swift_toolchain(
    name = "macos_swift_toolchain_x86_64",
    arch = "aarch64",
    resource_dir = "lib/swift/xcode",
    linker_inputs = ["@swift_linux_x86_64//:macos_runtime"],
    minimum_os_version = "14.0",
    os = "macos",
    parsed_version = "6.4.2",
    swift_tools = ":linux_swift_tools_macos_x86_64",
    version_file = "@swift_sdk_version//:version.txt",
)

toolchain(
    name = "macos_swift_x86_64",
    exec_compatible_with = [
        "@platforms//os:linux",
        "@platforms//cpu:x86_64",
    ],
    target_compatible_with = ["@platforms//os:macos"],
    toolchain = ":macos_swift_toolchain_x86_64",
    toolchain_type = "@rules_swift//toolchains:toolchain_type",
)

# Mac-host variants: same targets, the Darwin compiler backed by the staged
# Xcode tree. The vendored rule wires the clean-room macro plugin server
# (SwiftUI's @State and friends), which rules_swift's swift_toolchain does not.
toolchain(
    name = "ios_swift_darwin",
    exec_compatible_with = [
        "@platforms//os:macos",
        "@platforms//cpu:aarch64",
    ],
    target_compatible_with = ["@platforms//os:ios"],
    toolchain = ":ios_swift_toolchain_vendored",
    toolchain_type = "@rules_swift//toolchains:toolchain_type",
)

toolchain(
    name = "macos_swift_darwin",
    exec_compatible_with = [
        "@platforms//os:macos",
        "@platforms//cpu:aarch64",
    ],
    target_compatible_with = ["@platforms//os:macos"],
    toolchain = ":macos_swift_toolchain_vendored",
    toolchain_type = "@rules_swift//toolchains:toolchain_type",
)

swift_library(
    name = "hello_swift",
    srcs = ["hello.swift"],
)

# A Swift iOS application: the first end-to-end compile + link of Swift code
# for an Apple target from a Linux executor.
swift_library(
    name = "hello_app_lib",
    srcs = ["hello_app.swift"],
)

ios_application(
    name = "HelloSwiftIOS",
    bundle_id = "com.example.helloios",
    families = ["iphone"],
    infoplists = ["Info.plist"],
    minimum_os_version = "26.0",
    provisioning_profile = "Dummy.mobileprovision",
    deps = [":hello_app_lib"],
)

macos_application(
    name = "HelloSwiftMac",
    bundle_id = "com.example.helloswiftmac",
    exec_properties = {"mutates_inputs": "1"},
    infoplists = ["Info.plist"],
    minimum_os_version = "26.0",
    deps = [":hello_app_lib"],
)


# Vendored rules_applecross toolchain rule backed by the hermetic
# xcode_stage repository.
xapple_swift_toolchain(
    name = "macos_swift_toolchain_vendored",
    macro_plugin_markers = [":open_apple_macros_plugins"],
    macro_plugin_server = ":open_apple_macros_server",
    cpu = "darwin_arm64",
    exec_cpu = "aarch64",
    exec_os = "macos",
    stage_repo = "@xcode_stage_macos",
    swift_files = "@swift_darwin_aarch64//:essentials",
    swift_tools = ":darwin_swift_tools",
    target_os = "macos",
)

xapple_swift_toolchain(
    name = "macos_swift_toolchain_vendored_linux",
    macro_plugin_markers = [":open_apple_macros_plugins"],
    macro_plugin_server = ":open_apple_macros_server",
    cpu = "darwin_arm64",
    exec_cpu = "x86_64",
    exec_os = "linux",
    stage_repo = "@xcode_stage_macos",
    swift_tools = ":linux_swift_tools_macos_x86_64",
    target_os = "macos",
)

xapple_swift_toolchain(
    name = "ios_swift_toolchain_vendored",
    macro_plugin_markers = [":open_apple_macros_plugins"],
    macro_plugin_server = ":open_apple_macros_server",
    cpu = "ios_arm64",
    exec_cpu = "aarch64",
    exec_os = "macos",
    stage_repo = "@xcode_stage_ios",
    swift_files = "@swift_darwin_aarch64//:essentials",
    swift_tools = ":darwin_swift_tools",
    target_os = "ios",
)

xapple_swift_toolchain(
    name = "macos_swift_toolchain_vendored_linux_aarch64",
    macro_plugin_markers = [":open_apple_macros_plugins"],
    macro_plugin_server = ":open_apple_macros_server",
    cpu = "darwin_arm64",
    exec_cpu = "aarch64",
    exec_os = "linux",
    stage_repo = "@xcode_stage_macos",
    swift_tools = ":linux_swift_tools_macos",
    target_os = "macos",
)

xapple_swift_toolchain(
    name = "ios_swift_toolchain_vendored_linux_aarch64",
    macro_plugin_markers = [":open_apple_macros_plugins"],
    macro_plugin_server = ":open_apple_macros_server",
    cpu = "ios_arm64",
    exec_cpu = "aarch64",
    exec_os = "linux",
    stage_repo = "@xcode_stage_ios",
    swift_tools = ":linux_swift_tools_ios",
    target_os = "ios",
)

xapple_swift_toolchain(
    name = "ios_swift_toolchain_vendored_linux",
    macro_plugin_markers = [":open_apple_macros_plugins"],
    macro_plugin_server = ":open_apple_macros_server",
    cpu = "ios_arm64",
    exec_cpu = "x86_64",
    exec_os = "linux",
    stage_repo = "@xcode_stage_ios",
    swift_tools = ":linux_swift_tools_ios_x86_64",
    target_os = "ios",
)

# Selects whether the macro plugin server is the prebuilt release or built
# from source (xtool-org/OpenAppleMacros v1.5.0 + our patch).
string_flag(
    name = "open_apple_macros_backend",
    build_setting_default = "prebuilt",
    values = [
        "prebuilt",
        "source",
    ],
)

config_setting(
    name = "open_apple_macros_from_source",
    flag_values = {
        ":open_apple_macros_backend": "source",
    },
)

alias(
    name = "open_apple_macros_server",
    actual = select({
        ":open_apple_macros_from_source": "@open_apple_macros_src//:OpenAppleMacrosServer",
        "//conditions:default": "@open_apple_macros//:OpenAppleMacrosServer",
    }),
    visibility = ["//visibility:public"],
)

# Host Swift toolchains used only to compile OpenAppleMacrosServer from source.
# They are restricted to the custom host execution platforms below, so they do
# not compete with the Apple target toolchains for normal builds.
constraint_setting(name = "open_apple_macros_host")

constraint_value(
    name = "open_apple_macros_source_build",
    constraint_setting = ":open_apple_macros_host",
)

[
    platform(
        name = "host_platform_" + suffix,
        constraint_values = constraints + [":open_apple_macros_source_build"],
    )
    for suffix, constraints in [
        ("linux_aarch64", ["@platforms//os:linux", "@platforms//cpu:aarch64"]),
        ("linux_x86_64", ["@platforms//os:linux", "@platforms//cpu:x86_64"]),
        ("macos_aarch64", ["@platforms//os:macos", "@platforms//cpu:aarch64"]),
    ]
]

swift_toolchain(
    name = "host_swift_linux_aarch64_toolchain",
    arch = "aarch64",
    os = "linux",
    parsed_version = "6.4.2",
    swift_tools = ":linux_swift_tools_ios",
    version_file = "@swift_sdk_version//:version.txt",
)

toolchain(
    name = "host_swift_linux_aarch64",
    exec_compatible_with = [
        "@platforms//os:linux",
        "@platforms//cpu:aarch64",
    ],
    target_compatible_with = [
        "@platforms//os:linux",
        "@platforms//cpu:aarch64",
        ":open_apple_macros_source_build",
    ],
    toolchain = ":host_swift_linux_aarch64_toolchain",
    toolchain_type = "@rules_swift//toolchains:toolchain_type",
)

swift_toolchain(
    name = "host_swift_linux_x86_64_toolchain",
    arch = "x86_64",
    os = "linux",
    parsed_version = "6.4.2",
    swift_tools = ":linux_swift_tools_ios_x86_64",
    version_file = "@swift_sdk_version//:version.txt",
)

toolchain(
    name = "host_swift_linux_x86_64",
    exec_compatible_with = [
        "@platforms//os:linux",
        "@platforms//cpu:x86_64",
    ],
    target_compatible_with = [
        "@platforms//os:linux",
        "@platforms//cpu:x86_64",
        ":open_apple_macros_source_build",
    ],
    toolchain = ":host_swift_linux_x86_64_toolchain",
    toolchain_type = "@rules_swift//toolchains:toolchain_type",
)

swift_toolchain(
    name = "host_swift_macos_aarch64_toolchain",
    arch = "aarch64",
    minimum_os_version = "14.0",
    os = "macos",
    parsed_version = "6.4.2",
    swift_tools = ":darwin_swift_tools",
    version_file = "@swift_sdk_version//:version.txt",
)

toolchain(
    name = "host_swift_macos_aarch64",
    exec_compatible_with = [
        "@platforms//os:macos",
        "@platforms//cpu:aarch64",
    ],
    target_compatible_with = [
        "@platforms//os:macos",
        "@platforms//cpu:aarch64",
        ":open_apple_macros_source_build",
    ],
    toolchain = ":host_swift_macos_aarch64_toolchain",
    toolchain_type = "@rules_swift//toolchains:toolchain_type",
)
