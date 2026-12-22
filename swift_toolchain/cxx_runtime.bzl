"""Downloads a Debian package and exposes its C++ runtime libraries."""

def _cxx_runtime_repo_impl(rctx):
    root = None
    for index, url in enumerate(rctx.attr.urls):
        package = "pkg%d" % index
        rctx.download_and_extract(
            url = url,
            sha256 = rctx.attr.sha256s[index],
            output = package,
            type = ".deb",
        )
        data = None
        for suffix in ["xz", "zst", "gz"]:
            candidate = package + "/data.tar." + suffix
            if rctx.path(candidate).exists:
                data = candidate
                break
        if not data:
            fail("unsupported .deb payload compression for %s" % url)
        extracted = "root%d" % index
        rctx.extract(data, output = extracted)
        root = extracted

    # Keep every shared library under one stable directory so
    # LD_LIBRARY_PATH can point at it.
    rctx.execute(["mkdir", "-p", "lib"])
    for index in range(len(rctx.attr.urls)):
        tree = "root%d" % index
        result = rctx.execute(["find", tree, "-path", "*/usr/lib/*", "-name", "*.so*"])
        if result.return_code != 0:
            fail("find failed: %s" % result.stderr)
        for match in [line for line in result.stdout.splitlines() if line]:
            name = match.rsplit("/", 1)[-1]
            copied = rctx.execute(["cp", "-L", match, "lib/" + name])
            if copied.return_code != 0:
                fail("copying %s failed: %s" % (match, copied.stderr))


    # One archive so consumers can take the whole runtime as a single label
    # (repository rules cannot expand a filegroup).
    rctx.execute(["tar", "-czf", "libs.tar.gz", "-C", "lib", "."])

    rctx.file(
        "BUILD.bazel",
        """
exports_files(["libs.tar.gz"])

filegroup(
    name = "libs",
    srcs = glob(["lib/*"]),
    visibility = ["//visibility:public"],
)

filegroup(
    name = "libstdcxx",
    srcs = ["lib/libstdc++.so.6"],
    visibility = ["//visibility:public"],
)

filegroup(
    name = "libgcc",
    srcs = ["lib/libgcc_s.so.1"],
    visibility = ["//visibility:public"],
)
""",
    )

cxx_runtime_repo = repository_rule(
    implementation = _cxx_runtime_repo_impl,
    attrs = {
        "libraries": attr.string_list(
            doc = "Library file prefixes to expose under lib/.",
            default = ["libstdc++.so.6", "libgcc_s.so.1"],
        ),
        "sha256s": attr.string_list(mandatory = True),
        "urls": attr.string_list(mandatory = True),
    },
    doc = "Downloads Debian packages and exposes their C++ runtime libraries.",
)
