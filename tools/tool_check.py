"""Exercises the portable Apple tools in the execution environment."""

import os
import plistlib
import tempfile

import codesigningtool
import environment_plist
import plist_compiler


def main():
    workdir = tempfile.mkdtemp()

    output = os.path.join(workdir, "environment.plist")
    environment_plist.main(["--platform=macosx27.2", "--output", output])
    with open(output, "rb") as output_file:
        contents = plistlib.load(output_file)
    assert contents["DTPlatformVersion"] == "27.2", contents
    assert contents["DTXcode"] == "2720", contents
    assert contents["DTCompiler"].startswith("com.apple.compilers.llvm.clang"), contents

    xml_input = os.path.join(workdir, "Extra.plist")
    binary_output = os.path.join(workdir, "Extra.binary.plist")
    with open(xml_input, "wb") as plist_file:
        plistlib.dump({"Feature": True}, plist_file, fmt=plistlib.FMT_XML)
    plist_compiler.compile_plist(xml_input, binary_output)
    with open(binary_output, "rb") as plist_file:
        assert plist_file.read(6) == b"bplist", "compiled plist is not binary"
    with open(binary_output, "rb") as plist_file:
        assert plistlib.load(plist_file) == {"Feature": True}

    strings_input = os.path.join(workdir, "Localizable.strings")
    strings_output = os.path.join(workdir, "Localizable.out.strings")
    with open(strings_input, "w") as strings_file:
        strings_file.write('"hello" = "Hello";\n')
    plist_compiler.compile_plist(strings_input, strings_output)
    with open(strings_input, "rb") as original, open(strings_output, "rb") as copied:
        assert original.read() == copied.read(), "strings file changed"

    # Formats plutil accepted, but plistlib alone does not parse directly.
    parser_cases = {
        "empty.plist": (b"  \n", {}),
        "leading_xml.plist": (
            b'\n  <?xml version="1.0"?>'
            b'<plist version="1.0"><dict><key>a</key><string>b</string></dict></plist>',
            {"a": "b"},
        ),
        "json.plist": (b'{"a": 1, "b": true}', {"a": 1, "b": True}),
        "old_style.plist": (b'{ a = "b"; }', {"a": "b"}),
        "strings_style.plist": (b'"a" = "b";\n', {"a": "b"}),
    }
    for name, (data, expected) in parser_cases.items():
        assert plist_compiler.parse_plist_bytes(data) == expected, name
    legacy_input = os.path.join(workdir, "Legacy.plist")
    legacy_output = os.path.join(workdir, "Legacy.binary.plist")
    with open(legacy_input, "wb") as plist_file:
        plist_file.write(b'{ key = "value"; }')
    plist_compiler.compile_plist(legacy_input, legacy_output)
    with open(legacy_output, "rb") as plist_file:
        assert plist_file.read(6) == b"bplist", "legacy plist is not binary"
    with open(legacy_output, "rb") as plist_file:
        assert plistlib.load(plist_file) == {"key": "value"}

    assert codesigningtool.main(["--directory_to_sign", os.path.join(workdir, "App.app")]) == 0

    print("portable Apple tools OK")


if __name__ == "__main__":
    main()
