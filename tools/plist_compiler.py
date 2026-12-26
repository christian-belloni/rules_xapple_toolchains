"""Compiles .plist and .strings resources without Xcode's plutil.

rules_apple's compile_plist action normally shells out to macOS's `plutil`
to convert plist resources into binary property lists. This tool replaces
that with Python's plistlib so the action works on Linux executors too.

- `.plist` files are read with plistlib (XML or binary), JSON, or the
  old-style (OpenStep) plist syntax, and written as binary plists.
- `.strings` files are copied verbatim: they are old-style strings
  dictionaries that Foundation loads directly, matching non-opt rules_apple
  output.
"""

import argparse
import json
import plistlib
import shutil
import sys

_OLD_STYLE_ESCAPES = {
    "a": "\a",
    "b": "\b",
    "f": "\f",
    "n": "\n",
    "r": "\r",
    "t": "\t",
    "v": "\v",
    "\\": "\\",
    '"': '"',
    "'": "'",
}


def parse_old_style_plist(text):
    """Parses an old-style (OpenStep) property list or .strings file."""
    pos = 0
    length = len(text)

    def skip():
        nonlocal pos
        while pos < length:
            if text[pos].isspace():
                pos += 1
            elif text.startswith("//", pos):
                newline = text.find("\n", pos)
                pos = length if newline == -1 else newline + 1
            elif text.startswith("/*", pos):
                end = text.find("*/", pos + 2)
                if end == -1:
                    raise ValueError("unterminated comment")
                pos = end + 2
            else:
                break

    def quoted():
        nonlocal pos
        quote = text[pos]
        pos += 1
        out = []
        while pos < length:
            ch = text[pos]
            pos += 1
            if ch == quote:
                return "".join(out)
            if ch != "\\":
                out.append(ch)
                continue
            if pos >= length:
                raise ValueError("unterminated escape")
            esc = text[pos]
            pos += 1
            if esc in _OLD_STYLE_ESCAPES:
                out.append(_OLD_STYLE_ESCAPES[esc])
            elif esc in "01234567":
                digits = esc
                while len(digits) < 3 and pos < length and text[pos] in "01234567":
                    digits += text[pos]
                    pos += 1
                out.append(chr(int(digits, 8)))
            elif esc in ("U", "u"):
                digits = text[pos:pos + 4]
                if len(digits) != 4 or any(
                    ch not in "0123456789abcdefABCDEF" for ch in digits
                ):
                    raise ValueError("invalid unicode escape")
                pos += 4
                out.append(chr(int(digits, 16)))
            else:
                out.append(esc)
        raise ValueError("unterminated string")

    def string():
        nonlocal pos
        skip()
        if pos >= length:
            raise ValueError("unexpected end of input")
        if text[pos] in "\"'":
            return quoted()
        start = pos
        while (
            pos < length
            and not text[pos].isspace()
            and text[pos] not in "=;(),{}<>\"'"
        ):
            pos += 1
        if start == pos:
            raise ValueError("expected string at offset %d" % pos)
        return text[start:pos]

    def data():
        nonlocal pos
        end = text.find(">", pos + 1)
        if end == -1:
            raise ValueError("unterminated data")
        digits = "".join(text[pos + 1:end].split())
        pos = end + 1
        return bytes.fromhex(digits)

    def value():
        nonlocal pos
        skip()
        if pos >= length:
            raise ValueError("unexpected end of input")
        if text[pos] == "{":
            return dictionary(braced=True)
        if text[pos] == "(":
            return array()
        if text[pos] == "<":
            return data()
        return string()

    def dictionary(braced):
        nonlocal pos
        if braced:
            pos += 1
        result = {}
        while True:
            skip()
            if pos >= length:
                if braced:
                    raise ValueError("unterminated dictionary")
                return result
            if braced and text[pos] == "}":
                pos += 1
                return result
            if text[pos] == ";":
                pos += 1
                continue
            key = string()
            skip()
            if pos >= length or text[pos] != "=":
                raise ValueError("expected '=' after key %r" % key)
            pos += 1
            result[key] = value()
            skip()
            if pos < length and text[pos] == ";":
                pos += 1

    def array():
        nonlocal pos
        pos += 1
        result = []
        while True:
            skip()
            if pos >= length:
                raise ValueError("unterminated array")
            if text[pos] == ")":
                pos += 1
                return result
            if text[pos] == ",":
                pos += 1
                continue
            result.append(value())
            skip()
            if pos < length and text[pos] == ",":
                pos += 1

    skip()
    if pos >= length:
        return {}
    if text[pos] == "{":
        result = dictionary(braced=True)
    elif text[pos] == "(":
        result = array()
    elif text[pos] == "<":
        result = data()
    else:
        # Top-level key = value; entries, as in .strings files.
        result = dictionary(braced=False)
    skip()
    if pos != length:
        raise ValueError("trailing data at offset %d" % pos)
    return result


def parse_plist_bytes(byte_content):
    """Parses XML, binary, JSON or old-style (OpenStep) plist bytes."""
    try:
        return plistlib.loads(byte_content)
    except Exception:
        pass
    stripped = byte_content.lstrip()
    if stripped.startswith(b"\xef\xbb\xbf"):
        stripped = stripped[3:].lstrip()
    if not stripped:
        return {}
    try:
        return plistlib.loads(stripped)
    except Exception:
        pass
    if stripped.startswith(b"<"):
        try:
            return plistlib.loads(
                b'<?xml version="1.0" encoding="UTF-8"?>\n' + stripped
            )
        except Exception:
            pass
    if byte_content.startswith((b"\xff\xfe", b"\xfe\xff")):
        text = byte_content.decode("utf-16")
    else:
        text = byte_content.decode("utf-8-sig")
    if not text.strip():
        return {}
    try:
        return json.loads(text)
    except Exception:
        pass
    return parse_old_style_plist(text)


def compile_plist(input_path, output_path):
    if input_path.endswith(".strings"):
        shutil.copyfile(input_path, output_path)
        return

    try:
        with open(input_path, "rb") as source:
            contents = parse_plist_bytes(source.read())
    except Exception as error:
        print(
            "plist_compiler: warning: %s is not a supported plist (%s); copying verbatim"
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
