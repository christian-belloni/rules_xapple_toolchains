//! Minimal `.icns` writer.
//!
//! Each icon image becomes a PNG element with the type macOS expects for its
//! point size and scale. The format is a big-endian container:
//! `"icns", u32 total length, (4CC type, u32 element length, data)*`.

use crate::image;
use crate::pack::IconImage;

/// Encodes app icon images as an `.icns` file with PNG elements.
pub fn encode(images: &[IconImage]) -> Result<Vec<u8>, String> {
    let mut elements = Vec::new();
    for image in images {
        let Some(kind) = element_type(image.point_size, image.scale) else {
            continue;
        };
        elements.push((
            kind,
            image::encode_png(image.width, image.height, &image.bgra)?,
        ));
    }
    if elements.is_empty() {
        return Err("no icon images map to icns elements".to_string());
    }
    let total = 8 + elements.iter().map(|(_, png)| 8 + png.len()).sum::<usize>();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"icns");
    out.extend_from_slice(&(total as u32).to_be_bytes());
    for (kind, png) in elements {
        out.extend_from_slice(kind);
        out.extend_from_slice(&((png.len() + 8) as u32).to_be_bytes());
        out.extend_from_slice(&png);
    }
    Ok(out)
}

fn element_type(point_size: u32, scale: u32) -> Option<&'static [u8; 4]> {
    Some(match (point_size, scale) {
        (16, 1) => b"icp4",
        (16, 2) => b"ic11",
        (32, 1) => b"icp5",
        (32, 2) => b"ic12",
        (128, 1) => b"ic07",
        (128, 2) => b"ic13",
        (256, 1) => b"ic08",
        (256, 2) => b"ic14",
        (512, 1) => b"ic09",
        (512, 2) => b"ic10",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(point_size: u32, scale: u32) -> IconImage {
        let size = point_size * scale;
        IconImage {
            point_size,
            scale,
            width: size,
            height: size,
            bgra: vec![0x20, 0x40, 0x80, 0xff].repeat((size * size) as usize),
        }
    }

    #[test]
    fn writes_icns_container() {
        let bytes = encode(&[image(16, 1), image(16, 2), image(512, 2)]).expect("encode");
        assert_eq!(&bytes[..4], b"icns");
        assert_eq!(
            u32::from_be_bytes(bytes[4..8].try_into().unwrap()) as usize,
            bytes.len()
        );
        let mut offset = 8;
        let mut kinds = Vec::new();
        while offset < bytes.len() {
            let kind = &bytes[offset..offset + 4];
            let length = u32::from_be_bytes(bytes[offset + 4..offset + 8].try_into().unwrap());
            assert!(length as usize >= 8);
            assert_eq!(&bytes[offset + 8..offset + 12], b"\x89PNG");
            kinds.push(kind.to_vec());
            offset += length as usize;
        }
        assert_eq!(
            kinds,
            [b"icp4".to_vec(), b"ic11".to_vec(), b"ic10".to_vec()]
        );
    }
}
