"""Downloads prebuilt xapple_tools binaries from GitHub releases.

Every Rust tool is published as `{tool}-{version}-{triple}.tar.gz` on this
repository's GitHub releases. The extension creates one repository per tool
that exposes `//:{tool}` as an alias selecting the binary for the current
platform (the alias is resolved in the exec configuration when the Mac tools
toolchain consumes it).

Usage in a root MODULE.bazel:

```starlark
prebuilt = use_extension(
    "@rules_xapple_toolchains//tools:prebuilt_tools.bzl",
    "prebuilt_tools",
)
prebuilt.tool(
    name = "xapple_tools",
    version = "0.0.24",
    sha256s = {"aarch64-apple-darwin": "..."},
)
use_repo(prebuilt, "xapple_tools")
```
"""

_DEFAULT_URL_TEMPLATE = (
    "https://github.com/christian-belloni/rules_xapple_toolchains/" +
    "releases/download/v{version}/{tool}-{version}-{triple}.tar.gz"
)

# Triples we publish.
SUPPORTED_TRIPLES = [
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "aarch64-unknown-linux-musl",
    "x86_64-unknown-linux-musl",
]

# Constraints each published triple matches.
_TRIPLE_CONSTRAINTS = {
    "aarch64-apple-darwin": ["@platforms//os:macos", "@platforms//cpu:aarch64"],
    "x86_64-apple-darwin": ["@platforms//os:macos", "@platforms//cpu:x86_64"],
    "aarch64-unknown-linux-musl": ["@platforms//os:linux", "@platforms//cpu:aarch64"],
    "x86_64-unknown-linux-musl": ["@platforms//os:linux", "@platforms//cpu:x86_64"],
    "x86_64-pc-windows-gnullvm": ["@platforms//os:windows", "@platforms//cpu:x86_64"],
}

def _select_expression(tool, triples):
    branches = [
        '    ":cfg_%s": ":%s_%s",' % (triple, tool, triple)
        for triple in triples
        if triple in _TRIPLE_CONSTRAINTS
    ]
    return "select({\n%s\n})" % "\n".join(branches)

def _config_settings(triples):
    out = []
    for triple in triples:
        constraints = _TRIPLE_CONSTRAINTS.get(triple)
        if not constraints:
            continue
        out.append(
            """
config_setting(
    name = "cfg_{triple}",
    constraint_values = [{constraints}],
)
""".format(
                triple = triple,
                constraints = ", ".join([repr(value) for value in constraints]),
            ),
        )
    return "".join(out)

def _prebuilt_tool_repository_impl(rctx):
    tool = rctx.attr.tool
    # Name of the published archive and of the binary inside it. Defaults to
    # the tool name; overridden while a rename is rolling out across releases.
    artifact = rctx.attr.artifact or tool
    version = rctx.attr.version
    triples = rctx.attr.triples
    url_template = rctx.attr.url_template or _DEFAULT_URL_TEMPLATE

    filegroups = []
    for triple in triples:
        url = rctx.attr.urls.get(triple)
        if not url:
            if not version:
                fail("Either `urls` or `version` must be set for prebuilt_tools.tool()")
            url = url_template.format(version = version, triple = triple, tool = artifact)
            if not rctx.attr.sha256s.get(triple):
                fail("sha256s[%s] is required for released prebuilt tools" % triple)
        sha256 = rctx.attr.sha256s.get(triple, "")
        destination = "bin/" + triple
        rctx.download_and_extract(url = url, sha256 = sha256, output = destination)
        binary = destination + "/" + artifact
        if not rctx.path(binary).exists:
            fail("No %s found in the archive for %s" % (artifact, triple))
        rctx.execute(["chmod", "+x", binary])
        filegroups.append(
            """
filegroup(
    name = "{tool}_{triple}",
    srcs = ["{binary}"],
    visibility = ["//visibility:public"],
)
""".format(tool = tool, triple = triple, binary = binary),
        )

    rctx.file(
        "BUILD.bazel",
        """{filegroups}{config_settings}
alias(
    name = "{tool}",
    actual = {select},
    visibility = ["//visibility:public"],
)
""".format(
            filegroups = "".join(filegroups),
            config_settings = _config_settings(triples),
            tool = tool,
            select = _select_expression(tool, triples),
        ),
    )

prebuilt_tool_repository = repository_rule(
    implementation = _prebuilt_tool_repository_impl,
    attrs = {
        "artifact": attr.string(
            doc = "Name of the archive and binary as published; defaults to `tool`. Used while a tool rename rolls out across releases.",
        ),
        "sha256s": attr.string_dict(
            doc = "Optional SHA-256 of the archive, keyed by triple.",
        ),
        "tool": attr.string(
            doc = "Binary name, e.g. xctoolrunner.",
            mandatory = True,
        ),
        "triples": attr.string_list(
            doc = "Platform triples to download.",
            default = SUPPORTED_TRIPLES,
        ),
        "url_template": attr.string(
            doc = "URL template with {version}, {triple} and {tool} placeholders.",
        ),
        "urls": attr.string_dict(
            doc = "Optional archive URL, keyed by triple (useful for local testing).",
        ),
        "version": attr.string(
            doc = "Release version, e.g. 0.0.1.",
        ),
    },
    doc = "Downloads prebuilt xapple tool binaries for every platform.",
)

_tool_tag = tag_class(
    attrs = {
        "artifact": attr.string(
            doc = "Name of the archive and binary as published; defaults to `tool`.",
        ),
        "name": attr.string(
            doc = "Repository name to generate.",
            default = "xapple_tools",
        ),
        "sha256s": attr.string_dict(
            doc = "Optional SHA-256 of the archive, keyed by triple.",
        ),
            "tool": attr.string(
            doc = "Binary name to expose.",
            default = "xctoolrunner",
        ),
        "triples": attr.string_list(
            doc = "Platform triples to download.",
            default = SUPPORTED_TRIPLES,
        ),
        "url_template": attr.string(
            doc = "URL template with {version}, {triple} and {tool} placeholders.",
        ),
        "urls": attr.string_dict(
            doc = "Optional archive URL, keyed by triple.",
        ),
        "version": attr.string(
            doc = "Release version, e.g. 0.0.1.",
        ),
    },
    doc = "Declares a prebuilt xapple tool repository.",
)

def _prebuilt_tools_extension_impl(mctx):
    # The root module's declaration wins; otherwise use the first one seen.
    selected = {}
    for module in mctx.modules:
        for tag in module.tags.tool:
            if module.is_root or tag.name not in selected:
                selected[tag.name] = tag
    for name, tag in selected.items():
        prebuilt_tool_repository(
            name = name,
            artifact = tag.artifact,
            tool = tag.tool,
            version = tag.version,
            triples = tag.triples,
            urls = tag.urls,
            url_template = tag.url_template,
            sha256s = tag.sha256s,
        )

prebuilt_tools = module_extension(
    implementation = _prebuilt_tools_extension_impl,
    tag_classes = {"tool": _tool_tag},
    doc = "Provides prebuilt xapple_tools binaries for the exec platform.",
)
