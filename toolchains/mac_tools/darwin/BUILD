# Mac tools on a Mac host: the same toolchain so Xcode's tools are never used
# as a fallback (xctoolrunner has darwin binaries as well).
toolchain(
    name = "mac_tools",
    exec_compatible_with = ["@platforms//os:macos"],
    toolchain = "//toolchains:mac_tools",
    toolchain_type = "@rules_apple//apple/internal:mac_tools_toolchain_type",
    visibility = ["//visibility:public"],
)
