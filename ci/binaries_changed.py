#!/usr/bin/env python3
"""Prints whether xctoolrunner's prebuilt binary must be rebuilt between revisions.

The release workflow uses this to reuse the previous release's binaries when
nothing that affects the compiled tool changed.
"""

import subprocess
import sys

# Per binary: the crate hub declared in MODULE.bazel and the inputs that
# change the binary. Wiring-only files such as tools/prebuilt_tools.bzl are
# deliberately absent: they consume the binary, they do not build it.
BINARIES = {
    "xctoolrunner": {
        "crate_hub": "xapple_crates",
        "paths": [
            "tools/Cargo.lock",
            "tools/Cargo.toml",
            "tools/crates",
        ],
    },
}


def _git(args, directory):
    return subprocess.run(
        ["git", *args],
        cwd=directory,
        capture_output=True,
    )


def _module_inputs(directory, revision, crate_hub):
    """Returns the MODULE.bazel parts that affect one binary.

    Only the Rust toolchain declaration and the binary's crate hub are kept,
    so unrelated module changes (and the release version bump) don't trigger
    a rebuild.
    """
    result = _git(["show", f"{revision}:MODULE.bazel"], directory)
    if result.returncode != 0:
        return None

    blocks = []
    current = None
    depth = 0
    for line in result.stdout.decode().splitlines():
        stripped = line.strip()
        if current is None:
            if not stripped.startswith(("rust_toolchains.toolchain(", "crate.from_cargo(")):
                continue
            current = []
            depth = 0
        current.append(line)
        depth += stripped.count("(") - stripped.count(")")
        if depth <= 0:
            text = "\n".join(current)
            if "rust_toolchains.toolchain(" in text or crate_hub in text:
                blocks.append(text)
            current = None
    return "\n".join(blocks)


def changed(binary, previous, tag, directory=None):
    """Returns whether the binary's inputs changed between two revisions."""
    if binary not in BINARIES:
        raise ValueError(f"unknown binary: {binary}")
    spec = BINARIES[binary]

    if not previous or _git(
        ["rev-parse", "-q", "--verify", previous], directory
    ).returncode != 0:
        return True

    # `git diff --quiet` exits 0 when nothing changed and 1 otherwise.
    if (
        _git(["diff", "--quiet", previous, tag, "--", *spec["paths"]], directory).returncode
        != 0
    ):
        return True

    # Ignore the module version bump, but not other MODULE.bazel changes.
    return _module_inputs(directory, previous, spec["crate_hub"]) != _module_inputs(
        directory, tag, spec["crate_hub"]
    )


def main():
    if len(sys.argv) != 4:
        sys.exit("usage: binaries_changed.py <binary> <previous-tag> <tag>")
    binary, previous, tag = sys.argv[1:]
    if binary not in BINARIES:
        sys.exit(
            "unknown binary: {} (expected one of {})".format(
                binary, ", ".join(sorted(BINARIES))
            )
        )
    print("true" if changed(binary, previous, tag) else "false")


if __name__ == "__main__":
    main()
