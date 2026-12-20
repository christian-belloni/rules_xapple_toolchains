# actool / Assets.car observations

Black-box observations from archives produced by Xcode 27.2 `actool` on the
fixtures in `xapple_tools/fixtures/actool`. No Apple binaries were inspected;
everything below comes from parsing the produced files and differential
experiments. The Rust writer in `xapple_tools/crates/actool` is validated
against macOS `assetutil` and CoreUI's private `CUICatalog`.

## BOM container (big-endian)

- 32-byte header: `BOMStore`, version (1), declared block count, block table
  offset/length, vars offset/length. Zero padding follows; the first block
  starts at offset 512.
- Block table: `u32 count`, then `count * (address u32, length u32)`, then a
  20-byte freelist trailer (zeros in CoreUI output). Block id = position.
- Vars: `u32 count`, then `(block id u32, name length u8, name)`.
- Known vars: `CARHEADER`, `RENDITIONS`, `FACETKEYS`, `APPEARANCEKEYS`,
  `KEYFORMAT`, `EXTENDED_METADATA`, `BITMAPKEYS`, `LOCALIZATIONKEYS`.

## Trees (B+ trees)

Descriptor block:

```
magic "tree" (4)
version u32 (1)
child block id u32          # root node
node size u32               # 4096 typical, 1024 for BITMAPKEYS
path count u32              # leaf entries
flags u8                    # 0 = keys are block ids, 1 = inline keys
u32 0
u32 key length hint         # 16 for rendition keys, name length for FACETKEYS,
                            # 0 for inline-key trees
```

Node block:

```
is_leaf u16                 # 1 for leaf
count u16
forward u32                 # next leaf / sibling
backward u32
count * (value block id u32, key block id u32)
```

- Nodes are zero padded to the declared node size. CoreUI reports "No
  rendition tree found" for a tightly packed small leaf, so the padding is
  load-bearing even for single-leaf trees.
- Branch nodes are followed through their first value; leaves through
  `forward`.
- `RENDITIONS.path_count` equals the number of renditions (`1` for a single
  1x image, `2` for a 1x+2x pair, `13` for the app icon set).
- `BITMAPKEYS` uses inline keys (flags = 1).

## Rendition key blocks

A rendition key is one little-endian `u16` per `KEYFORMAT` token.

`KEYFORMAT` (`tmfk`) is `u32 token count`, then the attribute ids. For
ordinary image sets the order is `7, 13, 1, 2, 3, 17, 11, 12` = appearance,
localization, element, part, size, identifier, layer, scale; `assetutil`
names these `kCRThemeAppearanceName` ... `kCRThemeScaleName`. The 16-byte key
of the `Image` fixture is
`00 00 00 00 55 00 b5 00 00 00 7a 8d 00 00 01 00`, i.e. element `0x55`,
part `0xb5`, identifier `0x8d7a`, scale 1.

`FACETKEYS` maps the asset name string to
`u16 hotSpotX, u16 hotSpotY, u16 pairCount, (u16 attribute, u16 value)*`.
For `Image` that is hot spot (0,0) and pairs `(1, 0x55)`, `(2, 0xb5)`,
`(17, 0x8d7a)`; the scale token is not part of the facet.

The identifier token is a 16-bit value per asset name (`Image` = `0x8d7a`,
`AccentColor` = `0x4fc3`, `Scaled` = `0x91ef`, `AppIcon` = `0x1ac1`). No
standard hash tested so far reproduces it (CFString, FNV, Murmur, Jenkins,
CRC, Adler and simple polynomial variants all differ). CoreUI only requires
the rendition key and `FACETKEYS` to agree, so the writer uses a documented
placeholder until the real scheme is known.

## BITMAPKEYS

Tree keys are inline `u32` identifier tokens. For ordinary images each value
is 48 bytes:

```
u32 1, u32 0, u32 36, u32 8,
u32 0xffffffff, u32 1, u32 0xffffffff, u32 0xffffffff,
u32 1, u32 0xffffffff, u32 1, u32 scaleMask
```

`scaleMask` is `1 << scale` for every scale present (1x = 2, 1x+2x = 6).
`assetutil --validate-file` rejects an archive with a missing bitmap index or
a zeroed value, although CoreUI still renders the image without it.

## Rendition records (`ISTC`)

Little-endian. The fixed header is 184 bytes:

| Offset | Field |
| --- | --- |
| 0 | `ISTC` magic |
| 4 | version (1) |
| 8 | rendition flags (`0x10` for bitmaps, 0 for colors) |
| 12 | width |
| 16 | height |
| 20 | scale * 100 |
| 24 | pixel format (`BGRA`, ...) |
| 28 | color space id (1 = sRGB) |
| 32 | modification date |
| 36 | layout `u16` (12 = one-part image, 1009 = color) |
| 38 | reserved `u16` |
| 40 | 128-byte NUL-padded source name (`Image.png`) |
| 168 | info list length |
| 172 | 1 |
| 176 | 0 |
| 180 | payload length |

The info list is `(tag u32, length u32, payload)*` with payloads padded to
four bytes. Observed tags: `0x3E9` slices (`1, x, y, w, h`), `0x3EB` metrics
(`1, t, l, b, r, w, h`), `0x3EC` composition (`blendMode, f32 opacity`),
`0x3EE` bitmap info (1), `0x3EF` bytes per row (BGRA rows rounded up to 32).

The payload of a bitmap is `MLEC, flags u32, compression u32, length u32`
followed by the data. CoreUI accepts an uncompressed payload
(`flags = compression = 0`) of raw premultiplied BGRA rows at the declared
bytes-per-row, and an LZFSE stream (`compression = 4`); the writer emits
LZFSE when it is smaller and raw otherwise. No deepmap2 encoder is needed for
a valid image. Xcode writes `compression = 11` (deepmap2) with a `dmp2`
sub-block.

A color payload is `RLOC, version u32 (1), colorSpaceId u32, count u32`
followed by `count` little-endian `f64` components. Color space ids observed
from actool: 1 = sRGB (RGBA), 2 = gray (white, alpha), 3 = display-P3 (RGBA).
The `ISTC` name is the asset name and the header carries no dimensions or
pixel format. actool writes the components as `f32` values widened into
`f64`; exact `f64` values are also accepted.

## Appearances

Dark variants differ from the base rendition only in the appearance key
token (0 = system/light, 1 = dark aqua) and the source name
(`base.png` vs `dark.png`). `APPEARANCEKEYS` maps the names
`NSAppearanceNameSystem` -> 0 and `NSAppearanceNameDarkAqua` -> 1.

## App icons

App icon sets use a nine-token `KEYFORMAT` on macOS:
`appearance, localization, element, part, size, identifier, dimension2,
layer, scale`. The point-size class lives in `dimension2` (attribute 9), not
`size`: 16 -> 1, 32 -> 2, 128 -> 3, 256 -> 4, 512 -> 5.

Three rendition kinds appear under part `0xdc` (app icon images):

- `SISM` multisize set (part `0xda`, dimension2 0, scale 1): layout 1010,
  name is the icon set name, payload `SISM, version 1, count,
  (width u32, height u32, index u32)*` listing the point sizes.
- `KLNI` internal links (layout 1003, no payload) for icons up to 128 px:
  the `0x3F2` TLV is `KLNI, flags, x, y, width, height, layout u16,
  keyLength u32`, then `(attribute u16, value u16)` pairs terminated by
  `(0, 0)`: element 9, part `0xb5`, scale. `y` is bottom-up.
- Ordinary bitmap renditions (layout 12) for icons above 128 px.

Small icons live in packed BGRA atlases (layout 1004, element 9, part `0xb5`,
name `ZZZZPackedAsset-<scale>.1.0-gamut0`) with no identifier token. All
packed content of one `(appearance, scale)` shares a single atlas, including
ordinary images; links for dark renditions add `(7, 1)` to the target key
pairs. actool packs an image group once it has at least two images, otherwise
the rendition is stored directly.

The `BITMAPKEYS` value is derived from all keys of one asset: four header
words `1, 0, (tokenCount + 1) * 4, tokenCount`, then one `u32` mask per
`KEYFORMAT` token. A mask is the OR of `1 << token` over the asset's keys;
appearance is always `0xffffffff`, and any token value above 31 makes the
whole mask `0xffffffff`.

For macOS, actool also writes `<IconName>.icns` next to `Assets.car`. The
file is `icns`, total length, then PNG elements keyed by point size and
scale (`icp4`, `icp5`, `icp6`, `ic07`..`ic14`).

On iOS the key format is `appearance, localization, scale, idiom, subtype,
dimension2, identifier, element, part`. A universal 1024 icon produces, per
target idiom (1 = iPhone, 2 = iPad), one `SISM` record and one bitmap with
dimension2 1 and scale 1. actool also writes loose `AppIcon60x60@2x.png`
(120x120) and `AppIcon76x76@2x~ipad.png` (152x152) files plus a
`CFBundleIcons` partial plist; the writer resizes the largest icon rendition
with a box filter and emits both.

## Catalog compilation

`actool --compile <dir> --platform <p> ... <catalogs>...` is now the
supported entry point for image, color and macOS app icon assets. The
`.xcassets` parser reads nested `Contents.json` files, namespaces, image sets
(scales and dark appearances), color sets (sRGB/display-P3/gray, base and
dark) and app icon sets. Packing produces sorted `RENDITIONS`, `FACETKEYS`,
`APPEARANCEKEYS` (when dark variants exist), `KEYFORMAT` and inline-key
`BITMAPKEYS` trees plus a minimal `CARHEADER`.

For a synthetic catalog shaped like the client's generated assets (image
sets with base+dark, color sets with base+dark display-P3, macOS or iOS app
icon set), the emitted `KEYFORMAT` and the complete set of rendition keys
match actool's output (ignoring the unknown asset identifier), including
shared atlases, `KLNI` links, `SISM` records and direct bitmaps.
`assetutil --validate-file` accepts the result, including "all multisize
image (icon) size classes are valid", and the macOS `.icns` round-trips
through `iconutil`. Remaining differences are the identifier values, atlas
dimensions/coordinates and the payload compression.

iOS app icon sets are compiled into the car as well (one `SISM` and one
bitmap per target idiom, using the iOS key format). Loose `AppIcon*.png`
files are not generated yet, so the partial plist carries
`CFBundleIconName` but not `CFBundleIconFiles`.


## Writer experiments

- A `BOMStore` rewritten by our Rust `BomBuilder` (same blocks, trees and
  vars) is accepted by macOS `assetutil --info`, which lists the asset and the
  key format field names. The B+ tree writer is compatible with Apple's
  reader once nodes are padded to the node size.
- `CARHEADER` is almost entirely informational: zeroing every field except
  the `RATC` magic and the rendition count (offset 16) still produces an
  archive `assetutil` reads. `Platform`/`PlatformVersion` in its report come
  from `EXTENDED_METADATA`, not from the header.
- A hand-built `Assets.car` (`actool --xapple-pack-image`) containing one
  uncompressed BGRA rendition is accepted by `assetutil --info` and
  `--validate-file`, and CoreUI's private `CUICatalog` returns the image with
  the exact expected premultiplied pixels (verified for opaque, translucent
  and non-square inputs).

## Open questions

- The 16-bit asset identifier derivation (no standard hash matches yet).
- `ISTC` payload codecs for smaller output (`dmp2`, `CgBI` PNG, LZFSE).
- Multi-leaf B+ tree layout and internal-node separator conventions.
- Rendering of app icon "glass" effects (macOS 26+ icons).
