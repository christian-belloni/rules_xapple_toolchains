#!/usr/bin/env python3
"""Prints the release binary platform matrix as JSON.

One entry per supported triple: the runner, the extra Bazel flags for that
triple and the release triple. Entries with `"skip": true` are ignored by the
workflow (GitHub rejects an empty matrix include).
"""

import json

PLATFORMS = [
    {
        "os": "macos-latest",
        "platform": "",
        "triple": "aarch64-apple-darwin",
    },
    {
        "os": "macos-latest",
        "platform": "--platforms=//platforms:macos_x86_64",
        "triple": "x86_64-apple-darwin",
    },
    {
        "os": "ubuntu-24.04-arm",
        "platform": "--platforms=@rules_rs//rs/platforms:aarch64-unknown-linux-musl",
        "triple": "aarch64-unknown-linux-musl",
    },
    {
        "os": "ubuntu-latest",
        "platform": "--platforms=@rules_rs//rs/platforms:x86_64-unknown-linux-musl",
        "triple": "x86_64-unknown-linux-musl",
    },
    {
        # Cross-compiled on a linux runner: macOS runners are the scarce ones.
        "os": "ubuntu-latest",
        "platform": (
            "--platforms=@rules_rs//rs/platforms:x86_64-pc-windows-gnullvm "
            "--extra_toolchains=@llvm//toolchain:all "
            "--@rules_rust//rust/settings:experimental_use_cc_common_link=True"
        ),
        "triple": "x86_64-pc-windows-gnullvm",
    },
]


def main():
    print(json.dumps(PLATFORMS, separators=(",", ":")))


if __name__ == "__main__":
    main()
