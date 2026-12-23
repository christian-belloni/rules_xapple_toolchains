load("//swift_toolchain:swift_toolchain_rule.bzl", "swift_toolchain")

# Load/evaluation probe for the vendored rule; never built.
swift_toolchain(
    name = "probe",
    cpu = "aarch64",
    swift_files = "//swift_toolchain:swiftc",
    swift_tools = "//swift_toolchain:darwin_swift_tools",
    toolchain_files = "//swift_toolchain:essentials_darwin",
    toolchain_path_prefix = "",
    tags = ["manual"],
)
