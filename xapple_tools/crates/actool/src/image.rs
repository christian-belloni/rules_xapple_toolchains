//! PNG input decoding.
//!
//! CoreUI stores premultiplied BGRA bitmaps, so PNGs are expanded to 8-bit
//! RGBA, premultiplied and reordered here. This is deliberately a small
//! bridge: the catalog compiler will grow proper scaling and color-space
//! handling later.

use std::path::Path;

/// A decoded image ready for the rendition writer.
#[derive(Debug, PartialEq, Eq)]
pub struct DecodedImage {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Premultiplied BGRA pixels, top row first.
    pub bgra: Vec<u8>,
}

/// Decodes a PNG file into premultiplied BGRA pixels.
pub fn read_png(path: &Path) -> Result<DecodedImage, String> {
    let file = std::fs::File::open(path).map_err(|err| format!("{}: {err}", path.display()))?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder
        .read_info()
        .map_err(|err| format!("{}: {err}", path.display()))?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| format!("{}: image is too large", path.display()))?;
    let mut buffer = vec![0u8; size];
    let info = reader
        .next_frame(&mut buffer)
        .map_err(|err| format!("{}: {err}", path.display()))?;
    let width = info.width;
    let height = info.height;
    let channels = match info.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => {
            return Err(format!("{}: indexed PNG was not expanded", path.display()));
        }
    };
    let pixel_count = width as usize * height as usize;
    let expected = pixel_count * channels;
    if buffer.len() < expected {
        return Err(format!(
            "{}: decoded {} bytes, expected {expected}",
            path.display(),
            buffer.len()
        ));
    }
    let mut bgra = Vec::with_capacity(pixel_count * 4);
    for pixel in buffer[..expected].chunks_exact(channels) {
        let (r, g, b, a) = match channels {
            1 => (pixel[0], pixel[0], pixel[0], 255),
            2 => (pixel[0], pixel[0], pixel[0], pixel[1]),
            3 => (pixel[0], pixel[1], pixel[2], 255),
            _ => (pixel[0], pixel[1], pixel[2], pixel[3]),
        };
        let scale = |channel: u8| -> u8 { (channel as u16 * a as u16 / 255).min(255) as u8 };
        bgra.extend_from_slice(&[scale(b), scale(g), scale(r), a]);
    }
    Ok(DecodedImage {
        width,
        height,
        bgra,
    })
}

/// Resizes an image with a box filter (area average). Used to derive the
/// smaller loose icon files from the largest app icon rendition.
pub fn resize_bgra(source: &DecodedImage, width: u32, height: u32) -> DecodedImage {
    if width == source.width && height == source.height {
        return DecodedImage {
            width,
            height,
            bgra: source.bgra.clone(),
        };
    }
    let (sw, sh) = (source.width as usize, source.height as usize);
    let (dw, dh) = (width as usize, height as usize);
    if dw == 0 || dh == 0 || sw == 0 || sh == 0 {
        return DecodedImage {
            width,
            height,
            bgra: Vec::new(),
        };
    }

    // Horizontal pass: sw x sh -> dw x sh.
    let mut horizontal = vec![0f64; dw * sh * 4];
    for y in 0..sh {
        for dx in 0..dw {
            let start = dx as f64 * sw as f64 / dw as f64;
            let end = (dx + 1) as f64 * sw as f64 / dw as f64;
            let mut acc = [0f64; 4];
            let mut total = 0f64;
            let mut sx = start.floor() as usize;
            while (sx as f64) < end && sx < sw {
                let weight = ((sx + 1) as f64).min(end) - (sx as f64).max(start);
                if weight > 0.0 {
                    let base = (y * sw + sx) * 4;
                    for channel in 0..4 {
                        acc[channel] += source.bgra[base + channel] as f64 * weight;
                    }
                    total += weight;
                }
                sx += 1;
            }
            let base = (y * dw + dx) * 4;
            for channel in 0..4 {
                horizontal[base + channel] = acc[channel] / total;
            }
        }
    }

    // Vertical pass: dw x sh -> dw x dh.
    let mut bgra = vec![0u8; dw * dh * 4];
    for dy in 0..dh {
        let start = dy as f64 * sh as f64 / dh as f64;
        let end = (dy + 1) as f64 * sh as f64 / dh as f64;
        for x in 0..dw {
            let mut acc = [0f64; 4];
            let mut total = 0f64;
            let mut sy = start.floor() as usize;
            while (sy as f64) < end && sy < sh {
                let weight = ((sy + 1) as f64).min(end) - (sy as f64).max(start);
                if weight > 0.0 {
                    let base = (sy * dw + x) * 4;
                    for channel in 0..4 {
                        acc[channel] += horizontal[base + channel] * weight;
                    }
                    total += weight;
                }
                sy += 1;
            }
            let base = (dy * dw + x) * 4;
            for channel in 0..4 {
                bgra[base + channel] = (acc[channel] / total).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    DecodedImage {
        width,
        height,
        bgra,
    }
}

/// Encodes premultiplied BGRA pixels as a straight-alpha RGBA PNG.
pub fn encode_png(width: u32, height: u32, bgra: &[u8]) -> Result<Vec<u8>, String> {
    let expected = width as usize * height as usize * 4;
    if bgra.len() != expected {
        return Err(format!(
            "pixel buffer has {} bytes, expected {expected}",
            bgra.len()
        ));
    }
    let mut rgba = Vec::with_capacity(bgra.len());
    for pixel in bgra.chunks_exact(4) {
        let (b, g, r, a) = (pixel[0], pixel[1], pixel[2], pixel[3]);
        if a == 0 {
            rgba.extend_from_slice(&[0, 0, 0, 0]);
            continue;
        }
        let un = |channel: u8| -> u8 {
            ((channel as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8
        };
        rgba.extend_from_slice(&[un(r), un(g), un(b), a]);
    }
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|err| err.to_string())?;
        writer
            .write_image_data(&rgba)
            .map_err(|err| err.to_string())?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_fixture_png() {
        let Some(manifest) = std::env::var_os("CARGO_MANIFEST_DIR") else {
            return;
        };
        let path = std::path::PathBuf::from(manifest)
            .join("../../fixtures/actool/simple/Simple.xcassets/Image.imageset/Image.png");
        if !path.exists() {
            // Fixtures are only available in the Cargo workspace checkout.
            return;
        }
        let decoded = read_png(&path).expect("decode fixture PNG");
        assert_eq!((decoded.width, decoded.height), (4, 4));
        assert_eq!(decoded.bgra.len(), 4 * 4 * 4);
        // The fixture is an opaque red square.
        assert!(
            decoded
                .bgra
                .chunks_exact(4)
                .all(|pixel| pixel == [0, 0, 255, 255]),
            "{:?}",
            decoded.bgra
        );
    }

    #[test]
    fn reports_missing_file() {
        let err = read_png(Path::new("/nonexistent/image.png")).unwrap_err();
        assert!(err.contains("/nonexistent/image.png"), "{err}");
    }

    #[test]
    fn resizes_with_area_average() {
        let source = DecodedImage {
            width: 2,
            height: 2,
            bgra: vec![
                0, 0, 0, 255, // black
                255, 0, 0, 255, // blue
                0, 255, 0, 255, // green
                0, 0, 255, 255, // red
            ],
        };
        let resized = resize_bgra(&source, 1, 1);
        assert_eq!(resized.bgra, [64, 64, 64, 255]);
        assert_eq!((resized.width, resized.height), (1, 1));
    }

    #[test]
    fn encodes_rgba_png() {
        let bytes = encode_png(1, 1, &[0, 0, 255, 255]).expect("encode");
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        let mut reader = decoder.read_info().expect("png info");
        let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buffer).expect("png frame");
        assert_eq!((info.width, info.height), (1, 1));
        assert_eq!(&buffer[..4], [255, 0, 0, 255]);
    }
}
