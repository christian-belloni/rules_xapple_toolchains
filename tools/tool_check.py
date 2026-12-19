"""Exercises the portable Apple tools in the execution environment."""

import os
import plistlib
import tempfile

import codesigningtool
import environment_plist


def main():
    workdir = tempfile.mkdtemp()

    output = os.path.join(workdir, "environment.plist")
    environment_plist.main(["--platform=macosx27.2", "--output", output])
    with open(output, "rb") as output_file:
        contents = plistlib.load(output_file)
    assert contents["DTPlatformVersion"] == "27.2", contents
    assert contents["DTXcode"] == "2720", contents
    assert contents["DTCompiler"].startswith("com.apple.compilers.llvm.clang"), contents

    assert codesigningtool.main(["--directory_to_sign", os.path.join(workdir, "App.app")]) == 0

    print("portable Apple tools OK")


if __name__ == "__main__":
    main()
