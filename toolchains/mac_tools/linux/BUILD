# Mac tools on a Linux executor (remote execution).
toolchain(
    name = "mac_tools",
    exec_compatible_with = ["@platforms//os:linux"],
    toolchain = "//toolchains:mac_tools",
    toolchain_type = "@rules_apple//apple/internal:mac_tools_toolchain_type",
    visibility = ["//visibility:public"],
)
