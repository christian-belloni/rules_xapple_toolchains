def _tree_rule_impl(ctx):
    out = ctx.actions.declare_directory(ctx.label.name + ".dir")
    ctx.actions.run_shell(
        outputs = [out],
        command = "echo hello > {}/file.txt".format(out.path),
    )
    return [DefaultInfo(files = depset([out]))]

tree_rule = rule(implementation = _tree_rule_impl)
