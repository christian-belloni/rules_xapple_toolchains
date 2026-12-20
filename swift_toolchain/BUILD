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
