load("@rules_python//python:py_binary.bzl", "py_binary")
load("@rules_python//python:py_library.bzl", "py_library")
load("@rules_python//python:py_test.bzl", "py_test")

py_library(
    name = "binaries_changed",
    srcs = ["binaries_changed.py"],
    imports = ["."],
    visibility = ["//visibility:public"],
)

py_test(
    name = "binaries_changed_test",
    srcs = ["binaries_changed_test.py"],
    deps = [":binaries_changed"],
)

py_library(
    name = "platforms",
    srcs = ["platforms.py"],
    imports = ["."],
    visibility = ["//visibility:public"],
)

py_test(
    name = "platforms_test",
    srcs = ["platforms_test.py"],
    deps = [":platforms"],
)

py_binary(
    name = "verify_release",
    srcs = ["verify_release.py"],
    visibility = ["//visibility:public"],
)
