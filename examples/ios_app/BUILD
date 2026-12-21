load("@rules_apple//apple:ios.bzl", "ios_application")
load("@rules_cc//cc:cc_library.bzl", "cc_library")

cc_library(
    name = "main",
    srcs = ["main.c"],
)

ios_application(
    name = "HelloIOS",
    bundle_id = "com.example.helloios",
    families = ["iphone"],
    infoplists = ["Info.plist"],
    minimum_os_version = "18.0",
    provisioning_profile = "Dummy.mobileprovision",
    resources = ["LaunchScreen.storyboard"],
    deps = [":main"],
    visibility = ["//visibility:public"],
)
