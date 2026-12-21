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
