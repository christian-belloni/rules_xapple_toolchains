load("@rules_shell//shell:sh_test.bzl", "sh_test")

genrule(
    name = "tool_check_run",
    outs = ["tool_check.txt"],
    cmd = "$(location //tools:tool_check) > $@",
    tools = ["//tools:tool_check"],
)

sh_test(
    name = "tool_check_test",
    srcs = ["tool_check_test.sh"],
    args = ["$(rootpath :tool_check_run)"],
    data = [":tool_check_run"],
)
