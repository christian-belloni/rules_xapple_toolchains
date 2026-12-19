"""Generates the bundle environment plist without Xcode.

rules_apple's implementation shells out to `xcrun`, `xcodebuild`, `sw_vers`
and `PlistBuddy`. Everything it records is metadata about the Xcode/SDK pair,
the compiler and the machine that built the bundle. We take the platform and
SDK version from the `--platform` argument (for example `macosx27.2`) and
record placeholders for the values that normally come from Xcode. The SDK
metadata will replace the placeholders once the SDK repository is wired in.
"""

import argparse
import plistlib
import re
import sys


def _parse_platform(platform):
    match = re.match(r"^([a-z]+?)((?:[0-9]+\.)*[0-9]+)$", platform)
    if not match:
        return platform, ""
    return match.group(1), match.group(2)


def _xcode_version_number(sdk_version):
    # Xcode 27.2 -> 2720, matching environment_plist.sh's %02d%d%d format.
    parts = [int(p) for p in sdk_version.split(".") if p.isdigit()]
    parts = (parts + [0, 0, 0])[:3]
    return "%02d%d%d" % (parts[0], parts[1], parts[2])


def main(argv):
    parser = argparse.ArgumentParser()
    parser.add_argument("--platform", required=True)
    parser.add_argument("--output", required=True)
    args, _ = parser.parse_known_args(argv)

    platform, sdk_version = _parse_platform(args.platform)
    contents = {
        "BuildMachineOSBuild": "",
        "DTCompiler": "com.apple.compilers.llvm.clang.1_0",
        "DTPlatformBuild": "",
        "DTPlatformVersion": sdk_version,
        "DTSDKBuild": "",
        "DTXcode": _xcode_version_number(sdk_version),
        "DTXcodeBuild": "",
    }

    with open(args.output, "wb") as output:
        plistlib.dump(contents, output, fmt=plistlib.FMT_BINARY)

    # Keep the platform visible in the action log.
    print("environment_plist: wrote %s for %s" % (args.output, platform))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
