"""Generates the asset catalog ladder used by the macos_application examples.

Run from this directory: python3 make_catalogs.py
"""

import json
import os
import struct
import zlib


def png(width, height, rgba):
    raw = b"".join(b"\x00" + bytes(rgba) * width for _ in range(height))

    def chunk(tag, data):
        return (
            struct.pack(">I", len(data))
            + tag
            + data
            + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
        )

    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def catalog(root, children):
    os.makedirs(root, exist_ok=True)
    with open(os.path.join(root, "Contents.json"), "w") as f:
        json.dump({"info": {"author": "xcode", "version": 1}}, f, indent=2)
    for name, entries in children.items():
        path = os.path.join(root, name)
        os.makedirs(path, exist_ok=True)
        with open(os.path.join(path, "Contents.json"), "w") as f:
            json.dump(entries, f, indent=2)


def imageset(root, name, images):
    """images: list of (filename, scale, appearance_or_None)."""
    entries = []
    for filename, scale, appearance in images:
        entry = {"filename": filename, "idiom": "universal", "scale": scale}
        if appearance:
            entry["appearances"] = [{"appearance": "luminosity", "value": appearance}]
        entries.append(entry)
    catalog_entries = {"images": entries, "info": {"author": "xcode", "version": 1}}
    path = os.path.join(root, name)
    os.makedirs(path, exist_ok=True)
    with open(os.path.join(path, "Contents.json"), "w") as f:
        json.dump(catalog_entries, f, indent=2)
    for filename, scale, _ in images:
        factor = int(scale.rstrip("x"))
        with open(os.path.join(path, filename), "wb") as f:
            f.write(png(4 * factor, 4 * factor, (30, 160, 220, 255)))


def colorset(root, name, color):
    entry = {
        "colors": [{"color": {"color-space": "srgb", "components": color}, "idiom": "universal"}],
        "info": {"author": "xcode", "version": 1},
    }
    path = os.path.join(root, name)
    os.makedirs(path, exist_ok=True)
    with open(os.path.join(path, "Contents.json"), "w") as f:
        json.dump(entry, f, indent=2)


def appiconset(root, name):
    os.makedirs(os.path.join(root, name), exist_ok=True)
    entries = []
    sizes = [16, 32, 128, 256, 512]
    for size in sizes:
        for scale in (1, 2):
            filename = "icon-%dx%d@%dx.png" % (size, size, scale)
            entries.append(
                {
                    "filename": filename,
                    "idiom": "mac",
                    "scale": "%dx" % scale,
                    "size": "%dx%d" % (size, size),
                }
            )
            with open(os.path.join(root, name, filename), "wb") as f:
                f.write(png(size * scale, size * scale, (220, 90, 40, 255)))
    catalog_entries = {"images": entries, "info": {"author": "xcode", "version": 1}}
    with open(os.path.join(root, name, "Contents.json"), "w") as f:
        json.dump(catalog_entries, f, indent=2)


def main():
    here = os.path.dirname(os.path.abspath(__file__))

    images = os.path.join(here, "Images.xcassets")
    catalog(images, {})
    imageset(images, "Image.imageset", [("Image.png", "1x", None)])

    scales = os.path.join(here, "ImagesScales.xcassets")
    catalog(scales, {})
    imageset(
        scales,
        "Scaled.imageset",
        [("Scaled-1x.png", "1x", None), ("Scaled-2x.png", "2x", None)],
    )

    colors = os.path.join(here, "Colors.xcassets")
    catalog(colors, {})
    colorset(
        colors,
        "AccentColor.colorset",
        {"alpha": "1.000", "blue": "0.300", "green": "0.500", "red": "0.700"},
    )

    icons = os.path.join(here, "AppIcons.xcassets")
    catalog(icons, {})
    appiconset(icons, "AppIcon.appiconset")

    appearances = os.path.join(here, "Appearances.xcassets")
    catalog(appearances, {})
    imageset(
        appearances,
        "Adaptive.imageset",
        [("Adaptive.png", "1x", None), ("Adaptive-dark.png", "1x", "dark")],
    )

    print("catalogs written")


if __name__ == "__main__":
    main()
