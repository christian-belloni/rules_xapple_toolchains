#!/usr/bin/env python3
"""Builds and packages xctoolrunner for one platform triple.

Used by the release workflow's binaries job:

    python3 ci/build_binaries.py \
        --triple aarch64-apple-darwin \
        --platform "" \
        --tag v0.0.14 \
        --dist dist

The platform flags are split with shlex, so a value such as
"--platforms=//platforms:macos_x86_64 --extra_toolchains=@llvm//toolchain:all"
becomes separate arguments.
"""

import argparse
import os
import shlex
import subprocess
import sys
import tarfile

BINARY = "xctoolrunner"
DEFAULT_TARGET = "//tools/crates/xctoolrunner:xctoolrunner"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--triple", required=True, help="release triple, e.g. aarch64-apple-darwin")
    parser.add_argument("--platform", default="", help="extra flags for bazel build")
    parser.add_argument("--tag", required=True, help="release tag, e.g. v0.0.14")
    parser.add_argument("--dist", default="dist", help="output directory")
    parser.add_argument("--target", default=DEFAULT_TARGET)
    parser.add_argument("--license", default="LICENSE")
    args = parser.parse_args()

    version = args.tag[1:] if args.tag.startswith("v") else args.tag

    subprocess.run(
        ["bazel", "build", "-c", "opt", args.target] + shlex.split(args.platform),
        check=True,
    )

    # Windows binaries carry an .exe suffix; the archive member keeps it.
    binary = BINARY + (".exe" if "windows" in args.triple else "")
    built = os.path.join("bazel-bin", "tools/crates/xctoolrunner", binary)
    if not os.path.exists(built):
        sys.exit("built binary not found: %s" % built)
    if not os.path.exists(args.license):
        sys.exit("license file not found: %s" % args.license)

    os.makedirs(args.dist, exist_ok=True)
    archive = os.path.join(
        args.dist, "%s-%s-%s.tar.gz" % (BINARY, version, args.triple)
    )
    with tarfile.open(archive, "w:gz") as tar:
        tar.add(args.license)
        tar.add(built, arcname=binary)
    print(archive)


if __name__ == "__main__":
    main()
