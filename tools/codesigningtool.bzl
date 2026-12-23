"""rules_apple's codesigningtool, backed by rules_apple_codesign.

rules_apple signs in place with its own CLI (`--codesign`, `--identity`,
`--entitlements`, `--directory_to_sign`, ...); rules_apple_codesign's wrapper
signs `--input` into `--output`. This rule generates an adapter executable
that translates between them and copies the signed result back.
"""

_CODESIGN_TOOLCHAIN_TYPE = "@rules_apple_codesign//:codesign_toolchain_type"

def _codesigningtool_impl(ctx):
    toolchain = ctx.toolchains[_CODESIGN_TOOLCHAIN_TYPE]
    codesign = toolchain.codesign
    launcher = ctx.actions.declare_file(ctx.label.name + ".sh")
    certificate = ctx.file.certificate
    password = ctx.file.password
    ctx.actions.expand_template(
        template = ctx.file._template,
        output = launcher,
        substitutions = {
            "%{certificate}": certificate.short_path if certificate else "",
            "%{identity}": ctx.attr.identity,
            "%{password_path}": password.short_path if password else "",
            "%{wrapper}": codesign.executable.short_path,
        },
        is_executable = True,
    )
    # FilesToRunProvider only exposes the executable in Bazel 9; the wrapper's
    # transitive runfiles (Python entry point, rcodesign data) come from the
    # toolchain target's DefaultInfo.
    runfiles = ctx.runfiles(
        files = ctx.files.certificate + ctx.files.password,
    ).merge(toolchain.codesign_runfiles)
    return [DefaultInfo(executable = launcher, runfiles = runfiles)]

codesigningtool = rule(
    implementation = _codesigningtool_impl,
    attrs = {
        "certificate": attr.label(
            allow_single_file = True,
            doc = "PKCS#12 certificate for the portable (rcodesign) backend.",
        ),
        "identity": attr.string(
            doc = "Default signing identity; overridden by --identity.",
        ),
        "password": attr.label(
            allow_single_file = True,
            doc = "File containing the certificate password.",
        ),
        "_template": attr.label(
            allow_single_file = True,
            default = ":codesigningtool_template.sh",
        ),
    },
    doc = "Adapts rules_apple's codesigning tool CLI to rules_apple_codesign.",
    executable = True,
    toolchains = [_CODESIGN_TOOLCHAIN_TYPE],
)
