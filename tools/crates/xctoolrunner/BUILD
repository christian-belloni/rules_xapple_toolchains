load("@rules_rust//rust:defs.bzl", "rust_binary", "rust_test")
load("@xapple_crates//xapple-xctoolrunner:data.bzl", "all_crate_deps")

package(default_visibility = ["//visibility:public"])

rust_binary(
    name = "xctoolrunner",
    srcs = glob(["src/**/*.rs"]),
    edition = "2024",
    deps = all_crate_deps(normal = True),
)

rust_test(
    name = "xctoolrunner_test",
    crate = ":xctoolrunner",
    compile_data = [
        "//tools:ibtool_devices.json",
        "//tools/fixtures/actool:simple_image",
    ],
    edition = "2024",
)
