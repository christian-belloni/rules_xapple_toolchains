# Handoff: actool writer work

State for continuing in a fresh session. Everything below is committed on
`main`.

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

`cargo test --manifest-path xapple_tools/Cargo.toml` is green (11 tests).
`assetutil --info` accepts archives rewritten by our Rust writer, including
ones with a minimal `CARHEADER`.

## Environment assumptions

- Xcode 27.2 / MacOSX27.2.sdk on the Mac used as the oracle (record mode and
  `assetutil` only; compilation runs on actiond's Linux VM).
- actiond at `grpc://127.0.0.1:8980` with a minimal aarch64 Linux runtime
  (bash + glibc only). `requires-bash` and `libc=glibc2.35` exec properties.
- Bazel 9.4.0, Rust nightly via `cargo` on the host.

## Next step: hand-built ISTC rendition

Goal: assemble a complete minimal `Assets.car` from scratch (no Xcode
template) containing one BGRA image, and require `assetutil --info` (and
then `NSImage`) to load it.

Required pieces, in order:

1. `ISTC` writer in `xapple_tools/crates/actool/src/rendition.rs`
   - header: magic `ISTC`, u32 version = 1, u32 aux, u32 height, u32 width,
     u32 scale*100, 4CC pixel format (`BGRA`), u32 1, u32 0 (little-endian).
   - sections: start with the observed footer shape (a length-prefixed
     name string, a `MLEC` metadata section, and a payload section). Begin
     with an uncompressed/raw payload if CoreUI accepts it; otherwise port
     the deepmap2 encoder later.
2. Key block writer
   - observed fields: u32 appearance, u32 name-hash-a, u32 name-hash-b,
     u16 size/role index, u16 scale (little-endian).
   - `assetutil` reports `NameIdentifier = 36218 = 0x8d7a`, which is the
     little-endian u32 at key offset 10 for the `Image` key
     (`55 00 b5 00 00 00 7a 8d`), so hashes are CFString-style values.
     A hash routine is still needed; until then an experiment can reuse a
     recorded key block.
3. Minimal `KEYFORMAT` (`tmfk`, 8 fields, widths `7 13 1 2 3 17 11 12`) and
   `FACETKEYS` tree mapping the name hash to the name string.
4. RENDITIONS tree entry: `(value = ISTC block, key = key block)` via
   `BomBuilder::add_tree`.
5. Assemble with `BomBuilder`, then:
   `assetutil --info out.car` must list the asset with the right name,
   dimensions and pixel format.

## Reproduction commands

```sh
# Oracle outputs for the ladder (needs a Mac with Xcode):
xapple_tools/tools/record_expected.sh

# Rust tests:
cargo test --manifest-path xapple_tools/Cargo.toml

# Dump a recorded archive:
cargo run -q --manifest-path xapple_tools/Cargo.toml -p xapple-actool -- \
    --xapple-dump-car xapple_tools/fixtures/actool/images/expected/Assets.car

# Rewrite an archive through our writer (optionally with a minimal header):
cargo run -q --manifest-path xapple_tools/Cargo.toml -p xapple-actool -- \
    --xapple-rewrite-car in.car out.car --xapple-minimal-header
assetutil --info out.car
```

## Open questions

See `xapple_tools/docs/actool-observations.md`. The main ones: exact
`KEYFORMAT` field serialization, name hash algorithm, `ISTC` section layout
and payload codecs (`dmp2`, CgBI PNG), and icon glass rendering.
