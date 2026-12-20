load("@rules_swift//swift:swift.bzl", "swift_library")
load("@rules_swift//swift/toolchains:swift_toolchain.bzl", "swift_toolchain")
load("@rules_swift//swift/toolchains:swift_tools.bzl", "swift_tools")

package(default_visibility = ["//visibility:public"])

# The Linux Swift compiler and everything it needs at action time. rules_swift
# derives the toolchain root from `swift_driver`, so no string path is needed.
swift_tools(
    name = "linux_swift_tools",
    additional_inputs = [
        ":essentials",
        "@swift_cxx_runtime_aarch64//:libs",
    ],
    swift_autolink_extract = "@swift_linux_aarch64//:swift_autolink_extract",
    swift_driver = "@swift_linux_aarch64//:swiftc",
    swift_symbolgraph_extract = "@swift_linux_aarch64//:swift_symbolgraph_extract",
)

filegroup(
    name = "swiftc",
    srcs = ["@swift_linux_aarch64//:swiftc"],
)

filegroup(
    name = "essentials",
    srcs = ["@swift_linux_aarch64//:essentials"],
)

genrule(
    name = "swiftc_version",
    srcs = [
        ":essentials",
        "@swift_cxx_runtime_aarch64//:libs",
        "@swift_cxx_runtime_aarch64//:libstdcxx",
    ],
    tools = [":swiftc"],
    outs = ["swiftc_version.txt"],
    cmd = """
        lib=$(location @swift_cxx_runtime_aarch64//:libstdcxx)
        LD_LIBRARY_PATH="$${lib%/*}" $(location :swiftc) --version > $@ 2>&1 || true
    """,
    tags = ["manual"],
)

genrule(
    name = "hello_ios_object",
    srcs = [
        "hello.swift",
        ":essentials",
        "@ios_sdk//sysroot",
        "@swift_cxx_runtime_aarch64//:libs",
        "@swift_cxx_runtime_aarch64//:libstdcxx",
    ],
    tools = [":swiftc"],
    outs = ["hello.o"],
    cmd = """
        sdk=$(location @ios_sdk//sysroot)
        if [ -d "$$sdk" ]; then echo "SDK dir exists: $$sdk" >&2; else echo "SDK dir missing: $$sdk" >&2; ls external | grep -i ios >&2 || true; fi
        lib=$(location @swift_cxx_runtime_aarch64//:libstdcxx)
        LD_LIBRARY_PATH="$${lib%/*}" $(location :swiftc) \
            -target arm64-apple-ios18.0 \
            -sdk "$$sdk" \
            -I "$$sdk/usr/lib/swift" \
            -L "$$sdk/usr/lib/swift" \
            -parse-as-library -emit-object \
            $(location hello.swift) -o $@
    """,
    tags = ["manual"],
)

genrule(
    name = "swift_version_file",
    outs = ["swift_version.txt"],
    cmd = "echo 6.4.2 > $@",
)

swift_toolchain(
    name = "ios_swift_toolchain",
    arch = "aarch64",
    env = {
        # The C++ runtime is shipped beside the Swift toolchain inputs.
        "LD_LIBRARY_PATH": "external/+cxx_runtime_repo+swift_cxx_runtime_aarch64/lib",
    },
    os = "ios",
    parsed_version = "6.4.2",
    swift_tools = ":linux_swift_tools",
    version_file = ":swift_version_file",
)

toolchain(
    name = "ios_swift",
    exec_compatible_with = ["@platforms//os:linux"],
    target_compatible_with = ["@platforms//os:ios"],
    toolchain = ":ios_swift_toolchain",
    toolchain_type = "@rules_swift//toolchains:toolchain_type",
)

swift_library(
    name = "hello_swift",
    srcs = ["hello.swift"],
    # Experiment: the iPhoneOS SDK only ships arm64e stdlib slices.
    copts = [
        "-v",
        "-target",
        "arm64e-apple-ios18.0",
    ],
)
