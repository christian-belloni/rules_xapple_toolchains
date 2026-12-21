"""Writes the S3 settings from Bazel flags as a shell fragment.

`//tools:sdk_upload` sources the fragment, so `.bazelrc` can configure the
upload the same way it configures everything else:

    build --//tools:s3_bucket=s3://my-bucket/sdks
    build --//tools:s3_endpoint=https://s3.example.com
    build --//tools:aws_profile=deploy
    build --//tools:ca_bundle=/path/to/ca.pem

`ca_bundle` is the PEM trust store for the AWS CLI (`AWS_CA_BUNDLE`): the
hermetic CLI uses its bundled CA store, not the macOS keychain, so a
corporate CA trusted by the OS has to be provided explicitly.
"""

load("@bazel_skylib//lib:shell.bzl", "shell")
load("@bazel_skylib//rules:common_settings.bzl", "BuildSettingInfo")

def _sdk_config_impl(ctx):
    lines = []
    for name, setting in [
        ("S3_BUCKET", ctx.attr.bucket),
        ("S3_ENDPOINT", ctx.attr.endpoint),
        ("AWS_PROFILE", ctx.attr.profile),
        ("AWS_CA_BUNDLE", ctx.attr.ca_bundle),
    ]:
        value = setting[BuildSettingInfo].value
        if value:
            lines.append("%s=%s" % (name, shell.quote(value)))
    output = ctx.actions.declare_file(ctx.label.name + ".sh")
    ctx.actions.write(output, "\n".join(lines) + "\n")
    return [DefaultInfo(files = depset([output]))]

sdk_config = rule(
    implementation = _sdk_config_impl,
    attrs = {
        "bucket": attr.label(mandatory = True),
        "ca_bundle": attr.label(mandatory = True),
        "endpoint": attr.label(mandatory = True),
        "profile": attr.label(mandatory = True),
    },
    doc = "Turns the S3 build settings into a shell fragment.",
)
