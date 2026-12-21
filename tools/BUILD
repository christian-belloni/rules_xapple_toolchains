load("@rules_python//python:py_binary.bzl", "py_binary")
load("@rules_python//python:py_library.bzl", "py_library")
load("@rules_shell//shell:sh_binary.bzl", "sh_binary")

# Uploads a packaged SDK archive to S3 and prints the environment that
# consumes it (see the README).
sh_binary(
    name = "sdk_upload",
    srcs = ["sdk_upload.sh"],
    data = ["@aws//:aws"],
    tags = ["manual"],
)

# Packages the iOS/macOS SDK archives and records the ibtool device table.
# Mac-only (drives xcrun):
#   bazel run //tools:package_sdks -- --device-table "$PWD/tools/ibtool_devices.json"
sh_binary(
    name = "package_sdks",
    srcs = ["package_sdks.sh"],
    data = [
        "ibtool_device_table.sh",
        "make_macos_sdk_tarball.sh",
        "//tools/crates/xctoolrunner:xctoolrunner",
    ],
    tags = ["manual"],
)

# Cargo workspace files consumed by rules_rs' `crate.from_cargo`.
exports_files([
    "Cargo.lock",
    "Cargo.toml",
    "ibtool_devices.json",
])

py_library(
    name = "codesigningtool_lib",
    srcs = ["codesigningtool.py"],
    imports = ["."],
)

py_binary(
    name = "codesigningtool",
    srcs = ["codesigningtool.py"],
    visibility = ["//visibility:public"],
)

py_library(
    name = "environment_plist_lib",
    srcs = ["environment_plist.py"],
    imports = ["."],
)

py_binary(
    name = "environment_plist",
    srcs = ["environment_plist.py"],
    visibility = ["//visibility:public"],
)

py_binary(
    name = "tool_check",
    srcs = ["tool_check.py"],
    visibility = ["//tests:__subpackages__"],
    deps = [
        ":codesigningtool_lib",
        ":environment_plist_lib",
    ],
)
