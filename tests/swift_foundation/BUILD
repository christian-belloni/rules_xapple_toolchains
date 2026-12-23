load("@rules_shell//shell:sh_test.bzl", "sh_test")
load("@rules_swift//swift:swift.bzl", "swift_library")

# Foundation pulls in the Darwin/CoreFoundation/Combine module chain. Build
# this for every host/target pair (Linux or macOS exec; macOS or iOS target)
# to catch incomplete SDK views or framework lists.
#
# The SDK needs enough frameworks: run with BAZEL_MACOS_ALL_FRAMEWORKS=1 (or an
# adequate osx.frameworks list) for this package. Known limit: on a Linux
# executor the Linux Swift compiler cannot yet build Foundation against the
# Darwin SDK (module-map/SwiftShims conflict), so this currently passes on
# macOS executors only.
swift_library(
    name = "foundation_lib",
    srcs = ["foundation.swift"],
    # Needs a packaged SDK and matching Swift; run it explicitly.
    tags = ["manual"],
)

sh_test(
    name = "foundation_compiles_test",
    srcs = ["foundation_compiles_test.sh"],
    data = [":foundation_lib"],
    tags = ["manual"],
)
