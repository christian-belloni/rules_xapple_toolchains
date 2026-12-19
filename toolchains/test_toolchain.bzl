"""A no-op toolchain for Bazel's default test runner type.

The default test toolchain derives its constraints from the target platform,
which forces a macOS execution platform when targeting Apple platforms. This
toolchain keeps test execution on the Linux executor instead; the test runner
itself may still be scheduled locally when its wrapper needs host tools.
"""

def _xapple_test_toolchain_impl(ctx):
    return [platform_common.ToolchainInfo()]

xapple_test_toolchain = rule(
    implementation = _xapple_test_toolchain_impl,
    doc = "Empty test toolchain for non-matching target/execution platforms.",
)
