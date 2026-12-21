load("@rules_rust//rust:defs.bzl", "rust_library", "rust_test")
load("@xapple_crates//xapple-core:data.bzl", "all_crate_deps")

package(default_visibility = ["//visibility:public"])

# The target name matches the package directory so rules_rs' Cargo path
# dependency mapping (`//tools/crates/core`) resolves.
rust_library(
    name = "core",
    srcs = glob(["src/**/*.rs"]),
    crate_name = "xapple_core",
    edition = "2024",
    deps = all_crate_deps(normal = True),
)

rust_test(
    name = "core_test",
    crate = ":core",
    edition = "2024",
)
