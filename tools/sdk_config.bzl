"""Writes the S3 settings from Bazel flags as a shell fragment.

`//tools:sdk_upload` sources the fragment, so `.bazelrc` can configure the
upload the same way it configures everything else:

    build --//tools:s3_bucket=s3://my-bucket/sdks
    build --//tools:s3_endpoint=https://s3.example.com
    build --//tools:aws_profile=deploy
"""

load("@bazel_skylib//lib:shell.bzl", "shell")
load("@bazel_skylib//rules:common_settings.bzl", "BuildSettingInfo")

def _sdk_config_impl(ctx):
    lines = []
    for name, setting in [
        ("S3_BUCKET", ctx.attr.bucket),
        ("S3_ENDPOINT", ctx.attr.endpoint),
        ("AWS_PROFILE", ctx.attr.profile),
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
        "endpoint": attr.label(mandatory = True),
        "profile": attr.label(mandatory = True),
    },
    doc = "Turns the S3 build settings into a shell fragment.",
)
