load("@rules_apple//apple:macos.bzl", "macos_application")
load("@rules_cc//cc:cc_library.bzl", "cc_library")

cc_library(
    name = "main",
    srcs = ["main.c"],
)

macos_application(
    name = "HelloApp",
    bundle_id = "com.example.hello",
    exec_properties = {"mutates_inputs": "1"},
    infoplists = ["Info.plist"],
    minimum_os_version = "14.0",
    resources = [
        "Extra.plist",
        "Localizable.strings",
    ],
    deps = [":main"],
    visibility = ["//visibility:public"],
)
