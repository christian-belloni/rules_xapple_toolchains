load("@rules_python//python:py_binary.bzl", "py_binary")
load("@rules_python//python:py_library.bzl", "py_library")

# Cargo workspace files consumed by rules_rs' `crate.from_cargo`.
exports_files([
    "Cargo.lock",
    "Cargo.toml",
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
