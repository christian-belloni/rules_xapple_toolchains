#!/usr/bin/env python3
"""Tests for ci/binaries_changed.py."""

import os
import subprocess
import tempfile
import unittest

import binaries_changed

MODULE = """module(
    name = "rules_xapple_toolchains",
    version = "%s",
)

bazel_dep(name = "rules_rs", version = "0.2.7")

crate = use_extension("@rules_rs//rs:extensions.bzl", "crate")
crate.from_cargo(
    name = "xapple_crates",
    cargo_lock = "//tools:Cargo.lock",
    cargo_toml = "//tools:Cargo.toml",
    platform_triples = [
%s    ],
)
use_repo(crate, "xapple_crates")

prebuilt = use_extension("//tools:prebuilt_tools.bzl", "prebuilt_tools")
prebuilt.tool(
    name = "xapple_tools",
    version = "%s",
    triples = [
%s    ],
)
use_repo(prebuilt, "xapple_tools")
"""

TRIPLES = [
    "        \"aarch64-apple-darwin\",",
    "        \"x86_64-apple-darwin\",",
]


class BinariesChangedTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix="binaries-changed-")
        self.git("init", "-q")
        self.git("config", "user.email", "test@example.com")
        self.git("config", "user.name", "Test")
        self.write("MODULE.bazel", MODULE % ("0.0.1", self.lines(TRIPLES), "0.0.1", self.lines(TRIPLES)))
        self.write("tools/Cargo.toml", "[workspace]\n")
        self.write("tools/Cargo.lock", "# lock\n")
        self.write(
            "tools/prebuilt_tools.bzl",
            'load("@bazel_tools//tools/build_defs/repo:http.bzl", "http_archive")\n'
            "TOOL = \"xctoolrunner\"\n",
        )
        self.write("tools/crates/lib.rs", "// v1\n")
        self.commit("v1")
        self.git("tag", "v1")

    def tearDown(self):
        subprocess.run(["rm", "-rf", self.dir], check=True)

    def git(self, *args):
        subprocess.run(
            ["git", *args], cwd=self.dir, check=True, capture_output=True
        )

    def lines(self, values):
        return "".join(value + "\n" for value in values)

    def write(self, path, content):
        full = os.path.join(self.dir, path)
        os.makedirs(os.path.dirname(full), exist_ok=True) if os.path.dirname(full) else None
        with open(full, "w", encoding="utf-8") as out:
            out.write(content)

    def commit(self, message):
        self.git("add", "-A")
        self.git("commit", "-qm", message, "--allow-empty")
        self.git("tag", "-f", "current")

    def changed(self):
        return binaries_changed.changed("xctoolrunner", "v1", "current", self.dir)

    def test_unchanged(self):
        self.commit("no change")
        self.assertFalse(self.changed())

    def test_crate_source_changed(self):
        self.write("tools/crates/lib.rs", "// v2\n")
        self.commit("source")
        self.assertTrue(self.changed())

    def test_module_version_bump_only(self):
        self.write("MODULE.bazel", MODULE % ("0.0.2", self.lines(TRIPLES), "0.0.1", self.lines(TRIPLES)))
        self.commit("version")
        self.assertFalse(self.changed())

    def test_crate_hub_platform_changed(self):
        triples = TRIPLES + ["        \"x86_64-pc-windows-gnullvm\","]
        self.write("MODULE.bazel", MODULE % ("0.0.1", self.lines(triples), "0.0.1", self.lines(TRIPLES)))
        self.commit("hub platform")
        self.assertTrue(self.changed())

    def test_prebuilt_triples_do_not_matter(self):
        triples = TRIPLES + ["        \"x86_64-pc-windows-gnullvm\","]
        self.write("MODULE.bazel", MODULE % ("0.0.1", self.lines(TRIPLES), "0.0.2", self.lines(triples)))
        self.commit("prebuilt")
        self.assertFalse(self.changed())

    def test_prebuilt_tool_change_ignored(self):
        # Wiring-only files consume the binary, they do not build it.
        self.write(
            "tools/prebuilt_tools.bzl",
            'load("@bazel_tools//tools/build_defs/repo:http.bzl", "http_archive")\n'
            'load("@bazel_skylib//lib:paths.bzl", "paths")\n'
            "TOOL = \"xctoolrunner\"\n"
            "if not TOOL:\n"
            "    fail(\"missing tool\")\n",
        )
        self.commit("wiring only")
        self.assertFalse(self.changed())

    def test_unknown_previous_tag_rebuilds(self):
        self.commit("no change")
        self.assertTrue(binaries_changed.changed("xctoolrunner", "missing", "current", self.dir))


if __name__ == "__main__":
    unittest.main()
