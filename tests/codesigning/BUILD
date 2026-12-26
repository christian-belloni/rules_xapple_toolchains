load("@rules_cc//cc:cc_binary.bzl", "cc_binary")
load("@rules_shell//shell:sh_binary.bzl", "sh_binary")
load("@rules_shell//shell:sh_test.bzl", "sh_test")
load("//tools:codesigningtool.bzl", "codesigningtool")

# Stub codesign wrapper: records the argv the adapter translates, without
# signing anything.
sh_binary(
    name = "stub_wrapper",
    srcs = ["stub_wrapper.sh"],
)

sh_test(
    name = "adapter_test",
    srcs = ["adapter_test.sh"],
    args = [
        "$(rootpath //tools:codesigningtool_template.sh)",
        "$(rootpath :stub_wrapper)",
    ],
    data = [
        "//tools:codesigningtool_template.sh",
        ":stub_wrapper",
    ],
)

# The adapter with the checked-in throwaway certificate. The portable
# rcodesign backend is used on every host, including macOS; see
# portable_signing_test.sh for the invocation.
codesigningtool(
    name = "adapter_with_certificate",
    certificate = "test_certificate.p12",
    password = "test_password.txt",
)

cc_binary(
    name = "macho_fixture",
    srcs = ["fixture.c"],
)

sh_test(
    name = "portable_signing_test",
    srcs = ["portable_signing_test.sh"],
    args = [
        "$(rootpath :adapter_with_certificate)",
        "$(rootpath //tools:codesigningtool)",
        "$(rootpath :macho_fixture)",
    ],
    data = [
        ":adapter_with_certificate",
        "//tools:codesigningtool",
        ":macho_fixture",
    ],
    tags = ["manual"],
)
