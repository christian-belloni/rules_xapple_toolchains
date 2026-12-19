load("@rules_shell//shell:sh_test.bzl", "sh_test")

sh_test(
    name = "macos_application_smoke_test",
    srcs = ["app_smoke_test.sh"],
    data = ["//examples/macos_app:HelloApp"],
)
