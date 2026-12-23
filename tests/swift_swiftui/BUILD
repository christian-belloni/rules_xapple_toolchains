load("@rules_shell//shell:sh_test.bzl", "sh_test")
load("@rules_swift//swift:swift.bzl", "swift_library")

# SwiftUI pulls in a wide slice of the SDK's Swift overlays and framework
# modules. Build this for every host/target pair (Linux or macOS exec; macOS
# or iOS target) to catch incomplete SDK views or framework lists.
#
# The SDK needs enough frameworks: run with BAZEL_MACOS_ALL_FRAMEWORKS=1 (or an
# adequate osx.frameworks list) for this package.
swift_library(
    name = "swiftui_lib",
    srcs = ["swiftui.swift"],
    # Needs a packaged SDK and matching Swift; run it explicitly.
    tags = ["manual"],
)

sh_test(
    name = "swiftui_compiles_test",
    srcs = ["swiftui_compiles_test.sh"],
    data = [":swiftui_lib"],
    tags = ["manual"],
)
