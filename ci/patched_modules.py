#!/usr/bin/env python3
"""Packages patched copies of the modules that this repo overrides.

For every module with patches under `patches/<module>/`, the pinned version is
read from `MODULE.bazel`, the module archive is downloaded from the Bazel
Central Registry, the patches are applied, and a deterministic
`<module>-<version>-xapple.tar.gz` is written. The release workflow attaches
those archives (and the printed `archive_override` snippet) to the release so
consumers can use them instead of vendoring patches.

Usage:
    ci/patched_modules.py --tag v0.0.12 [--output-dir dist]
                          [--url-template URL]

The default URL template points at this repository's GitHub release assets;
pass a `file://.../{file}` template to test the result locally.
"""

import argparse
import base64
import gzip
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import urllib.request

BCR_SOURCE = "https://bcr.bazel.build/modules/{name}/{version}/source.json"
DEFAULT_URL_TEMPLATE = (
    "https://github.com/christian-belloni/rules_xapple_toolchains/"
    "releases/download/{tag}/{file}"
)

# Modules whose patches are applied by source repository rules inside
# rules_xapple_toolchains rather than as BCR module overrides.
SOURCE_PATCHED_MODULES = {"open_apple_macros"}


def module_version(module_file, name):
    pattern = re.compile(
        r'bazel_dep\(\s*name\s*=\s*"%s"\s*,\s*version\s*=\s*"([^"]+)"' % re.escape(name)
    )
    with open(module_file, encoding="utf-8") as lines:
        for line in lines:
            match = pattern.search(line)
            if match:
                return match.group(1)
    return None


def module_info(name, version):
    """Returns (url, strip_prefix) for a registry module."""
    with urllib.request.urlopen(BCR_SOURCE.format(name=name, version=version)) as response:
        source = json.load(response)
    return source["url"], source.get("strip_prefix", "")


def patched_archive(module_dir, name, version, output_dir):
    url, strip_prefix = module_info(name, version)
    with tempfile.TemporaryDirectory() as work:
        archive = os.path.join(work, "source.tar.gz")
        urllib.request.urlretrieve(url, archive)
        extracted = os.path.join(work, "extracted")
        os.makedirs(extracted)
        with tarfile.open(archive) as tar:
            tar.extractall(extracted, filter="data")
        root = os.path.join(extracted, strip_prefix) if strip_prefix else extracted

        patch_dir = os.path.join(module_dir, name)
        patches = sorted(
            os.path.join(patch_dir, patch)
            for patch in os.listdir(patch_dir)
            if patch.endswith(".patch")
        )
        for patch in patches:
            subprocess.run(
                ["patch", "-p1", "-s", "-i", os.path.abspath(patch)],
                cwd=root,
                check=True,
            )

        prefix = "%s-%s-xapple" % (name, version)
        staging = os.path.join(work, "staging")
        os.makedirs(staging)
        shutil.move(root, os.path.join(staging, prefix))
        output = os.path.join(output_dir, prefix + ".tar.gz")
        write_deterministic_tar(os.path.join(staging, prefix), prefix, output)
    return output


def write_deterministic_tar(source, prefix, output):
    """Writes `source` as `<prefix>/...` with fixed metadata, gzip without a
    timestamp, so the same tree always produces the same bytes."""

    def entries(directory, arcname):
        for name in sorted(os.listdir(directory)):
            path = os.path.join(directory, name)
            child = arcname + "/" + name
            yield path, child
            if os.path.isdir(path) and not os.path.islink(path):
                yield from entries(path, child)

    with open(output, "wb") as raw:
        with gzip.GzipFile(filename="", mode="wb", fileobj=raw, mtime=0, compresslevel=9) as gz:
            with tarfile.open(fileobj=gz, mode="w", format=tarfile.PAX_FORMAT) as tar:
                for path, arcname in [(source, prefix)] + list(entries(source, prefix)):
                    info = tar.gettarinfo(path, arcname=arcname)
                    info.mtime = 0
                    info.uid = 0
                    info.gid = 0
                    info.uname = ""
                    info.gname = ""
                    if info.isfile():
                        with open(path, "rb") as content:
                            tar.addfile(info, content)
                    else:
                        tar.addfile(info)


def integrity(path):
    with open(path, "rb") as archive:
        digest = hashlib.sha256(archive.read()).digest()
    return "sha256-" + base64.b64encode(digest).decode()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tag", required=True, help="release tag, e.g. v0.0.12")
    parser.add_argument("--output-dir", default="dist")
    parser.add_argument(
        "--url-template",
        default=DEFAULT_URL_TEMPLATE,
        help="URL template with {tag} and {file} placeholders",
    )
    parser.add_argument("--module-file", default="MODULE.bazel")
    parser.add_argument("--patches-dir", default="patches")
    parser.add_argument(
        "--snippet",
        default="",
        help="write the archive_override snippet here instead of stdout",
    )
    args = parser.parse_args()

    os.makedirs(args.output_dir, exist_ok=True)
    names = sorted(
        name
        for name in os.listdir(args.patches_dir)
        if os.path.isdir(os.path.join(args.patches_dir, name))
        and any(
            patch.endswith(".patch")
            for patch in os.listdir(os.path.join(args.patches_dir, name))
        )
    )

    blocks = []
    for name in names:
        if name in SOURCE_PATCHED_MODULES:
            print("skipping %s (patched by a source repository rule)" % name, file=sys.stderr)
            continue
        version = module_version(args.module_file, name)
        if not version:
            sys.exit("%s is patched but has no bazel_dep in %s" % (name, args.module_file))
        archive = patched_archive(args.patches_dir, name, version, args.output_dir)
        file_name = os.path.basename(archive)
        print("packaged %s" % archive, file=sys.stderr)
        blocks.append(
            "archive_override(\n"
            '    module_name = "%s",\n'
            '    urls = ["%s"],\n'
            '    strip_prefix = "%s",\n'
            '    integrity = "%s",\n'
            ")\n"
            % (
                name,
                args.url_template.format(tag=args.tag, file=file_name),
                file_name[: -len(".tar.gz")],
                integrity(archive),
            )
        )

    snippet = "\n".join(blocks)
    if args.snippet:
        with open(args.snippet, "w", encoding="utf-8") as out:
            out.write(snippet)
    else:
        print(snippet)


if __name__ == "__main__":
    main()
