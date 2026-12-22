# No-op default test runner toolchain: the default one derives its
# constraints from the target platform, which would force a macOS execution
# platform when targeting Apple platforms.
toolchain(
    name = "test",
    exec_compatible_with = ["@platforms//os:linux"],
    toolchain = "//toolchains:test_toolchain",
    toolchain_type = "@bazel_tools//tools/test:default_test_toolchain_type",
    visibility = ["//visibility:public"],
)

toolchain(
    name = "test_darwin",
    exec_compatible_with = ["@platforms//os:macos"],
    toolchain = "//toolchains:test_toolchain",
    toolchain_type = "@bazel_tools//tools/test:default_test_toolchain_type",
    visibility = ["//visibility:public"],
)
