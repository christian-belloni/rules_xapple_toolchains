//! Minimal `CARHEADER` synthesis.
//!
//! The header is a 436-byte record whose first word is the reversed magic
//! `RATC` (CoreUI swaps the fields when it sees it). Experiments with
//! `assetutil` showed that almost every field is informational: an archive
//! whose header keeps only the magic and the rendition count is still read
//! correctly. We therefore write a zeroed header with those two fields and
//! grow it only when a consumer needs more.

/// Size of the CARHEADER record as written by Xcode.
pub const CAR_HEADER_SIZE: usize = 436;

/// Encodes a minimal CARHEADER carrying `rendition_count`.
pub fn minimal(rendition_count: u32) -> Vec<u8> {
    let mut header = vec![0u8; CAR_HEADER_SIZE];
    header[..4].copy_from_slice(b"RATC");
    // Fields are little-endian once the magic has been swapped.
    header[16..20].copy_from_slice(&rendition_count.to_le_bytes());
    header
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimal_header_shape() {
        let header = minimal(3);
        assert_eq!(header.len(), CAR_HEADER_SIZE);
        assert_eq!(&header[..4], b"RATC");
        assert_eq!(u32::from_le_bytes(header[16..20].try_into().unwrap()), 3);
        assert!(header[4..16].iter().all(|byte| *byte == 0));
        assert!(header[20..].iter().all(|byte| *byte == 0));
    }
}
