load("@bazel_skylib//rules:common_settings.bzl", "string_flag")
load("@rules_python//python:py_binary.bzl", "py_binary")
load("@rules_python//python:py_library.bzl", "py_library")
load("@rules_shell//shell:sh_binary.bzl", "sh_binary")
load(":codesigningtool.bzl", "codesigningtool")
load(":sdk_config.bzl", "sdk_config")

# S3 settings for sdk_upload, configurable from .bazelrc:
#   build --//tools:s3_bucket=s3://my-bucket/sdks
string_flag(
    name = "s3_bucket",
    build_setting_default = "",
)

string_flag(
    name = "s3_endpoint",
    build_setting_default = "",
)

string_flag(
    name = "aws_profile",
    build_setting_default = "",
)

# The hermetic AWS CLI uses its bundled CA store, not the macOS keychain:
# point this at a PEM bundle when the endpoint's CA is only trusted by the OS.
string_flag(
    name = "ca_bundle",
    build_setting_default = "",
)

sdk_config(
    name = "sdk_config",
    bucket = ":s3_bucket",
    ca_bundle = ":ca_bundle",
    endpoint = ":s3_endpoint",
    profile = ":aws_profile",
)

# Uploads a packaged SDK archive to S3 and prints the environment that
# consumes it (see the README).
sh_binary(
    name = "sdk_upload",
    srcs = ["sdk_upload.sh"],
    data = [
        ":sdk_config",
        "make_macos_sdk_tarball.sh",
        "@aws//:aws",
    ],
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
    "codesigningtool_template.sh",
    "ibtool_devices.json",
])

py_library(
    name = "codesigningtool_lib",
    srcs = ["codesigningtool.py"],
    imports = ["."],
)

# Adapter for rules_apple's codesigning tool, backed by the portable
# rules_apple_codesign (rcodesign) toolchain on every host. The no-op below
# stays for comparison.
codesigningtool(
    name = "codesigningtool",
    visibility = ["//visibility:public"],
)

py_binary(
    name = "codesigningtool_noop",
    srcs = ["codesigningtool.py"],
    legacy_create_init = 0,
    main = "codesigningtool.py",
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
    legacy_create_init = 0,
    visibility = ["//visibility:public"],
)

py_library(
    name = "plist_compiler_lib",
    srcs = ["plist_compiler.py"],
    imports = ["."],
)

py_binary(
    name = "plist_compiler",
    srcs = ["plist_compiler.py"],
    legacy_create_init = 0,
    main = "plist_compiler.py",
    visibility = ["//visibility:public"],
)

py_library(
    name = "provisioning_profile_tool_lib",
    srcs = ["provisioning_profile_tool.py"],
    imports = ["."],
)

py_binary(
    name = "provisioning_profile_tool",
    srcs = ["provisioning_profile_tool.py"],
    legacy_create_init = 0,
    main = "provisioning_profile_tool.py",
    visibility = ["//visibility:public"],
)

py_binary(
    name = "tool_check",
    srcs = ["tool_check.py"],
    legacy_create_init = 0,
    visibility = ["//tests:__subpackages__"],
    deps = [
        ":codesigningtool_lib",
        ":environment_plist_lib",
        ":plist_compiler_lib",
        ":provisioning_profile_tool_lib",
    ],
)
