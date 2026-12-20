package(default_visibility = ["//visibility:public"])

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
    srcs = [":essentials"],
    tools = [":swiftc"],
    outs = ["swiftc_version.txt"],
    cmd = "$(location :swiftc) --version > $@",
    tags = ["manual"],
)

genrule(
    name = "hello_ios_object",
    srcs = [
        "hello.swift",
        ":essentials",
        "@ios_sdk//sysroot",
    ],
    tools = [":swiftc"],
    outs = ["hello.o"],
    cmd = """
        sdk=$(location @ios_sdk//sysroot)
        $(location :swiftc) \
            -target arm64-apple-ios18.0 \
            -sdk "$$sdk" \
            -I "$$sdk/usr/lib/swift" \
            -L "$$sdk/usr/lib/swift" \
            -parse-as-library -emit-object \
            $(location hello.swift) -o $@
    """,
    tags = ["manual"],
)
