load("@rules_cc//cc:cc_binary.bzl", "cc_binary")
load("@rules_cc//cc:cc_library.bzl", "cc_library")

cc_library(
    name = "lib",
    srcs = ["lib.c"],
)

cc_binary(
    name = "hello",
    srcs = ["main.c"],
    deps = [":lib"],
)
