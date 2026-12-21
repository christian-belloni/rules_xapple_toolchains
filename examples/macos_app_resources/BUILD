load("@rules_apple//apple:macos.bzl", "macos_application")
load("@rules_cc//cc:cc_library.bzl", "cc_library")

cc_library(
    name = "main",
    srcs = ["main.c"],
)

# Catalogs must be passed as their files so rules_apple can bucket individual
# entries by path; a directory target arrives as a single symlink.
filegroup(name = "images", srcs = glob(["Images.xcassets/**"]))
filegroup(name = "images_scales", srcs = glob(["ImagesScales.xcassets/**"]))
filegroup(name = "colors", srcs = glob(["Colors.xcassets/**"]))
filegroup(name = "appearances", srcs = glob(["Appearances.xcassets/**"]))

# A ladder of targets that make xctoolrunner's actool do increasingly more work.

macos_application(
    name = "HelloImageset",
    bundle_id = "com.example.helloimageset",
    infoplists = ["Info.plist"],
    minimum_os_version = "14.0",
    resources = [":images"],
    deps = [":main"],
    visibility = ["//visibility:public"],
)

macos_application(
    name = "HelloScales",
    bundle_id = "com.example.helloscales",
    infoplists = ["Info.plist"],
    minimum_os_version = "14.0",
    resources = [":images_scales"],
    deps = [":main"],
    visibility = ["//visibility:public"],
)

macos_application(
    name = "HelloColors",
    bundle_id = "com.example.hellocolors",
    infoplists = ["Info.plist"],
    minimum_os_version = "14.0",
    resources = [":colors"],
    deps = [":main"],
    visibility = ["//visibility:public"],
)

macos_application(
    name = "HelloAppIcon",
    app_icons = glob(["AppIcons.xcassets/AppIcon.appiconset/*.png"]),
    bundle_id = "com.example.helloappicon",
    infoplists = ["Info.plist"],
    minimum_os_version = "14.0",
    deps = [":main"],
    visibility = ["//visibility:public"],
)

macos_application(
    name = "HelloAppearances",
    bundle_id = "com.example.helloappearances",
    infoplists = ["Info.plist"],
    minimum_os_version = "14.0",
    resources = [":appearances"],
    deps = [":main"],
    visibility = ["//visibility:public"],
)
