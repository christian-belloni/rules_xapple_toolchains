# actool / Assets.car observations

Black-box observations from archives produced by Xcode 27.2 `actool` on the
fixtures in `xapple_tools/fixtures/actool`. No Apple binaries were inspected;
everything below comes from parsing the produced files and differential
experiments.

## BOM container (big-endian)

- 32-byte header: `BOMStore`, version (1), declared block count, block table
  offset/length, vars offset/length. Zero padding follows; the first block
  starts at offset 512.
- Block table: `u32 count`, then `count * (address u32, length u32)`, then a
  20-byte freelist trailer (zeros in CoreUI output). Block id = position.
- Vars: `u32 count`, then `(block id u32, name length u8, name)`.
- Known vars: `CARHEADER`, `RENDITIONS`, `FACETKEYS`, `APPEARANCEKEYS`,
  `KEYFORMAT`, `EXTENDED_METADATA`, `BITMAPKEYS`.

## Trees (B+ trees)

Descriptor block:

```
magic "tree" (4)
version u32 (1)
child block id u32          # root node
node size u32               # 4096 typical, 1024 for BITMAPKEYS
path count u32              # leaf entries
flags u8                    # 0 = keys are block ids, 1 = inline keys
optional 8-byte tail        # varies; not relied upon
```

Node block:

```
is_leaf u16                 # 1 for leaf
count u16
forward u32                 # next leaf / sibling
backward u32
count * (value block id u32, key block id u32)
```

- Branch nodes are followed through their first value; leaves through
  `forward`.
- `RENDITIONS.path_count` equals the number of renditions (`1` for a single
  1x image, `2` for a 1x+2x pair, `13` for the app icon set).
- `BITMAPKEYS` uses inline keys (flags = 1).

## Rendition key blocks

Small blocks (16-18 bytes) referenced by the `RENDITIONS` tree key field.
Observed fields (little-endian values fit the data best):

| Offset | Meaning (inferred) | Evidence |
| --- | --- | --- |
| 0 | appearance index | normal 0 vs dark 1 in `Appearances.xcassets` |
| 4 | asset name hash (2 x u32) | stable across 1x/2x of the same name |
| 12 | size/role index (icons) | 1..5 for 16/32/128/256/512 |
| 14 | scale u16 | 1 or 2 matches the `@Nx` filename |

The `KEYFORMAT` (`tmfk`) block describes composite key fields
(`u32 8` field count, then widths `7, 13, 1, 2, 3, 17, 11, 12`); the mapping
from widths to key bytes is not yet established.

## Rendition records (`ISTC`)

Little-endian. Observed shape:

- `ISTC` magic, u32 version (1).
- Bitmap records: row bytes, height, width, bits/flags, pixel format
  (`BGRA`), then a length-prefixed source filename (`Image.png`).
- Color records: asset name (`AccentColor`) and a `RLOC` section holding four
  doubles (r, g, b, a).
- Tagged sections (`MLEC`, `dmp2`, `KCBC`, `bvx2`, `KLNI`, `SISM`) carry
  metadata and compressed payloads; `dmp2` is Apple's deepmap2 image codec.

## Writer experiments

- A `BOMStore` rewritten by our Rust `BomBuilder` (same blocks, trees and
  vars) is accepted by macOS `assetutil --info`, which lists the asset and the
  key format field names. The B+ tree writer is therefore compatible with
  Apple's reader.
- `CARHEADER` is almost entirely informational: zeroing every field except the
  `RATC` magic and the rendition count (offset 16) still produces an archive
  `assetutil` reads. `Platform`/`PlatformVersion` in its report come from
  elsewhere, not from the header.
- `assetutil --info` names the eight key fields:
  `kCRThemeAppearanceName`, `kCRThemeLocalizationName`, `kCRThemeElementName`,
  `kCRThemePartName`, `kCRThemeSizeName`, `kCRThemeIdentifierName`,
  `kCRThemeLayerName`, `kCRThemeScaleName`.

## Open questions

- Exact `KEYFORMAT` field widths and how key blocks are serialized.
- `ISTC` fixed-field layout and payload compression per pixel format.
- Rendering of app icon "glass" effects (macOS 26+ icons).
- Whether a hand-written minimal `Assets.car` is accepted by
  `assetutil`/`NSImage` (experiment not yet run).
