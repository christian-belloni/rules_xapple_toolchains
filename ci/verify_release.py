#!/usr/bin/env python3
"""Verifies the integrity advertised in a release's notes against its assets.

The release notes carry an installation snippet with `integrity = "sha256-..."`
and `urls = [...]` for the source archive. Re-cutting a tag without refreshing
the notes leaves a wrong integrity there, so this checks it:

    ci/verify_release.py v0.0.15
"""

import argparse
import base64
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag", help="release tag, e.g. v0.0.15")
    parser.add_argument("--repo", default="christian-belloni/rules_xapple_toolchains")
    args = parser.parse_args()

    view = subprocess.run(
        ["gh", "release", "view", args.tag, "--repo", args.repo, "--json", "body,assets"],
        check=True,
        capture_output=True,
        text=True,
    )
    release = json.loads(view.stdout)
    body = release["body"]
    assets = {asset["name"] for asset in release["assets"]}

    integrity = re.search(r'integrity = "sha256-([^"]+)"', body)
    url = re.search(r'urls = \["([^"]+)"\]', body)
    if not integrity or not url:
        sys.exit("no installation snippet found in the release notes")
    name = url.group(1).rsplit("/", 1)[-1]
    if name not in assets:
        sys.exit("%s is not attached to %s" % (name, args.tag))

    with tempfile.TemporaryDirectory() as directory:
        subprocess.run(
            [
                "gh", "release", "download", args.tag,
                "--repo", args.repo,
                "--pattern", name,
                "--dir", directory,
            ],
            check=True,
        )
        with open(os.path.join(directory, name), "rb") as archive:
            digest = hashlib.sha256(archive.read()).digest()
    actual = base64.b64encode(digest).decode()
    if actual != integrity.group(1):
        sys.exit(
            "integrity mismatch for %s: notes sha256-%s, asset sha256-%s"
            % (name, integrity.group(1), actual)
        )
    print("%s: integrity matches" % name)


if __name__ == "__main__":
    main()
