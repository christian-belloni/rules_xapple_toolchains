"""Compiles .plist and .strings resources without Xcode's plutil.

rules_apple's compile_plist action normally shells out to macOS's `plutil`
to convert plist resources into binary property lists. This tool replaces
that with Python's plistlib so the action works on Linux executors too.

- `.plist` files are read with plistlib (XML or binary) and written as
  binary plists. A file plistlib cannot parse is copied verbatim with a
  warning instead of invoking a host-only tool.
- `.strings` files are copied verbatim: they are old-style strings
  dictionaries that Foundation loads directly, matching non-opt rules_apple
  output.
"""

import argparse
import plistlib
import shutil
import sys


def compile_plist(input_path, output_path):
    if input_path.endswith(".strings"):
        shutil.copyfile(input_path, output_path)
        return

    try:
        with open(input_path, "rb") as source:
            contents = plistlib.load(source)
    except Exception as error:
        print(
            "plist_compiler: warning: %s is not an XML/binary plist (%s); copying verbatim"
            % (input_path, error),
            file=sys.stderr,
        )
        shutil.copyfile(input_path, output_path)
        return

    with open(output_path, "wb") as output:
        plistlib.dump(contents, output, fmt=plistlib.FMT_BINARY)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input")
    parser.add_argument("output")
    args = parser.parse_args(argv)
    compile_plist(args.input, args.output)
    return 0


if __name__ == "__main__":
    sys.exit(main())
