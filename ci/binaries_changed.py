#!/usr/bin/env python3
"""Prints whether xctoolrunner's prebuilt binary must be rebuilt between revisions.

The release workflow uses this to reuse the previous release's binaries when
nothing that affects the compiled tool changed.
"""

import subprocess
import sys

# Per binary: the crate hub declared in MODULE.bazel, the inputs that change
# the binary, and the files that only wire it into a toolchain (compared
# without load statements).
BINARIES = {
    "xctoolrunner": {
        "crate_hub": "xapple_crates",
        "paths": [
            "xapple_tools/Cargo.lock",
            "xapple_tools/Cargo.toml",
            "xapple_tools/crates",
        ],
        "load_insensitive": {
            "tools/prebuilt_tools.bzl": None,
        },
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


def _without_loads(directory, revision, path, legacy=None):
    for candidate in [path, legacy]:
        if not candidate:
            continue
        result = _git(["show", f"{revision}:{candidate}"], directory)
        if result.returncode == 0:
            return "\n".join(
                line
                for line in result.stdout.decode().splitlines()
                if not line.startswith("load(")
            )
    return None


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
    load_insensitive = spec["load_insensitive"]
    paths = [path for path in spec["paths"] if path not in load_insensitive]
    if (
        _git(["diff", "--quiet", previous, tag, "--", *paths], directory).returncode
        != 0
    ):
        return True
    for path, legacy in load_insensitive.items():
        if _without_loads(directory, previous, path, legacy) != _without_loads(
            directory, tag, path, legacy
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
