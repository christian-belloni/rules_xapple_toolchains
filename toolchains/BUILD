load(
    ":mac_tools.bzl",
    "xapple_mac_tools_toolchain",
)
load(
    ":test_toolchain.bzl",
    "xapple_test_toolchain",
)

xapple_mac_tools_toolchain(
    name = "mac_tools",
)

toolchain(
    name = "mac_tools_linux",
    exec_compatible_with = ["@platforms//os:linux"],
    toolchain = ":mac_tools",
    toolchain_type = "@rules_apple//apple/internal:mac_tools_toolchain_type",
    visibility = ["//visibility:public"],
)

# On a Mac the same toolchain is selected so the Xcode tools are never used
# as a fallback; xctoolrunner has darwin binaries as well.
toolchain(
    name = "mac_tools_darwin",
    exec_compatible_with = ["@platforms//os:macos"],
    toolchain = ":mac_tools",
    toolchain_type = "@rules_apple//apple/internal:mac_tools_toolchain_type",
    visibility = ["//visibility:public"],
)

xapple_test_toolchain(
    name = "test_toolchain",
)

toolchain(
    name = "linux_test_toolchain",
    exec_compatible_with = ["@platforms//os:linux"],
    toolchain = ":test_toolchain",
    toolchain_type = "@bazel_tools//tools/test:default_test_toolchain_type",
    visibility = ["//visibility:public"],
)
