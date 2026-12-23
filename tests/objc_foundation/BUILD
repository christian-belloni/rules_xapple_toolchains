load("@rules_cc//cc:objc_library.bzl", "objc_library")
load("@rules_shell//shell:sh_test.bzl", "sh_test")

# Foundation pulls in the Darwin/CoreFoundation/Combine module chain. Build
# this for every host/target pair to catch incomplete SDK framework lists.
objc_library(
    name = "objc_foundation_lib",
    srcs = ["foundation.m"],
    sdk_frameworks = ["Foundation"],
    # Needs an Apple SDK; run it explicitly with --config=macos/--config=ios.
    tags = ["manual"],
)

sh_test(
    name = "objc_foundation_compiles_test",
    srcs = ["objc_foundation_compiles_test.sh"],
    data = [":objc_foundation_lib"],
    tags = ["manual"],
)
