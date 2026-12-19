load("@rules_python//python:py_binary.bzl", "py_binary")

py_binary(
    name = "gen",
    srcs = ["gen.py"],
)

genrule(
    name = "out",
    outs = ["out.txt"],
    cmd = "$(location :gen) > $@",
    tools = [":gen"],
)
