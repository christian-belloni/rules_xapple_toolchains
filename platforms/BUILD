# Execution platforms
platform(
    name = "linux_arm64",
    constraint_values = [
        "@platforms//os:linux",
        "@platforms//cpu:aarch64",
    ],
    visibility = ["//visibility:public"],
)

platform(
    name = "linux_x86_64",
    constraint_values = [
        "@platforms//os:linux",
        "@platforms//cpu:x86_64",
    ],
    visibility = ["//visibility:public"],
)

# Target platforms. The macOS platforms inherit hermetic-llvm's target
# constraints (libcxx, ...) and add the Apple support constraints that
# rules_apple's transition expects.
platform(
    name = "macos_arm64",
    parents = ["@llvm//platforms:macos_aarch64"],
    constraint_values = ["@apple_support//constraints:apple"],
    visibility = ["//visibility:public"],
)

platform(
    name = "macos_x86_64",
    parents = ["@llvm//platforms:macos_x86_64"],
    constraint_values = ["@apple_support//constraints:apple"],
    visibility = ["//visibility:public"],
)

# iOS target platform. rules_apple's transition is pointed at this platform
# through the apple_support label flag, so it carries both hermetic-llvm's
# target constraints and Apple's device constraint.
platform(
    name = "ios_arm64",
    parents = ["@llvm//platforms:ios_aarch64"],
    constraint_values = [
        "@apple_support//constraints:apple",
        "@apple_support//constraints:device",
    ],
    visibility = ["//visibility:public"],
)
