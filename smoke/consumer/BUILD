load("@rules_apple//apple:macos.bzl", "macos_application")
load("@rules_cc//cc:cc_library.bzl", "cc_library")
load("@rules_swift//swift:swift.bzl", "swift_library")

cc_library(
    name = "main",
    srcs = ["main.c"],
)

swift_library(
    name = "hello_swift",
    srcs = ["hello.swift"],
)

macos_application(
    name = "HelloApp",
    bundle_id = "com.example.smoke",
    infoplists = ["Info.plist"],
    minimum_os_version = "14.0",
    deps = [":main"],
)
