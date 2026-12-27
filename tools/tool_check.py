"""Exercises the portable Apple tools in the execution environment."""

import os
import plistlib
import tempfile

import codesigningtool
import environment_plist
import plist_compiler
import provisioning_profile_tool


def _der(tag, content):
    length = len(content)
    if length < 0x80:
        encoded_length = bytes([length])
    else:
        length_bytes = length.to_bytes((length.bit_length() + 7) // 8, "big")
        encoded_length = bytes([0x80 | len(length_bytes)]) + length_bytes
    return bytes([tag]) + encoded_length + content


def _cms_profile(payload, constructed_octets=False):
    signed_data_oid = bytes.fromhex("2a864886f70d010702")
    data_oid = bytes.fromhex("2a864886f70d010701")
    if constructed_octets:
        middle = len(payload) // 2
        econtent = _der(
            0x24,
            _der(0x04, payload[:middle]) + _der(0x04, payload[middle:]),
        )
    else:
        econtent = _der(0x04, payload)
    encap_content_info = _der(0x30, _der(0x06, data_oid) + _der(0xA0, econtent))
    signed_data = _der(
        0x30,
        _der(0x02, b"\x01") +
        _der(0x31, b"") +
        encap_content_info +
        _der(0x31, b""),
    )
    return _der(
        0x30,
        _der(0x06, signed_data_oid) + _der(0xA0, signed_data),
    )


def _check_provisioning_profile_tool(workdir):
    profile_data = {
        "AppIDName": "ToolCheck",
        "ApplicationIdentifierPrefix": ["TEAM123456"],
        "CreationDate": "2026-01-01T00:00:00Z",
        "DeveloperCertificates": [b"not extracted"],
        "Entitlements": {
            "application-identifier": "TEAM123456.com.example.app",
            "get-task-allow": True,
        },
        "ExpirationDate": "2036-01-01T00:00:00Z",
        "Name": "ToolCheck Profile",
        "Platform": ["iOS"],
        "TeamIdentifier": ["TEAM123456"],
        "TeamName": "ToolCheck Team",
        "TimeToLive": 3650,
        "UUID": "00000000-0000-0000-0000-000000000001",
        "Version": 1,
    }
    payload = plistlib.dumps(profile_data, fmt=plistlib.FMT_XML)

    cases = {
        "xml": payload,
        "cms": _cms_profile(payload),
        "cms-chunked": _cms_profile(payload, constructed_octets=True),
    }
    for name, profile_bytes in cases.items():
        profile_path = os.path.join(workdir, name + ".mobileprovision")
        entitlements_path = os.path.join(workdir, name + ".entitlements")
        metadata_path = os.path.join(workdir, name + ".metadata")
        with open(profile_path, "wb") as profile_file:
            profile_file.write(profile_bytes)
        provisioning_profile_tool.ProvisioningProfileTool({
            "target": "//:test",
            "provisioning_profile": profile_path,
            "entitlements": entitlements_path,
            "profile_metadata": metadata_path,
        }).run()
        with open(entitlements_path, "rb") as entitlements_file:
            assert plistlib.load(entitlements_file) == profile_data["Entitlements"], name
        with open(metadata_path, "rb") as metadata_file:
            metadata = plistlib.load(metadata_file)
        assert metadata["UUID"] == profile_data["UUID"], name
        assert metadata["Entitlements"] == profile_data["Entitlements"], name
        assert "DeveloperCertificates" not in metadata, name

    invalid_path = os.path.join(workdir, "invalid.mobileprovision")
    with open(invalid_path, "wb") as profile_file:
        profile_file.write(b"not a provisioning profile")
    try:
        provisioning_profile_tool.ProvisioningProfileTool({
            "target": "//:test",
            "provisioning_profile": invalid_path,
        }).run()
        raise AssertionError("invalid profile was accepted")
    except provisioning_profile_tool.ProvisioningProfileToolError:
        pass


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

    _check_provisioning_profile_tool(workdir)

    assert codesigningtool.main(["--directory_to_sign", os.path.join(workdir, "App.app")]) == 0

    print("portable Apple tools OK")


if __name__ == "__main__":
    main()
