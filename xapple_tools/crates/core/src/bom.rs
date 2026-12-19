//! Reader and writer for Apple's BOM (Bill of Materials) archive format, as
//! used by `Assets.car` and other Apple binary containers.
//!
//! The layout below was derived by black-box observation of archives produced
//! by Xcode 27's `actool` (see `docs/` in this crate for the recorded
//! observations). All integers are big-endian.
//!
//! ```text
//! header:
//!   magic          [8]  "BOMStore"
//!   version        u32
//!   block_count    u32
//!   index_offset   u32   offset of the block table
//!   index_length   u32
//!   vars_offset    u32   offset of the named-tree table
//!   vars_length    u32
//!   (zero padding up to the first block, 0x100 in observed files)
//! blocks:
//!   opaque payloads
//! vars:
//!   count          u32
//!   entries        (block_id u32, name_length u8, name [name_length])*
//! index:
//!   prefix         u32   one extra word in observed files
//!   entries        (address u32, length u32)*
//! ```
//!
//! The extra word in front of the block table is not part of the header. In
//! archives written by Xcode it is `0x100`, the offset of the first block, so
//! the parser accepts a block table both with and without it and keeps the
//! interpretation that yields a consistent, non-overlapping set of blocks.

use sha2::{Digest, Sha256};
use std::fmt;

const MAGIC: &[u8; 8] = b"BOMStore";
const HEADER_SIZE: usize = 32;
const FIRST_BLOCK_OFFSET: u32 = 0x100;
const BLOCK_ALIGNMENT: u32 = 16;

/// A single opaque block in a BOM archive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BomBlock {
    /// Offset of the block in the archive.
    pub address: u32,
    /// Length of the block in bytes. Zero-length blocks are unused slots.
    pub length: u32,
}

/// A CoreUI rendition record (`ISTC` block) found in a BOM archive.
///
/// The record is little-endian: magic `ISTC`, a u32 version, then a mixture of
/// fixed fields, length-prefixed strings and tagged value sections. We extract
/// the printable strings (names, pixel formats, source file names, payload
/// tags) and a digest of the whole record, which is enough to compare an
/// archive we write against Xcode's without guessing at undocumented fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rendition {
    /// Block index the record lives in.
    pub block: u32,
    /// Record version (first u32 after the magic).
    pub version: u32,
    /// Printable, NUL-terminated strings in file order.
    pub strings: Vec<String>,
    /// SHA-256 of the complete record, hex encoded.
    pub digest: String,
}

/// Errors produced while reading or writing BOM archives.
#[derive(Debug, PartialEq, Eq)]
pub enum BomError {
    /// The input is shorter than the structure it claims to contain.
    Truncated(&'static str),
    /// The archive does not start with `BOMStore`.
    BadMagic,
    /// A block, var or tree entry points outside the archive.
    OutOfBounds(&'static str),
    /// The block table could not be interpreted.
    BadBlockTable,
    /// A var name is not valid UTF-8.
    BadVarName,
}

impl fmt::Display for BomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BomError::Truncated(what) => write!(f, "truncated BOM archive while reading {what}"),
            BomError::BadMagic => write!(f, "not a BOM archive (missing BOMStore magic)"),
            BomError::OutOfBounds(what) => write!(f, "BOM {what} points outside the archive"),
            BomError::BadBlockTable => write!(f, "uninterpretable BOM block table"),
            BomError::BadVarName => write!(f, "BOM var name is not valid UTF-8"),
        }
    }
}

impl std::error::Error for BomError {}

fn be32(bytes: &[u8], offset: usize) -> Result<u32, BomError> {
    let end = offset.checked_add(4).ok_or(BomError::Truncated("u32"))?;
    let slice = bytes.get(offset..end).ok_or(BomError::Truncated("u32"))?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn checked_range<'a>(
    bytes: &'a [u8],
    offset: u32,
    length: u32,
    what: &'static str,
) -> Result<&'a [u8], BomError> {
    let start = offset as usize;
    let end = start
        .checked_add(length as usize)
        .ok_or(BomError::OutOfBounds(what))?;
    bytes.get(start..end).ok_or(BomError::OutOfBounds(what))
}

/// A parsed BOM archive.
#[derive(Debug, Clone)]
pub struct BomStore {
    version: u32,
    blocks: Vec<BomBlock>,
    vars: Vec<(String, u32)>,
    tree_data: Vec<u8>,
}

impl BomStore {
    /// Parses a BOM archive from `bytes`.
    pub fn parse(bytes: &[u8]) -> Result<Self, BomError> {
        if bytes.len() < HEADER_SIZE || &bytes[..8] != MAGIC {
            return Err(BomError::BadMagic);
        }
        let version = be32(bytes, 8)?;
        let block_count = be32(bytes, 12)?;
        let index_offset = be32(bytes, 16)?;
        let index_length = be32(bytes, 20)?;
        let vars_offset = be32(bytes, 24)?;
        let vars_length = be32(bytes, 28)?;

        let index = checked_range(bytes, index_offset, index_length, "block table")?;
        let vars_bytes = checked_range(bytes, vars_offset, vars_length, "vars")?;

        let blocks = parse_block_table(index, bytes.len() as u32)?;
        if block_count as usize > blocks.len() {
            return Err(BomError::BadBlockTable);
        }
        let blocks = blocks[..block_count as usize].to_vec();

        let vars = parse_vars(vars_bytes, blocks.len())?;

        Ok(Self {
            version,
            blocks,
            vars,
            tree_data: bytes.to_vec(),
        })
    }

    /// Archive format version.
    pub fn version(&self) -> u32 {
        self.version
    }

    /// All blocks in block-index order.
    pub fn blocks(&self) -> &[BomBlock] {
        &self.blocks
    }

    /// Named trees, as `(name, root block index)`.
    pub fn vars(&self) -> &[(String, u32)] {
        &self.vars
    }

    /// Looks up a named tree's root block index.
    pub fn var(&self, name: &str) -> Option<u32> {
        self.vars
            .iter()
            .find(|(candidate, _)| candidate == name)
            .map(|(_, block)| *block)
    }

    /// Returns the raw payload of a block.
    pub fn block(&self, index: u32) -> Option<&[u8]> {
        let block = self.blocks.get(index as usize)?;
        let start = block.address as usize;
        let end = start + block.length as usize;
        self.tree_data.get(start..end)
    }

    /// Returns every CoreUI rendition record in the archive, in block order.
    pub fn renditions(&self) -> Vec<Rendition> {
        let mut out = Vec::new();
        for index in 0..self.blocks.len() as u32 {
            let Some(payload) = self.block(index) else {
                continue;
            };
            if !payload.starts_with(b"ISTC") {
                continue;
            }
            let version = if payload.len() >= 8 {
                u32::from_le_bytes([payload[4], payload[5], payload[6], payload[7]])
            } else {
                0
            };
            out.push(Rendition {
                block: index,
                version,
                strings: printable_strings(payload),
                digest: hex_digest(payload),
            });
        }
        out
    }

    /// Returns a stable textual summary: header fields, block table and the
    /// named trees with a digest of each root block.
    pub fn canonical_dump(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("bomstore version {}\n", self.version));
        out.push_str(&format!("blocks {}\n", self.blocks.len()));
        for (index, block) in self.blocks.iter().enumerate() {
            if block.length == 0 {
                continue;
            }
            out.push_str(&format!(
                "block {} address {} length {}\n",
                index, block.address, block.length
            ));
        }
        let mut vars = self.vars.clone();
        vars.sort();
        for (name, index) in vars {
            let payload = self.block(index).unwrap_or(b"");
            out.push_str(&format!(
                "tree {} block {} length {} sha256 {}\n",
                name,
                index,
                payload.len(),
                hex_digest(payload)
            ));
        }
        for rendition in self.renditions() {
            out.push_str(&format!(
                "rendition block {} version {} sha256 {} strings {}\n",
                rendition.block,
                rendition.version,
                rendition.digest,
                rendition.strings.join(",")
            ));
        }
        out
    }
}

/// Extracts printable ASCII runs of at least two bytes, which in CoreUI
/// records are the names, pixel formats, source file names and payload tags.
fn printable_strings(bytes: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for &byte in bytes {
        if (32..127).contains(&byte) {
            current.push(byte as char);
        } else {
            if current.len() >= 2 {
                out.push(std::mem::take(&mut current));
            } else {
                current.clear();
            }
        }
    }
    if current.len() >= 2 {
        out.push(current);
    }
    out
}

fn hex_digest(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn parse_block_table(index: &[u8], file_length: u32) -> Result<Vec<BomBlock>, BomError> {
    // Two candidate interpretations: the words are pairs from the start of the
    // table, or one leading word is skipped. Pick the one that tiles the file
    // without overlaps.
    let mut best: Option<(u32, Vec<BomBlock>)> = None;
    for skip_words in [0usize, 1] {
        if index.len() / 4 <= skip_words {
            continue;
        }
        let entries = (index.len() / 4 - skip_words) / 2;
        let mut blocks = Vec::with_capacity(entries);
        for entry in 0..entries {
            let base = (skip_words + entry * 2) * 4;
            let address = be32(index, base)?;
            let length = be32(index, base + 4)?;
            blocks.push(BomBlock { address, length });
        }
        let score = score_blocks(&blocks, file_length);
        if best.as_ref().is_none_or(|(best_score, _)| score > *best_score) {
            best = Some((score, blocks));
        }
    }
    best.map(|(_, blocks)| blocks).ok_or(BomError::BadBlockTable)
}

fn score_blocks(blocks: &[BomBlock], file_length: u32) -> u32 {
    let mut ranges: Vec<(u32, u32)> = blocks
        .iter()
        .filter(|block| block.length > 0)
        .map(|block| (block.address, block.length))
        .collect();
    ranges.sort();
    let mut score = 0;
    let mut previous_end = 0;
    for (start, length) in ranges {
        let end = start.saturating_add(length);
        if end > file_length || start < previous_end {
            continue;
        }
        score += 1;
        previous_end = end;
    }
    score
}

fn parse_vars(vars: &[u8], block_count: usize) -> Result<Vec<(String, u32)>, BomError> {
    if vars.is_empty() {
        return Ok(Vec::new());
    }
    let count = be32(vars, 0)?;
    let mut offset = 4usize;
    let mut out = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let block = be32(vars, offset)?;
        offset += 4;
        let name_length = *vars.get(offset).ok_or(BomError::Truncated("var name"))? as usize;
        offset += 1;
        let name_bytes = vars
            .get(offset..offset + name_length)
            .ok_or(BomError::Truncated("var name"))?;
        offset += name_length;
        let name = String::from_utf8(name_bytes.to_vec()).map_err(|_| BomError::BadVarName)?;
        if block as usize >= block_count {
            return Err(BomError::OutOfBounds("var tree root"));
        }
        out.push((name, block));
    }
    Ok(out)
}

/// Serializes a set of blocks and named trees into a BOM archive.
pub fn write(version: u32, blocks: &[Vec<u8>], vars: &[(String, u32)]) -> Vec<u8> {
    let mut payload = vec![0u8; FIRST_BLOCK_OFFSET as usize];
    let mut table = Vec::with_capacity(blocks.len());
    for block in blocks {
        while payload.len() as u32 % BLOCK_ALIGNMENT != 0 {
            payload.push(0);
        }
        table.push(BomBlock {
            address: payload.len() as u32,
            length: block.len() as u32,
        });
        payload.extend_from_slice(block);
    }

    let vars_offset = payload.len() as u32;
    let mut vars_bytes = Vec::new();
    vars_bytes.extend_from_slice(&(vars.len() as u32).to_be_bytes());
    for (name, block) in vars {
        vars_bytes.extend_from_slice(&block.to_be_bytes());
        vars_bytes.push(name.len() as u8);
        vars_bytes.extend_from_slice(name.as_bytes());
    }
    payload.extend_from_slice(&vars_bytes);

    let index_offset = payload.len() as u32;
    let mut index_bytes = Vec::new();
    index_bytes.extend_from_slice(&FIRST_BLOCK_OFFSET.to_be_bytes());
    for block in &table {
        index_bytes.extend_from_slice(&block.address.to_be_bytes());
        index_bytes.extend_from_slice(&block.length.to_be_bytes());
    }
    payload.extend_from_slice(&index_bytes);

    let mut header = Vec::with_capacity(HEADER_SIZE);
    header.extend_from_slice(MAGIC);
    header.extend_from_slice(&version.to_be_bytes());
    header.extend_from_slice(&(blocks.len() as u32).to_be_bytes());
    header.extend_from_slice(&index_offset.to_be_bytes());
    header.extend_from_slice(&(index_bytes.len() as u32).to_be_bytes());
    header.extend_from_slice(&vars_offset.to_be_bytes());
    header.extend_from_slice(&(vars_bytes.len() as u32).to_be_bytes());
    payload[..HEADER_SIZE].copy_from_slice(&header);
    payload
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_parse_roundtrip() {
        let blocks = vec![
            b"header-like".to_vec(),
            b"tree\x00\x00\x00\x01payload".to_vec(),
            Vec::new(),
        ];
        let vars = vec![
            ("CARHEADER".to_string(), 0u32),
            ("RENDITIONS".to_string(), 1u32),
        ];
        let bytes = write(1, &blocks, &vars);
        let store = BomStore::parse(&bytes).expect("parse");
        assert_eq!(store.version(), 1);
        assert_eq!(store.vars(), vars.as_slice());
        assert_eq!(store.block(0), Some(b"header-like".as_slice()));
        assert_eq!(store.block(2), Some(b"".as_slice()));
        assert!(store.var("RENDITIONS") == Some(1));
        assert!(store.var("MISSING").is_none());

        let dump = store.canonical_dump();
        assert!(dump.contains("tree RENDITIONS block 1"), "{dump}");
    }

    #[test]
    fn rejects_bad_magic() {
        assert!(matches!(BomStore::parse(b"nope"), Err(BomError::BadMagic)));
    }

    #[test]
    fn parses_xcode_fixture_when_present() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/actool/simple/expected/Assets.car"
        );
        let Ok(bytes) = std::fs::read(path) else {
            // The Xcode oracle output is recorded on a Mac and not checked in.
            return;
        };
        let store = BomStore::parse(&bytes).expect("parse Xcode Assets.car");
        let names: Vec<&str> = store.vars().iter().map(|(name, _)| name.as_str()).collect();
        assert!(names.contains(&"CARHEADER"), "{names:?}");
        assert!(names.contains(&"RENDITIONS"), "{names:?}");
        for (name, block) in store.vars() {
            assert!(store.block(*block).is_some(), "tree {name} has no payload");
        }
    }

    fn fixture(name: &str) -> Option<BomStore> {
        let path = format!(
            "{}/../../fixtures/actool/{}/expected/Assets.car",
            env!("CARGO_MANIFEST_DIR"),
            name
        );
        let bytes = std::fs::read(path).ok()?;
        Some(BomStore::parse(&bytes).expect("parse Xcode fixture"))
    }

    #[test]
    fn extracts_renditions_from_xcode_fixtures() {
        let Some(store) = fixture("images") else {
            return;
        };
        let renditions = store.renditions();
        assert_eq!(renditions.len(), 1, "{renditions:?}");
        let rendition = &renditions[0];
        assert_eq!(rendition.version, 1);
        assert!(
            rendition.strings.iter().any(|s| s == "Image.png"),
            "{:?}",
            rendition.strings
        );
        assert!(
            rendition.strings.iter().any(|s| s == "BGRA"),
            "{:?}",
            rendition.strings
        );
        assert_eq!(rendition.digest.len(), 64);
    }

    #[test]
    fn extracts_color_rendition_name() {
        let Some(store) = fixture("colors") else {
            return;
        };
        let renditions = store.renditions();
        assert_eq!(renditions.len(), 1, "{renditions:?}");
        assert!(
            renditions[0].strings.iter().any(|s| s == "AccentColor"),
            "{:?}",
            renditions[0].strings
        );
    }
}
