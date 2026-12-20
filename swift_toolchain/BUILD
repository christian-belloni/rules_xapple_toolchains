load("@rules_swift//swift:swift.bzl", "swift_library")
load("@rules_swift//swift/toolchains:swift_toolchain.bzl", "swift_toolchain")
load("@rules_swift//swift/toolchains:swift_tools.bzl", "swift_tools")
load("@rules_apple//apple:ios.bzl", "ios_application")
load("@rules_apple//apple:macos.bzl", "macos_application")

package(default_visibility = ["//visibility:public"])

config_setting(
    name = "macos",
    constraint_values = ["@platforms//os:macos"],
)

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
    linker_inputs = ["@swift_linux_aarch64//:ios_runtime"],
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

swift_toolchain(
    name = "macos_swift_toolchain",
    arch = "aarch64",
    env = {
        "LD_LIBRARY_PATH": "external/+cxx_runtime_repo+swift_cxx_runtime_aarch64/lib",
    },
    linker_inputs = ["@swift_linux_aarch64//:macos_runtime"],
    os = "macos",
    parsed_version = "6.4.2",
    swift_tools = ":linux_swift_tools",
    version_file = ":swift_version_file",
)

toolchain(
    name = "macos_swift",
    exec_compatible_with = ["@platforms//os:linux"],
    target_compatible_with = ["@platforms//os:macos"],
    toolchain = ":macos_swift_toolchain",
    toolchain_type = "@rules_swift//toolchains:toolchain_type",
)

# The generic rules_swift toolchain has no Darwin deployment target: the
# triple from the platform carries no version and Swift rejects the implied
# macOS 10.9.
DARWIN_TARGET_COPTS = select({
    ":macos": ["-target", "arm64-apple-macos14.0"],
    "//conditions:default": [],
})

swift_library(
    name = "hello_swift",
    srcs = ["hello.swift"],
    copts = [
        # The legacy ObjC layout YAML lives in the Xcode toolchain, not the
        # SDK archive. It is only needed for ObjC interop ABI compatibility.
        "-Xfrontend",
        "-disable-legacy-type-info",
    ] + DARWIN_TARGET_COPTS,
)

# A Swift iOS application: the first end-to-end compile + link of Swift code
# for an Apple target from a Linux executor.
swift_library(
    name = "hello_app_lib",
    srcs = ["hello_app.swift"],
    copts = [
        "-Xfrontend",
        "-disable-legacy-type-info",
        # The Xcode toolchain ships the Swift runtime compatibility libraries
        # for back-deployment; a modern minimum OS does not need them, and they
        # are not part of the SDK archive.
        "-Xfrontend",
        "-disable-autolinking-runtime-compatibility",
        "-Xfrontend",
        "-disable-autolinking-runtime-compatibility-concurrency",
        "-Xfrontend",
        "-disable-autolinking-runtime-compatibility-dynamic-replacements",
    ] + DARWIN_TARGET_COPTS,
)

ios_application(
    name = "HelloSwiftIOS",
    bundle_id = "com.example.helloios",
    families = ["iphone"],
    infoplists = ["Info.plist"],
    minimum_os_version = "26.0",
    provisioning_profile = "Dummy.mobileprovision",
    deps = [":hello_app_lib"],
)

macos_application(
    name = "HelloSwiftMac",
    bundle_id = "com.example.helloswiftmac",
    exec_properties = {"mutates_inputs": "1"},
    infoplists = ["Info.plist"],
    minimum_os_version = "26.0",
    deps = [":hello_app_lib"],
)

