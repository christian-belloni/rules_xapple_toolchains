load("@rules_rust//rust:defs.bzl", "rust_binary", "rust_test")
load("@xapple_crates//:defs.bzl", "all_crate_deps")

package(default_visibility = ["//visibility:public"])

rust_binary(
    name = "actool",
    srcs = glob(["src/**/*.rs"]),
    edition = "2024",
    deps = all_crate_deps(normal = True),
)

rust_test(
    name = "actool_test",
    crate = ":actool",
    compile_data = ["//xapple_tools/fixtures/actool:simple_image"],
    edition = "2024",
)
