//! Writers for CoreUI rendition records (`ISTC`) and rendition keys.
//!
//! The layouts were derived from `Assets.car` files produced by Xcode 27's
//! `actool` (see `docs/actool-observations.md`). Everything inside a rendition
//! record and a key is little-endian, even though the enclosing BOM container
//! is big-endian.
//!
//! A rendition record is a [`CSI_HEADER_SIZE`]-byte header followed by a list
//! of tagged metadata records and then the payload:
//!
//! ```text
//! header:
//!   magic "ISTC" [4], version u32, flags u32, width u32, height u32,
//!   scale*100 u32, pixel format [4], color space u32, modification date u32,
//!   layout u16, reserved u16, name [128] (NUL padded),
//!   info list length u32, unknown (1) u32, unknown (0) u32, payload length u32
//! info list:
//!   (tag u32, length u32, bytes[length])*
//! payload:
//!   "MLEC", flags u32, compression u32, byte length u32, pixel rows...
//! ```
//!
//! Bitmap payloads are `MLEC` records: the padded pixel rows are LZFSE
//! compressed (compression type 4) when that shrinks them, and stored raw
//! otherwise. CoreUI renders both (validated with its private `CUICatalog`
//! on macOS), which avoids needing a deepmap2 encoder for now.

use crate::car_header;
use xapple_core::bom::{BomBuilder, TreeEntry};

/// Size of the fixed `ISTC` header before the tagged info list.
pub const CSI_HEADER_SIZE: usize = 184;
/// Length of the NUL-padded rendition name embedded in the header.
pub const CSI_NAME_SIZE: usize = 128;
/// Pixel format four-character code for 8-bit BGRA.
pub const PIXEL_FORMAT_BGRA: [u8; 4] = *b"BGRA";
/// Layout identifier for a one-part image.
pub const LAYOUT_IMAGE: u16 = 12;
/// Layout identifier for a packed bitmap atlas.
pub const LAYOUT_ATLAS: u16 = 1004;
/// Layout identifier for an internal link to a packed atlas.
pub const LAYOUT_LINK: u16 = 1003;
/// Layout identifier for a multisize image set.
pub const LAYOUT_MULTISIZE: u16 = 1010;
/// Layout identifier for a color.
pub const LAYOUT_COLOR: u16 = 1009;
/// Rendition flags observed on bitmap renditions written by actool.
pub const FLAGS_BITMAP: u32 = 0x10;

/// Attribute ids used by `KEYFORMAT` blocks.
pub mod attribute {
    pub const ELEMENT: u32 = 1;
    pub const PART: u32 = 2;
    pub const SIZE: u32 = 3;
    pub const APPEARANCE: u32 = 7;
    pub const DIMENSION2: u32 = 9;
    pub const LAYER: u32 = 11;
    pub const SCALE: u32 = 12;
    pub const LOCALIZATION: u32 = 13;
    pub const IDIOM: u32 = 15;
    pub const SUBTYPE: u32 = 16;
    pub const IDENTIFIER: u32 = 17;
}

/// Token order used by actool for ordinary image sets on macOS.
pub const IMAGE_KEY_FORMAT: [u32; 8] = [
    attribute::APPEARANCE,
    attribute::LOCALIZATION,
    attribute::ELEMENT,
    attribute::PART,
    attribute::SIZE,
    attribute::IDENTIFIER,
    attribute::LAYER,
    attribute::SCALE,
];

/// Token order used by actool for catalogs that contain app icon sets on
/// macOS: the ordinary image format plus `dimension2` (the icon size class).
pub const ICON_KEY_FORMAT: [u32; 9] = [
    attribute::APPEARANCE,
    attribute::LOCALIZATION,
    attribute::ELEMENT,
    attribute::PART,
    attribute::SIZE,
    attribute::IDENTIFIER,
    attribute::DIMENSION2,
    attribute::LAYER,
    attribute::SCALE,
];

/// Token order actool uses on iOS, where idiom/subtype and scale participate.
pub const IOS_ICON_KEY_FORMAT: [u32; 9] = [
    attribute::APPEARANCE,
    attribute::LOCALIZATION,
    attribute::SCALE,
    attribute::IDIOM,
    attribute::SUBTYPE,
    attribute::DIMENSION2,
    attribute::IDENTIFIER,
    attribute::ELEMENT,
    attribute::PART,
];

/// Element token actool uses for a plain image.
pub const ELEMENT_IMAGE: u16 = 0x55;
/// Part token actool uses for a plain image.
pub const PART_IMAGE: u16 = 0xb5;
/// Part token actool uses for a named color.
pub const PART_COLOR: u16 = 0xd9;
/// Part token actool uses for a multisize image set.
pub const PART_MULTISIZE: u16 = 0xda;
/// Part token actool uses for app icon images.
pub const PART_APP_ICON: u16 = 0xdc;
/// Element token actool uses for packed bitmap atlases.
pub const ELEMENT_PACKED_ASSET: u16 = 9;

/// Errors from the rendition writers.
#[derive(Debug, PartialEq, Eq)]
pub enum RenditionError {
    /// The asset or rendition name is empty.
    EmptyName,
    /// The name does not fit the 128-byte header field (with its NUL).
    NameTooLong(usize),
    /// The image has a zero width or height.
    ZeroDimension,
    /// The pixel buffer is not `width * height * 4` bytes.
    PixelCount { expected: usize, actual: usize },
    /// A color has an unsupported number of components.
    BadComponentCount(usize),
    /// The image dimensions overflow the row size computation.
    DimensionsTooLarge { width: u32, height: u32 },
    /// The scale is zero or does not fit in a key token.
    BadScale(u32),
    /// An attribute id is not part of the key format.
    UnknownAttribute(u32),
}

impl std::fmt::Display for RenditionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RenditionError::EmptyName => write!(f, "asset name is empty"),
            RenditionError::NameTooLong(len) => {
                write!(
                    f,
                    "rendition name is {len} bytes, at most {} fit",
                    CSI_NAME_SIZE - 1
                )
            }
            RenditionError::ZeroDimension => {
                write!(f, "image width and height must be non-zero")
            }
            RenditionError::PixelCount { expected, actual } => write!(
                f,
                "pixel buffer has {actual} bytes, expected {expected} for the given dimensions"
            ),
            RenditionError::BadComponentCount(count) => {
                write!(
                    f,
                    "color has {count} components, expected 2 (gray) or 4 (RGB)"
                )
            }
            RenditionError::DimensionsTooLarge { width, height } => {
                write!(f, "image dimensions {width}x{height} are too large")
            }
            RenditionError::BadScale(scale) => {
                write!(f, "scale {scale} must be between 1 and 65535")
            }
            RenditionError::UnknownAttribute(attribute) => {
                write!(f, "attribute {attribute} is not part of the key format")
            }
        }
    }
}

impl std::error::Error for RenditionError {}

fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// Appends a tagged info-list record, padding its payload to four bytes like
/// CoreUI does.
fn push_tlv(out: &mut Vec<u8>, tag: u32, payload: &[u8]) {
    push_u32(out, tag);
    push_u32(out, payload.len() as u32);
    out.extend_from_slice(payload);
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

/// Encodes a `KEYFORMAT` block (`tmfk`): the ordered attribute ids that make
/// up a rendition key.
pub fn key_format_block(tokens: &[u32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + tokens.len() * 4);
    out.extend_from_slice(b"tmfk");
    push_u32(&mut out, 0);
    push_u32(&mut out, tokens.len() as u32);
    for token in tokens {
        push_u32(&mut out, *token);
    }
    out
}

/// A rendition key: one little-endian `u16` per `KEYFORMAT` token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenditionKey {
    tokens: Vec<u16>,
}

impl RenditionKey {
    /// Creates an all-zero key with `token_count` tokens.
    pub fn zeroed(token_count: usize) -> Self {
        Self {
            tokens: vec![0; token_count],
        }
    }

    /// Sets the token for `attribute` in a key described by `format`.
    /// Returns false when the attribute is not part of the format.
    pub fn set_attribute(&mut self, format: &[u32], attribute: u32, value: u16) -> bool {
        let Some(index) = format.iter().position(|token| *token == attribute) else {
            return false;
        };
        if let Some(slot) = self.tokens.get_mut(index) {
            *slot = value;
            true
        } else {
            false
        }
    }

    /// Token values in key format order.
    pub fn tokens(&self) -> &[u16] {
        &self.tokens
    }

    /// Serializes the key as little-endian `u16` values.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.tokens.len() * 2);
        for token in &self.tokens {
            push_u16(&mut out, *token);
        }
        out
    }
}

/// Encodes a `FACETKEYS` value: hotspot, then `(attribute, value)` pairs that
/// select the renditions belonging to one asset name.
pub fn facet_key(hot_spot: (u16, u16), attributes: &[(u16, u16)]) -> Vec<u8> {
    let mut out = Vec::with_capacity(6 + attributes.len() * 4);
    push_u16(&mut out, hot_spot.0);
    push_u16(&mut out, hot_spot.1);
    push_u16(&mut out, attributes.len() as u16);
    for (attribute, value) in attributes {
        push_u16(&mut out, *attribute);
        push_u16(&mut out, *value);
    }
    out
}

/// Encodes a `BITMAPKEYS` value. The record is a fixed header followed by one
/// `u32` per key token; the final word is a bitmask of the scales present
/// (`1 << scale`), which is what `assetutil --validate-file` checks.
pub fn bitmap_key(scale_mask: u32) -> Vec<u8> {
    let words = [
        1,
        0,
        36,
        8,
        u32::MAX,
        1,
        u32::MAX,
        u32::MAX,
        1,
        u32::MAX,
        1,
        scale_mask,
    ];
    let mut out = Vec::with_capacity(words.len() * 4);
    for word in words {
        push_u32(&mut out, word);
    }
    out
}

/// Bytes per row CoreUI uses for a BGRA bitmap: the pixel row rounded up to
/// 32 bytes.
pub fn bytes_per_row(width: u32) -> Option<u32> {
    width
        .checked_mul(4)?
        .checked_add(31)
        .map(|value| value & !31)
}

/// Encodes an `MLEC` payload, LZFSE-compressing the padded rows when that
/// makes the payload smaller. Compression type 4 is LZFSE; type 0 is raw.
fn mlec(pixels: &[u8], width: u32, height: u32, stride: u32) -> Vec<u8> {
    let row_bytes = width as usize * 4;
    let mut rows = Vec::with_capacity(stride as usize * height as usize);
    for row in 0..height as usize {
        let start = row * row_bytes;
        rows.extend_from_slice(&pixels[start..start + row_bytes]);
        rows.resize(rows.len() + (stride as usize - row_bytes), 0);
    }
    let mut compressed = Vec::new();
    let compressed = match lzfse_rust::encode_bytes(&rows, &mut compressed) {
        Ok(_) if compressed.len() < rows.len() => Some(compressed),
        _ => None,
    };
    let (compression, data) = match &compressed {
        Some(data) => (4u32, data.as_slice()),
        None => (0u32, rows.as_slice()),
    };
    let mut out = Vec::with_capacity(16 + data.len());
    out.extend_from_slice(b"MLEC");
    push_u32(&mut out, 0); // flags: not chunked
    push_u32(&mut out, compression);
    push_u32(&mut out, data.len() as u32);
    out.extend_from_slice(data);
    out
}

/// A BGRA image to write as a single `ISTC` rendition.
#[derive(Clone, Copy, Debug)]
pub struct BgraImage<'a> {
    /// Source name recorded in the header, typically `Asset.png`.
    pub name: &'a str,
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Scale factor (1 for 1x).
    pub scale: u32,
    /// Premultiplied BGRA pixels, `width * height * 4` bytes, top row first.
    pub pixels: &'a [u8],
}

/// Encodes an `ISTC` record for one uncompressed BGRA image.
/// Starts a CSI (`ISTC`) record with the 184-byte fixed header. The caller
/// completes it with [`csi_finish`].
fn csi_begin(
    name: &str,
    flags: u32,
    width: u32,
    height: u32,
    scale: u32,
    pixel_format: [u8; 4],
    color_space: u32,
    layout: u16,
) -> Result<Vec<u8>, RenditionError> {
    if name.is_empty() {
        return Err(RenditionError::EmptyName);
    }
    if name.len() >= CSI_NAME_SIZE {
        return Err(RenditionError::NameTooLong(name.len()));
    }
    if scale == 0 || scale > u16::MAX as u32 {
        return Err(RenditionError::BadScale(scale));
    }
    let mut out = Vec::with_capacity(CSI_HEADER_SIZE);
    out.extend_from_slice(b"ISTC");
    push_u32(&mut out, 1); // version
    push_u32(&mut out, flags);
    push_u32(&mut out, width);
    push_u32(&mut out, height);
    push_u32(&mut out, scale * 100);
    out.extend_from_slice(&pixel_format);
    push_u32(&mut out, color_space);
    push_u32(&mut out, 0); // modification date
    push_u16(&mut out, layout);
    push_u16(&mut out, 0);
    let mut name_field = [0u8; CSI_NAME_SIZE];
    name_field[..name.len()].copy_from_slice(name.as_bytes());
    out.extend_from_slice(&name_field);
    debug_assert_eq!(out.len(), CSI_HEADER_SIZE - 16);
    Ok(out)
}

/// Appends the info list and payload to a header from [`csi_begin`].
fn csi_finish(mut header: Vec<u8>, info: &[u8], payload: &[u8]) -> Vec<u8> {
    push_u32(&mut header, info.len() as u32);
    push_u32(&mut header, 1);
    push_u32(&mut header, 0);
    push_u32(&mut header, payload.len() as u32);
    debug_assert_eq!(header.len(), CSI_HEADER_SIZE);
    header.extend_from_slice(info);
    header.extend_from_slice(payload);
    header
}

fn slices_tlv(width: u32, height: u32) -> Vec<u8> {
    let mut slices = Vec::new();
    push_u32(&mut slices, 1); // one slice
    for value in [0, 0, width, height] {
        push_u32(&mut slices, value);
    }
    let mut info = Vec::new();
    push_tlv(&mut info, 0x3E9, &slices);
    info
}

fn metrics_tlv(width: u32, height: u32) -> Vec<u8> {
    let mut metrics = Vec::new();
    push_u32(&mut metrics, 1); // one metrics entry
    for value in [0, 0, 0, 0, width, height] {
        push_u32(&mut metrics, value);
    }
    let mut info = Vec::new();
    push_tlv(&mut info, 0x3EB, &metrics);
    info
}

fn composition_tlv(opacity: f32) -> Vec<u8> {
    let mut composition = Vec::new();
    push_u32(&mut composition, 0); // blend mode
    push_u32(&mut composition, opacity.to_bits());
    let mut info = Vec::new();
    push_tlv(&mut info, 0x3EC, &composition);
    info
}

fn bitmap_info_tlv() -> Vec<u8> {
    let mut info = Vec::new();
    push_tlv(&mut info, 0x3EE, &1u32.to_le_bytes());
    info
}

/// Encodes an `ISTC` record for one uncompressed BGRA image.
pub fn istc_image(image: &BgraImage<'_>) -> Result<Vec<u8>, RenditionError> {
    if image.width == 0 || image.height == 0 {
        return Err(RenditionError::ZeroDimension);
    }
    let expected = (image.width as usize)
        .checked_mul(image.height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or(RenditionError::DimensionsTooLarge {
            width: image.width,
            height: image.height,
        })?;
    if image.pixels.len() != expected {
        return Err(RenditionError::PixelCount {
            expected,
            actual: image.pixels.len(),
        });
    }
    let stride = bytes_per_row(image.width).ok_or(RenditionError::DimensionsTooLarge {
        width: image.width,
        height: image.height,
    })?;
    stride
        .checked_mul(image.height)
        .ok_or(RenditionError::DimensionsTooLarge {
            width: image.width,
            height: image.height,
        })?;

    let payload = mlec(image.pixels, image.width, image.height, stride);

    let mut info = slices_tlv(image.width, image.height);
    info.extend(metrics_tlv(image.width, image.height));
    info.extend(composition_tlv(1.0));
    info.extend(bitmap_info_tlv());
    push_tlv(&mut info, 0x3EF, &stride.to_le_bytes());

    let header = csi_begin(
        image.name,
        FLAGS_BITMAP,
        image.width,
        image.height,
        image.scale,
        PIXEL_FORMAT_BGRA,
        1,
        LAYOUT_IMAGE,
    )?;
    Ok(csi_finish(header, &info, &payload))
}

/// Encodes an `ISTC` record for a color (`RLOC` payload).
///
/// `color_space_id` is 1 for sRGB, 2 for gray and 3 for display-P3 (observed
/// from actool). `components` are straight (non-premultiplied) values: four
/// for RGB spaces, two for gray.
pub fn istc_color(
    name: &str,
    color_space_id: u32,
    components: &[f64],
) -> Result<Vec<u8>, RenditionError> {
    if name.is_empty() {
        return Err(RenditionError::EmptyName);
    }
    if name.len() >= CSI_NAME_SIZE {
        return Err(RenditionError::NameTooLong(name.len()));
    }
    if components.len() != 2 && components.len() != 4 {
        return Err(RenditionError::BadComponentCount(components.len()));
    }

    let mut payload = Vec::with_capacity(16 + components.len() * 8);
    payload.extend_from_slice(b"RLOC");
    push_u32(&mut payload, 1); // version
    push_u32(&mut payload, color_space_id);
    push_u32(&mut payload, components.len() as u32);
    for component in components {
        payload.extend_from_slice(&component.to_le_bytes());
    }

    let mut info = Vec::new();
    let mut composition = Vec::new();
    push_u32(&mut composition, 0); // blend mode
    push_u32(&mut composition, 1.0f32.to_bits()); // opacity
    push_tlv(&mut info, 0x3EC, &composition);
    push_tlv(&mut info, 0x3EE, &1u32.to_le_bytes());

    let mut out = Vec::with_capacity(CSI_HEADER_SIZE + info.len() + payload.len());
    out.extend_from_slice(b"ISTC");
    push_u32(&mut out, 1); // version
    push_u32(&mut out, 0); // flags
    push_u32(&mut out, 0); // width
    push_u32(&mut out, 0); // height
    push_u32(&mut out, 0); // scale
    push_u32(&mut out, 0); // pixel format
    push_u32(&mut out, 0); // color space
    push_u32(&mut out, 0); // modification date
    push_u16(&mut out, LAYOUT_COLOR);
    push_u16(&mut out, 0);
    let mut name_field = [0u8; CSI_NAME_SIZE];
    name_field[..name.len()].copy_from_slice(name.as_bytes());
    out.extend_from_slice(&name_field);
    push_u32(&mut out, info.len() as u32);
    push_u32(&mut out, 1);
    push_u32(&mut out, 0);
    push_u32(&mut out, payload.len() as u32);
    debug_assert_eq!(out.len(), CSI_HEADER_SIZE);
    out.extend_from_slice(&info);
    out.extend_from_slice(&payload);
    Ok(out)
}

/// Encodes an `ISTC` record for a packed atlas of BGRA icons.
pub fn istc_atlas(
    name: &str,
    width: u32,
    height: u32,
    scale: u32,
    pixels: &[u8],
) -> Result<Vec<u8>, RenditionError> {
    if width == 0 || height == 0 {
        return Err(RenditionError::ZeroDimension);
    }
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or(RenditionError::DimensionsTooLarge { width, height })?;
    if pixels.len() != expected {
        return Err(RenditionError::PixelCount {
            expected,
            actual: pixels.len(),
        });
    }
    let stride =
        bytes_per_row(width).ok_or(RenditionError::DimensionsTooLarge { width, height })?;
    let payload = mlec(pixels, width, height, stride);
    let mut info = slices_tlv(width, height);
    info.extend(composition_tlv(1.0));
    info.extend(bitmap_info_tlv());
    push_tlv(&mut info, 0x3EF, &stride.to_le_bytes());
    let header = csi_begin(
        name,
        0,
        width,
        height,
        scale,
        PIXEL_FORMAT_BGRA,
        1,
        LAYOUT_ATLAS,
    )?;
    Ok(csi_finish(header, &info, &payload))
}

/// Encodes an `ISTC` record that links a small icon into a packed atlas.
///
/// `x`/`y` are the crop origin inside the atlas; CoreUI treats `y` as
/// bottom-up, so callers place the icon at `y = atlas_height - top - height`.
pub fn istc_link(
    name: &str,
    width: u32,
    height: u32,
    scale: u32,
    appearance: u16,
    x: u32,
    y: u32,
) -> Result<Vec<u8>, RenditionError> {
    if width == 0 || height == 0 {
        return Err(RenditionError::ZeroDimension);
    }
    let mut link = Vec::new();
    link.extend_from_slice(b"KLNI");
    push_u32(&mut link, 0); // flags
    for value in [x, y, width, height] {
        push_u32(&mut link, value);
    }
    push_u16(&mut link, LAYOUT_IMAGE);
    let mut pairs = vec![(1u16, 9u16), (2, 0xb5), (12, scale as u16)];
    if appearance != 0 {
        pairs.push((7, appearance));
    }
    pairs.push((0, 0));
    push_u32(&mut link, (pairs.len() * 4) as u32);
    for (attribute, value) in pairs {
        push_u16(&mut link, attribute);
        push_u16(&mut link, value);
    }

    let mut info = slices_tlv(width, height);
    info.extend(metrics_tlv(width, height));
    push_tlv(&mut info, 0x3F2, &link);
    info.extend(composition_tlv(1.0));
    info.extend(bitmap_info_tlv());
    let header = csi_begin(
        name,
        0,
        width,
        height,
        scale,
        PIXEL_FORMAT_BGRA,
        1,
        LAYOUT_LINK,
    )?;
    Ok(csi_finish(header, &info, &[]))
}

/// Encodes the multisize image set record listing the point sizes present.
/// Each entry is `(width, height, size index)`.
pub fn istc_sism(name: &str, sizes: &[(u32, u32, u32)]) -> Result<Vec<u8>, RenditionError> {
    let mut payload = Vec::new();
    payload.extend_from_slice(b"SISM");
    push_u32(&mut payload, 1); // version
    push_u32(&mut payload, sizes.len() as u32);
    for (width, height, index) in sizes {
        push_u32(&mut payload, *width);
        push_u32(&mut payload, *height);
        push_u32(&mut payload, *index);
    }
    let mut info = composition_tlv(0.0);
    info.extend(bitmap_info_tlv());
    let header = csi_begin(name, 0, 0, 0, 1, [0; 4], 0, LAYOUT_MULTISIZE)?;
    Ok(csi_finish(header, &info, &payload))
}

/// Encodes a `BITMAPKEYS` value from every rendition key belonging to one
/// asset: one `u32` per key format token, holding the bitmask of values seen
/// (or all-ones for attributes that cannot be masked). The first four words
/// are a version, zero, the byte length of the mask and the mask count.
pub fn bitmap_key_value(format: &[u32], keys: &[&[u16]]) -> Vec<u8> {
    let mut masks = Vec::with_capacity(format.len());
    for (index, attribute) in format.iter().enumerate() {
        let mask = if *attribute == attribute::APPEARANCE {
            u32::MAX
        } else {
            let mut mask = 0u32;
            let mut wildcard = false;
            for key in keys {
                let token = key.get(index).copied().unwrap_or(0) as u32;
                match 1u32.checked_shl(token) {
                    Some(bit) => mask |= bit,
                    None => wildcard = true,
                }
            }
            if wildcard { u32::MAX } else { mask }
        };
        masks.push(mask);
    }
    let mut out = Vec::with_capacity(16 + masks.len() * 4);
    push_u32(&mut out, 1);
    push_u32(&mut out, 0);
    push_u32(&mut out, (masks.len() as u32 + 1) * 4);
    push_u32(&mut out, masks.len() as u32);
    for mask in masks {
        push_u32(&mut out, mask);
    }
    out
}

/// Placeholder identifier for an asset name.
///
/// Apple assigns the `kCRThemeIdentifierName` token a 16-bit value per asset
/// name, but no standard hash reproduces the observed values (`Image` =
/// 0x8d7a, `AccentColor` = 0x4fc3, ...). The token only has to agree between
/// the rendition key and `FACETKEYS`, so we use a stable FNV-1a value until
/// the real scheme is known.
pub fn identifier_for_name(name: &str) -> u16 {
    let mut hash = 0x811c9dc5u32;
    for byte in name.bytes() {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(0x01000193);
    }
    let value = hash as u16;
    if value == 0 { 1 } else { value }
}

/// Everything needed to pack one BGRA image into a minimal `Assets.car`.
#[derive(Clone, Copy, Debug)]
pub struct ImageAsset<'a> {
    /// Catalog asset (facet) name, e.g. `Image`.
    pub name: &'a str,
    /// Identifier token shared by the key and `FACETKEYS`.
    pub identifier: u16,
    /// Image to store.
    pub image: BgraImage<'a>,
}

/// Packs a single BGRA image into a complete `Assets.car` with a minimal
/// `CARHEADER`, `KEYFORMAT`, `FACETKEYS`, `RENDITIONS` and `BITMAPKEYS`.
pub fn pack_image(asset: &ImageAsset<'_>) -> Result<Vec<u8>, RenditionError> {
    if asset.name.is_empty() {
        return Err(RenditionError::EmptyName);
    }
    let format = IMAGE_KEY_FORMAT;
    let mut key = RenditionKey::zeroed(format.len());
    for (attribute, value) in [
        (attribute::ELEMENT, ELEMENT_IMAGE),
        (attribute::PART, PART_IMAGE),
        (attribute::IDENTIFIER, asset.identifier),
        (attribute::SCALE, asset.image.scale as u16),
    ] {
        if !key.set_attribute(&format, attribute, value) {
            return Err(RenditionError::UnknownAttribute(attribute));
        }
    }

    let istc = istc_image(&asset.image)?;

    let mut builder = BomBuilder::new();

    let header = builder.add_block(car_header::minimal(1));
    builder.add_var("CARHEADER", header);

    let istc_block = builder.add_block(istc);
    let key_block = builder.add_block(key.to_bytes());
    builder.add_tree(
        "RENDITIONS",
        &[TreeEntry {
            value: istc_block,
            key: key_block,
        }],
        false,
    );

    let name_block = builder.add_block(asset.name.as_bytes().to_vec());
    let attributes: Vec<(u16, u16)> = format
        .iter()
        .zip(key.tokens())
        .filter(|(attribute, value)| **attribute != attribute::SCALE && **value != 0)
        .map(|(attribute, value)| (*attribute as u16, *value))
        .collect();
    let facet_block = builder.add_block(facet_key((0, 0), &attributes));
    builder.add_tree(
        "FACETKEYS",
        &[TreeEntry {
            value: facet_block,
            key: name_block,
        }],
        false,
    );

    let key_format_block = builder.add_block(key_format_block(&format));
    builder.add_var("KEYFORMAT", key_format_block);

    let bitmap_block = builder.add_block(bitmap_key(
        1u32.checked_shl(asset.image.scale).unwrap_or(u32::MAX),
    ));
    builder.add_tree(
        "BITMAPKEYS",
        &[TreeEntry {
            value: bitmap_block,
            key: asset.identifier as u32,
        }],
        true,
    );

    Ok(builder.build())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_format_matches_recorded_block() {
        // KEYFORMAT block from the images fixture.
        let expected = [
            0x74, 0x6d, 0x66, 0x6b, 0, 0, 0, 0, 8, 0, 0, 0, 7, 0, 0, 0, 13, 0, 0, 0, 1, 0, 0, 0, 2,
            0, 0, 0, 3, 0, 0, 0, 17, 0, 0, 0, 11, 0, 0, 0, 12, 0, 0, 0,
        ];
        assert_eq!(key_format_block(&IMAGE_KEY_FORMAT), expected);
    }

    #[test]
    fn key_tokens_follow_format_order() {
        let mut key = RenditionKey::zeroed(IMAGE_KEY_FORMAT.len());
        assert!(key.set_attribute(&IMAGE_KEY_FORMAT, attribute::ELEMENT, 0x55));
        assert!(key.set_attribute(&IMAGE_KEY_FORMAT, attribute::PART, 0xb5));
        assert!(key.set_attribute(&IMAGE_KEY_FORMAT, attribute::IDENTIFIER, 0x8d7a));
        assert!(key.set_attribute(&IMAGE_KEY_FORMAT, attribute::SCALE, 1));
        assert!(!key.set_attribute(&IMAGE_KEY_FORMAT, 99, 1));
        // Recorded key block of the images fixture.
        assert_eq!(
            key.to_bytes(),
            [0, 0, 0, 0, 0x55, 0, 0xb5, 0, 0, 0, 0x7a, 0x8d, 0, 0, 1, 0]
        );
    }

    #[test]
    fn facet_key_matches_recorded_block() {
        // FACETKEYS value for "Image": hotspot 0,0 and three attribute pairs.
        let expected = [
            0, 0, 0, 0, 3, 0, 1, 0, 0x55, 0, 2, 0, 0xb5, 0, 17, 0, 0x7a, 0x8d,
        ];
        assert_eq!(
            facet_key((0, 0), &[(1, 0x55), (2, 0xb5), (17, 0x8d7a)]),
            expected
        );
    }

    #[test]
    fn bitmap_key_matches_recorded_block() {
        let expected = [
            1, 0, 0, 0, 0, 0, 0, 0, 36, 0, 0, 0, 8, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 1, 0, 0, 0,
            0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 1, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 1,
            0, 0, 0, 2, 0, 0, 0,
        ];
        assert_eq!(bitmap_key(2), expected);
    }

    #[test]
    fn bytes_per_row_rounds_to_32() {
        assert_eq!(bytes_per_row(4), Some(32));
        assert_eq!(bytes_per_row(8), Some(32));
        assert_eq!(bytes_per_row(9), Some(64));
        assert_eq!(bytes_per_row(0), Some(0));
    }

    fn image(pixels: &[u8]) -> BgraImage<'_> {
        BgraImage {
            name: "Image.png",
            width: 2,
            height: 2,
            scale: 1,
            pixels,
        }
    }

    #[test]
    fn istc_header_fields() {
        let pixels = [0u8; 16];
        let record = istc_image(&image(&pixels)).expect("record");
        assert_eq!(&record[..4], b"ISTC");
        let word =
            |offset: usize| u32::from_le_bytes(record[offset..offset + 4].try_into().unwrap());
        assert_eq!(word(4), 1);
        assert_eq!(word(8), FLAGS_BITMAP);
        assert_eq!(word(12), 2, "width");
        assert_eq!(word(16), 2, "height");
        assert_eq!(word(20), 100, "scale");
        assert_eq!(&record[24..28], b"BGRA");
        assert_eq!(word(28), 1, "color space");
        assert_eq!(
            u16::from_le_bytes(record[36..38].try_into().unwrap()),
            LAYOUT_IMAGE
        );
        assert_eq!(&record[40..49], b"Image.png");
        assert_eq!(
            word(168) as usize,
            record.len() - CSI_HEADER_SIZE - word(180) as usize
        );
        assert_eq!(word(172), 1);
        assert_eq!(word(176), 0);
        assert_eq!(
            word(180) as usize,
            record.len() - CSI_HEADER_SIZE - word(168) as usize
        );
        assert_eq!(
            &record[CSI_HEADER_SIZE + word(168) as usize..][..4],
            b"MLEC"
        );
    }

    #[test]
    fn istc_rejects_wrong_pixel_count() {
        let pixels = [0u8; 15];
        assert_eq!(
            istc_image(&image(&pixels)),
            Err(RenditionError::PixelCount {
                expected: 16,
                actual: 15
            })
        );
    }

    #[test]
    fn istc_rejects_empty_dimensions() {
        let empty = BgraImage {
            name: "Empty.png",
            width: 0,
            height: 1,
            scale: 1,
            pixels: &[],
        };
        assert_eq!(istc_image(&empty), Err(RenditionError::ZeroDimension));
    }

    #[test]
    fn pack_image_produces_expected_blocks() {
        let pixels: Vec<u8> = (0..16).collect();
        let car = pack_image(&ImageAsset {
            name: "Image",
            identifier: 0x8d7a,
            image: image(&pixels),
        })
        .expect("pack");
        let store = xapple_core::bom::BomStore::parse(&car).expect("parse packed car");
        let names: Vec<&str> = store.vars().iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            [
                "CARHEADER",
                "RENDITIONS",
                "FACETKEYS",
                "KEYFORMAT",
                "BITMAPKEYS"
            ]
        );
        let renditions = store.tree("RENDITIONS").expect("RENDITIONS");
        assert_eq!(renditions.entries.len(), 1);
        let value = store
            .block(renditions.entries[0].value)
            .expect("ISTC block");
        assert!(value.starts_with(b"ISTC"));
        let key = store.block(renditions.entries[0].key).expect("key block");
        assert_eq!(key.len(), 16);
        let facets = store.tree("FACETKEYS").expect("FACETKEYS");
        assert_eq!(facets.entries.len(), 1);
        assert_eq!(
            store.block(facets.entries[0].key),
            Some(b"Image".as_slice())
        );
        let bitmaps = store.tree("BITMAPKEYS").expect("BITMAPKEYS");
        assert_eq!(bitmaps.flags, 1);
        assert_eq!(bitmaps.entries[0].key, 0x8d7a);
        assert_eq!(
            store.block(bitmaps.entries[0].value).map(<[u8]>::len),
            Some(48)
        );
    }
}
