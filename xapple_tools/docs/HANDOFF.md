# Handoff: actool writer work

State for continuing in a fresh session. The commit table covers `main`; the
working-tree section lists uncommitted progress.

## Where we are

| Commit | Phase |
| --- | --- |
| `9ef068c` | Linux-host Bazel toolchain layer for Apple targets |
| `ac7aa61` | A0: BOM archive reader/writer, actool skeleton, oracle harness |
| `5e35dd2` | Resource ladder: `macos_application` targets that invoke actool |
| `b1d383a` | A1a: CoreUI rendition decoder |
| `1fbecc7` | A1b: BOM B+ tree parser and rendition association |
| `fca2243` | Assets.car observations |
| `3a46a18` | A2: BOM writer validated by macOS `assetutil` |
| `815c5e8` | Writer experiment notes |
| `f37c064` | A3: minimal CARHEADER synthesis |

Working tree (not committed yet):

- A4: hand-built `ISTC` writer in
  `xapple_tools/crates/actool/src/rendition.rs`, plus key, `KEYFORMAT`,
  `FACETKEYS` and `BITMAPKEYS` writers and
  `actool --xapple-pack-image <png> <name> <out.car>` (uncompressed BGRA
  `MLEC` payload, PNG input via `xapple_tools/crates/actool/src/image.rs`).
- A5: `.xcassets` parser (`catalog.rs`), multi-rendition packer (`pack.rs`)
  with dark appearances, color `RLOC` renditions and sorted trees, and an
  actool-compatible `--compile <dir> ...` CLI. Image/color output matches
  actool structurally.
- A6: macOS app icon compilation: nine-token key format, `SISM` multisize
  records, packed BGRA atlases with `KLNI` links for small icons, direct
  bitmaps for larger ones, derived `BITMAPKEYS` masks and `<AppIcon>.icns`
  output (`icns.rs`).
- A7: iOS app icon compilation with the iOS key format
  (`appearance, localization, scale, idiom, subtype, dimension2, identifier,
  element, part`), one `SISM` + bitmap per target idiom, and a
  `CFBundleIcons` partial plist.
- A8: shared atlas packing for ordinary images and small icons (one
  `ZZZZPackedAsset` atlas per appearance/scale, `KLNI` links with the
  appearance token), matching actool's rendition-key structure on both
  macOS and iOS.
- A9: LZFSE-compressed `MLEC` payloads (compression type 4 when smaller than
  raw) and loose iOS icon PNGs (`AppIcon60x60@2x.png`,
  `AppIcon76x76@2x~ipad.png`) with the `CFBundleIconFiles` partial plist.
- Bazel: `xapple_tools` is now also built by rules_rs (`rules_rs 0.2.7`,
  stable toolchain, edition 2024) with `rust_binary`/`rust_test` targets, and
  xctoolrunner is wired into rules_apple's Mac tools toolchain as the
  `xctoolrunner` dispatcher (`//toolchains:mac_tools_linux`). A macOS-exec
  `HelloImageset` bundle builds through it; the actiond cold-cache build is
  currently blocked by a hermetic-llvm exec-toolchain issue. Loose `AppIcon*.png` files are still missing.
- `BomBuilder::add_tree` zero-pads nodes to the declared node size and writes
  the descriptor key-length tail. Without the padding CoreUI reports
  "No rendition tree found".
- Rendition width/height offsets corrected: width is at 12, height at 16.

`cargo test --manifest-path xapple_tools/Cargo.toml` is green (29 tests).
Packed catalogs are accepted by `assetutil --info` and
`assetutil --validate-file` (including multisize icon validation) for both
macOS and iOS key formats, and CoreUI's private `CUICatalog` returns the exact
expected premultiplied pixels for opaque, translucent, non-square and
dark-appearance inputs.

## Environment assumptions

- Xcode 27.2 / MacOSX27.2.sdk on the Mac used as the oracle (record mode and
  `assetutil` only; compilation runs on actiond's Linux VM).
- actiond at `grpc://127.0.0.1:8980` with a minimal aarch64 Linux runtime
  (bash + glibc only). `requires-bash` and `libc=glibc2.35` exec properties.
- Bazel 9.4.0, Rust nightly via `cargo` on the host.

## Next steps

1. Asset identifier derivation: Apple's 16-bit `kCRThemeIdentifierName` value
   is not reproduced by any standard hash tried so far; the writer currently
   uses a stable placeholder that CoreUI accepts as long as `FACETKEYS`
   agrees.
2. Validate the actool integration through actiond once its exec-toolchain /
   OOM issue is resolved, and replace `pngcrush` for iOS PNG resources.
3. `ibtool` for storyboards/xibs, then signing/entitlements and iOS platform
   support.
4. App icon "glass" rendering and the other rendition kinds (appearances,
   localizations).

## Reproduction commands

```sh
# Oracle outputs for the ladder (needs a Mac with Xcode):
xapple_tools/tools/record_expected.sh

# Rust tests:
cargo test --manifest-path xapple_tools/Cargo.toml

# Dump a recorded archive:
cargo run -q --manifest-path xapple_tools/Cargo.toml -p xapple-xctoolrunner -- \
    --xapple-dump-car xapple_tools/fixtures/actool/images/expected/Assets.car

# Rewrite an archive through our writer (optionally with a minimal header):
cargo run -q --manifest-path xapple_tools/Cargo.toml -p xapple-xctoolrunner -- \
    --xapple-rewrite-car in.car out.car --xapple-minimal-header
assetutil --info out.car

# Build a minimal archive from one PNG and validate it with Apple's tools:
cargo run -q --manifest-path xapple_tools/Cargo.toml -p xapple-xctoolrunner -- \
    --xapple-pack-image Image.png Image out.car
assetutil --info out.car
assetutil --validate-file out.car
```

## Open questions

See `xapple_tools/docs/actool-observations.md`. The main ones: the asset
identifier derivation, payload codecs (`dmp2`, CgBI PNG, LZFSE), multi-leaf
B+ tree layout, and icon glass rendering.
