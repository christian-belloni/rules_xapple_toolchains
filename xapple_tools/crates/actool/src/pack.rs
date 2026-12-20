//! Packs a parsed asset catalog into an `Assets.car`.
//!
//! The output mirrors the shapes actool produces for the client catalogs:
//! one `RENDITIONS` entry per image/color/icon variant, one `FACETKEYS` entry
//! per asset, `APPEARANCEKEYS` when dark variants exist, and one inline
//! `BITMAPKEYS` entry per asset with a mask of the key values present.
//!
//! Packed content follows actool's scheme: images and small app icons of the
//! same `(appearance, scale)` share one BGRA atlas (`ZZZZPackedAsset-*`) and
//! are referenced by `KLNI` links; larger icons and singleton images are
//! stored directly. macOS app icon sets also carry a `SISM` multisize record.

use crate::car_header;
use crate::catalog::{AppIconSet, Appearance, Asset, Catalog, ImageSet};
use crate::image;
use crate::rendition::{
    self, BgraImage, RenditionKey, attribute, facet_key, istc_atlas, istc_color, istc_image,
    istc_link, istc_sism, key_format_block,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use xapple_core::bom::{BomBuilder, TreeEntry};

/// Icons up to this pixel size are packed into an atlas; larger ones are
/// stored as ordinary bitmaps, matching actool's macOS output.
const MAX_PACKED_ICON: u32 = 128;

/// Result of packing a catalog.
#[derive(Debug)]
pub struct PackedCatalog {
    /// Serialized BOM archive.
    pub bytes: Vec<u8>,
    /// Assets that were skipped, with the reason.
    pub warnings: Vec<String>,
    /// App icon sets that were compiled.
    pub app_icons: Vec<IconSetOutput>,
}

/// A compiled app icon set, kept for `.icns` generation.
#[derive(Debug, Clone)]
pub struct IconSetOutput {
    /// Icon set name (`AppIcon`).
    pub name: String,
    /// Icon images sorted by point size and scale.
    pub images: Vec<IconImage>,
}

/// One image of an app icon set.
#[derive(Debug, Clone)]
pub struct IconImage {
    /// Point size (16, 32, 128, ...).
    pub point_size: u32,
    /// Scale factor.
    pub scale: u32,
    /// Pixel width (point size times scale).
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// Premultiplied BGRA pixels.
    pub bgra: Vec<u8>,
}

/// Options that influence packing but not the catalog contents.
#[derive(Debug, Default, Clone)]
pub struct PackOptions {
    /// rules_apple target devices (`iphone`, `ipad`, `mac`, ...). Used to
    /// decide which idiom renditions an iOS app icon needs.
    pub target_devices: Vec<String>,
}

struct Facet {
    name: String,
    identifier: u16,
    pairs: Vec<(u16, u16)>,
    keys: Vec<Vec<u16>>,
}

struct ImageRendition {
    filename: String,
    scale: u32,
    appearance: Appearance,
    width: u32,
    height: u32,
    bgra: Vec<u8>,
}

/// A rendition key that belongs to one facet (or to no facet for atlases).
struct PlannedKey {
    key: RenditionKey,
    facet: Option<usize>,
}

/// A rendition waiting to be emitted. Packed items of the same appearance and
/// scale share one atlas, whether they come from an image set or an app icon.
enum Planned {
    Direct {
        key: PlannedKey,
        istc: Vec<u8>,
    },
    Packed {
        appearance: u16,
        scale: u32,
        name: String,
        width: u32,
        height: u32,
        bgra: Vec<u8>,
        key: PlannedKey,
    },
}

fn set_key(
    key: &mut RenditionKey,
    format: &[u32],
    attribute: u32,
    value: u16,
) -> Result<(), String> {
    if key.set_attribute(format, attribute, value) {
        Ok(())
    } else {
        Err(format!(
            "attribute {attribute} is not part of the key format"
        ))
    }
}

fn make_key(format: &[u32], values: &[(u32, u16)]) -> Result<RenditionKey, String> {
    let mut key = RenditionKey::zeroed(format.len());
    for (attribute, value) in values {
        set_key(&mut key, format, *attribute, *value)?;
    }
    Ok(key)
}

fn plan_key(
    format: &[u32],
    values: &[(u32, u16)],
    facet: Option<usize>,
) -> Result<PlannedKey, String> {
    Ok(PlannedKey {
        key: make_key(format, values)?,
        facet,
    })
}

fn push_rendition(renditions: &mut Vec<(Vec<u8>, Vec<u8>)>, key: &RenditionKey, istc: Vec<u8>) {
    renditions.push((key.to_bytes(), istc));
}

fn parse_point_size(size: &str) -> Option<u32> {
    size.split('x').next()?.parse().ok()
}

fn is_macos_icon(set: &AppIconSet) -> bool {
    !set.entries.is_empty() && set.entries.iter().all(|entry| entry.idiom == "mac")
}

fn ios_icon_idioms(options: &PackOptions) -> Vec<u16> {
    let iphone = options.target_devices.is_empty()
        || options
            .target_devices
            .iter()
            .any(|device| device == "iphone");
    let ipad = options.target_devices.iter().any(|device| device == "ipad");
    match (iphone, ipad) {
        (true, true) => vec![1, 2],
        (false, true) => vec![2],
        _ => vec![1],
    }
}

fn icon_name(point_size: u32, scale: u32) -> String {
    format!("icon-{point_size}x{point_size}@{scale}x.png")
}

fn decode_icon_images(set: &AppIconSet) -> Result<Vec<IconImage>, String> {
    let mut images = Vec::new();
    for entry in &set.entries {
        let path = set.directory.join(&entry.filename);
        let decoded = image::read_png(&path)?;
        let point_size = parse_point_size(&entry.size)
            .ok_or_else(|| format!("{}: bad icon size '{}'", path.display(), entry.size))?;
        images.push(IconImage {
            point_size,
            scale: entry.scale,
            width: decoded.width,
            height: decoded.height,
            bgra: decoded.bgra,
        });
    }
    images.sort_by_key(|image| (image.point_size, image.scale));
    Ok(images)
}

fn size_indices(images: &[IconImage]) -> (Vec<u32>, HashMap<u32, u32>) {
    let mut point_sizes: Vec<u32> = images.iter().map(|image| image.point_size).collect();
    point_sizes.sort_unstable();
    point_sizes.dedup();
    let index_of = point_sizes
        .iter()
        .enumerate()
        .map(|(index, size)| (*size, index as u32 + 1))
        .collect();
    (point_sizes, index_of)
}

/// Packs images into a vertical strip atlas. Returns width, height, tightly
/// packed pixels and the top offset of each image.
fn pack_atlas(images: &[(u32, u32, &[u8])]) -> (u32, u32, Vec<u8>, Vec<u32>) {
    let width = images.iter().map(|(width, _, _)| *width).max().unwrap_or(0);
    let height: u32 = images.iter().map(|(_, height, _)| *height).sum();
    let stride = width as usize * 4;
    let mut pixels = vec![0u8; stride * height as usize];
    let mut tops = Vec::with_capacity(images.len());
    let mut top = 0u32;
    for (image_width, image_height, data) in images {
        let row_bytes = *image_width as usize * 4;
        for row in 0..*image_height as usize {
            let source = row * row_bytes;
            let destination = (top as usize + row) * stride;
            pixels[destination..destination + row_bytes]
                .copy_from_slice(&data[source..source + row_bytes]);
        }
        tops.push(top);
        top += image_height;
    }
    (width, height, pixels, tops)
}

fn pack_macos_app_icon(
    set: &AppIconSet,
    format: &[u32],
    identifier: u16,
    facet: usize,
    planned: &mut Vec<Planned>,
) -> Result<IconSetOutput, String> {
    let images = decode_icon_images(set)?;
    let (point_sizes, index_of) = size_indices(&images);
    let sizes: Vec<(u32, u32, u32)> = point_sizes
        .iter()
        .map(|size| (*size, *size, index_of[size]))
        .collect();

    let sism_key = plan_key(
        format,
        &[
            (attribute::ELEMENT, rendition::ELEMENT_IMAGE),
            (attribute::PART, rendition::PART_MULTISIZE),
            (attribute::IDENTIFIER, identifier),
            (attribute::DIMENSION2, 0),
            (attribute::SCALE, 1),
        ],
        Some(facet),
    )?;
    planned.push(Planned::Direct {
        key: sism_key,
        istc: istc_sism(&set.name, &sizes).map_err(|err| err.to_string())?,
    });

    for icon in &images {
        let key = plan_key(
            format,
            &[
                (attribute::ELEMENT, rendition::ELEMENT_IMAGE),
                (attribute::PART, rendition::PART_APP_ICON),
                (attribute::IDENTIFIER, identifier),
                (attribute::DIMENSION2, index_of[&icon.point_size] as u16),
                (attribute::SCALE, icon.scale as u16),
            ],
            Some(facet),
        )?;
        if icon.width.max(icon.height) <= MAX_PACKED_ICON {
            planned.push(Planned::Packed {
                appearance: 0,
                scale: icon.scale,
                name: icon_name(icon.point_size, icon.scale),
                width: icon.width,
                height: icon.height,
                bgra: icon.bgra.clone(),
                key,
            });
        } else {
            planned.push(Planned::Direct {
                key,
                istc: istc_image(&BgraImage {
                    name: &icon_name(icon.point_size, icon.scale),
                    width: icon.width,
                    height: icon.height,
                    scale: icon.scale,
                    pixels: &icon.bgra,
                })
                .map_err(|err| err.to_string())?,
            });
        }
    }
    Ok(IconSetOutput {
        name: set.name.clone(),
        images,
    })
}

fn pack_ios_app_icon(
    set: &AppIconSet,
    format: &[u32],
    identifier: u16,
    options: &PackOptions,
    facet: usize,
    planned: &mut Vec<Planned>,
) -> Result<IconSetOutput, String> {
    let images = decode_icon_images(set)?;
    let (point_sizes, index_of) = size_indices(&images);
    let sizes: Vec<(u32, u32, u32)> = point_sizes
        .iter()
        .map(|size| (*size, *size, index_of[size]))
        .collect();
    let icon = images
        .iter()
        .max_by_key(|image| image.width)
        .ok_or_else(|| "app icon set has no images".to_string())?;
    let source_name = format!(
        "{}.png",
        set.directory
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(&set.name)
    );

    for idiom in ios_icon_idioms(options) {
        let sism_key = plan_key(
            format,
            &[
                (attribute::SCALE, 1),
                (attribute::IDIOM, idiom),
                (attribute::DIMENSION2, 0),
                (attribute::IDENTIFIER, identifier),
                (attribute::ELEMENT, rendition::ELEMENT_IMAGE),
                (attribute::PART, rendition::PART_MULTISIZE),
            ],
            Some(facet),
        )?;
        planned.push(Planned::Direct {
            key: sism_key,
            istc: istc_sism(&set.name, &sizes).map_err(|err| err.to_string())?,
        });

        let bitmap_key = plan_key(
            format,
            &[
                (attribute::SCALE, 1),
                (attribute::IDIOM, idiom),
                (attribute::DIMENSION2, index_of[&icon.point_size] as u16),
                (attribute::IDENTIFIER, identifier),
                (attribute::ELEMENT, rendition::ELEMENT_IMAGE),
                (attribute::PART, rendition::PART_APP_ICON),
            ],
            Some(facet),
        )?;
        planned.push(Planned::Direct {
            key: bitmap_key,
            istc: istc_image(&BgraImage {
                name: &source_name,
                width: icon.width,
                height: icon.height,
                scale: icon.scale,
                pixels: &icon.bgra,
            })
            .map_err(|err| err.to_string())?,
        });
    }
    Ok(IconSetOutput {
        name: set.name.clone(),
        images,
    })
}

/// Emits the planned renditions: one atlas per (appearance, scale) group,
/// then a link or direct record for every item, recording facet keys.
fn emit(
    planned: Vec<Planned>,
    facets: &mut [Facet],
    renditions: &mut Vec<(Vec<u8>, Vec<u8>)>,
    format: &[u32],
) -> Result<(), String> {
    let mut groups: BTreeMap<(u16, u32), Vec<usize>> = BTreeMap::new();
    for (index, item) in planned.iter().enumerate() {
        if let Planned::Packed {
            appearance, scale, ..
        } = item
        {
            groups.entry((*appearance, *scale)).or_default().push(index);
        }
    }
    for ((appearance, scale), indices) in groups {
        let atlas_images: Vec<(u32, u32, &[u8])> = indices
            .iter()
            .map(|index| match &planned[*index] {
                Planned::Packed {
                    width,
                    height,
                    bgra,
                    ..
                } => (*width, *height, bgra.as_slice()),
                _ => unreachable!("group only holds packed items"),
            })
            .collect();
        let (atlas_width, atlas_height, pixels, tops) = pack_atlas(&atlas_images);
        let atlas_name = format!("ZZZZPackedAsset-{scale}.1.0-gamut0");
        let atlas_key = make_key(
            format,
            &[
                (attribute::APPEARANCE, appearance),
                (attribute::ELEMENT, rendition::ELEMENT_PACKED_ASSET),
                (attribute::PART, rendition::PART_IMAGE),
                (attribute::SCALE, scale as u16),
            ],
        )?;
        push_rendition(
            renditions,
            &atlas_key,
            istc_atlas(&atlas_name, atlas_width, atlas_height, scale, &pixels)
                .map_err(|err| err.to_string())?,
        );
        for (index, top) in indices.iter().zip(tops) {
            let Planned::Packed {
                name,
                width,
                height,
                key,
                ..
            } = &planned[*index]
            else {
                unreachable!("group only holds packed items")
            };
            let y = atlas_height - top - height;
            push_rendition(
                renditions,
                &key.key,
                istc_link(name, *width, *height, scale, appearance, 0, y)
                    .map_err(|err| err.to_string())?,
            );
            if let Some(facet) = key.facet {
                facets[facet].keys.push(key.key.tokens().to_vec());
            }
        }
    }
    for item in planned {
        if let Planned::Direct { key, istc } = item {
            push_rendition(renditions, &key.key, istc);
            if let Some(facet) = key.facet {
                facets[facet].keys.push(key.key.tokens().to_vec());
            }
        }
    }
    Ok(())
}

/// Packs every supported asset in `catalog`, honoring `options`.
pub fn pack_with_options(
    catalog: &Catalog,
    options: &PackOptions,
) -> Result<PackedCatalog, String> {
    let mut has_mac_icons = false;
    let mut has_ios_icons = false;
    for asset in &catalog.assets {
        if let Asset::AppIcon(set) = asset {
            if is_macos_icon(set) {
                has_mac_icons = true;
            } else {
                has_ios_icons = true;
            }
        }
    }
    let format: Vec<u32> = if has_mac_icons {
        rendition::ICON_KEY_FORMAT.to_vec()
    } else if has_ios_icons {
        rendition::IOS_ICON_KEY_FORMAT.to_vec()
    } else {
        rendition::IMAGE_KEY_FORMAT.to_vec()
    };

    let mut planned = Vec::new();
    let mut facets: Vec<Facet> = Vec::new();
    let mut renditions: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let warnings = Vec::new();
    let mut app_icons = Vec::new();
    let mut has_dark = false;

    // Ordinary images are packed into atlases across the whole catalog, so
    // they are handled before the per-asset pass.
    let image_sets: Vec<&ImageSet> = catalog
        .assets
        .iter()
        .filter_map(|asset| match asset {
            Asset::Image(set) => Some(set),
            _ => None,
        })
        .collect();
    let first_image_facet = facets.len();
    for set in &image_sets {
        let identifier = rendition::identifier_for_name(&set.name);
        facets.push(Facet {
            name: set.name.clone(),
            identifier,
            pairs: vec![
                (attribute::ELEMENT as u16, rendition::ELEMENT_IMAGE),
                (attribute::PART as u16, rendition::PART_IMAGE),
                (attribute::IDENTIFIER as u16, identifier),
            ],
            keys: Vec::new(),
        });
    }
    let mut decoded: Vec<(usize, ImageRendition)> = Vec::new();
    for (set_index, set) in image_sets.iter().enumerate() {
        for entry in &set.entries {
            let path = set.directory.join(&entry.filename);
            let image = image::read_png(&path)?;
            has_dark |= entry.appearance == Appearance::Dark;
            decoded.push((
                set_index,
                ImageRendition {
                    filename: entry.filename.clone(),
                    scale: entry.scale,
                    appearance: entry.appearance,
                    width: image.width,
                    height: image.height,
                    bgra: image.bgra,
                },
            ));
        }
    }
    let mut groups: BTreeMap<(u16, u32), Vec<(usize, &ImageRendition)>> = BTreeMap::new();
    for (set_index, image) in &decoded {
        groups
            .entry((image.appearance.token(), image.scale))
            .or_default()
            .push((*set_index, image));
    }
    for ((appearance, scale), group) in groups {
        let pack_group = group.len() >= 2;
        for (set_index, image) in group {
            let identifier = rendition::identifier_for_name(&image_sets[set_index].name);
            let key = plan_key(
                &format,
                &[
                    (attribute::APPEARANCE, appearance),
                    (attribute::ELEMENT, rendition::ELEMENT_IMAGE),
                    (attribute::PART, rendition::PART_IMAGE),
                    (attribute::IDENTIFIER, identifier),
                    (attribute::SCALE, scale as u16),
                ],
                Some(first_image_facet + set_index),
            )?;
            if pack_group {
                planned.push(Planned::Packed {
                    appearance,
                    scale,
                    name: image.filename.clone(),
                    width: image.width,
                    height: image.height,
                    bgra: image.bgra.clone(),
                    key,
                });
            } else {
                planned.push(Planned::Direct {
                    key,
                    istc: istc_image(&BgraImage {
                        name: &image.filename,
                        width: image.width,
                        height: image.height,
                        scale,
                        pixels: &image.bgra,
                    })
                    .map_err(|err| err.to_string())?,
                });
            }
        }
    }

    for asset in &catalog.assets {
        match asset {
            Asset::Image(_) => {}
            Asset::Color(set) => {
                let identifier = rendition::identifier_for_name(&set.name);
                let facet = facets.len();
                facets.push(Facet {
                    name: set.name.clone(),
                    identifier,
                    pairs: vec![
                        (attribute::ELEMENT as u16, rendition::ELEMENT_IMAGE),
                        (attribute::PART as u16, rendition::PART_COLOR),
                        (attribute::IDENTIFIER as u16, identifier),
                    ],
                    keys: Vec::new(),
                });
                for entry in &set.entries {
                    let key = plan_key(
                        &format,
                        &[
                            (attribute::APPEARANCE, entry.appearance.token()),
                            (attribute::ELEMENT, rendition::ELEMENT_IMAGE),
                            (attribute::PART, rendition::PART_COLOR),
                            (attribute::IDENTIFIER, identifier),
                            (attribute::SCALE, 1),
                        ],
                        Some(facet),
                    )?;
                    has_dark |= entry.appearance == Appearance::Dark;
                    planned.push(Planned::Direct {
                        key,
                        istc: istc_color(
                            &set.name,
                            entry.color.space.id(),
                            &entry.color.components,
                        )
                        .map_err(|err| err.to_string())?,
                    });
                }
            }
            Asset::AppIcon(set) => {
                let identifier = rendition::identifier_for_name(&set.name);
                let facet = facets.len();
                facets.push(Facet {
                    name: set.name.clone(),
                    identifier,
                    pairs: vec![
                        (attribute::ELEMENT as u16, rendition::ELEMENT_IMAGE),
                        (attribute::PART as u16, rendition::PART_APP_ICON),
                        (attribute::IDENTIFIER as u16, identifier),
                    ],
                    keys: Vec::new(),
                });
                let output = if is_macos_icon(set) {
                    pack_macos_app_icon(set, &format, identifier, facet, &mut planned)?
                } else {
                    pack_ios_app_icon(set, &format, identifier, options, facet, &mut planned)?
                };
                app_icons.push(output);
            }
        }
    }

    emit(planned, &mut facets, &mut renditions, &format)?;

    renditions.sort_by(|left, right| left.0.cmp(&right.0));
    for pair in renditions.windows(2) {
        if pair[0].0 == pair[1].0 {
            return Err("two renditions produced the same rendition key".to_string());
        }
    }
    facets.sort_by(|left, right| left.name.cmp(&right.name));
    let mut names = HashSet::new();
    let mut identifiers = HashSet::new();
    for facet in &facets {
        if !names.insert(facet.name.clone()) {
            return Err(format!("duplicate asset name '{}'", facet.name));
        }
        if !identifiers.insert(facet.identifier) {
            return Err(format!(
                "asset identifier collision on '{}' (0x{:04x})",
                facet.name, facet.identifier
            ));
        }
    }

    let mut builder = BomBuilder::new();
    let header = builder.add_block(car_header::minimal(renditions.len() as u32));
    builder.add_var("CARHEADER", header);

    let mut rendition_entries = Vec::with_capacity(renditions.len());
    for (key, istc) in &renditions {
        let value = builder.add_block(istc.clone());
        let key_block = builder.add_block(key.clone());
        rendition_entries.push(TreeEntry {
            value,
            key: key_block,
        });
    }
    builder.add_tree("RENDITIONS", &rendition_entries, false);

    let mut facet_entries = Vec::with_capacity(facets.len());
    for facet in &facets {
        let name = builder.add_block(facet.name.as_bytes().to_vec());
        let value = builder.add_block(facet_key((0, 0), &facet.pairs));
        facet_entries.push(TreeEntry { value, key: name });
    }
    builder.add_tree("FACETKEYS", &facet_entries, false);

    if has_dark {
        let mut appearances = [
            (Appearance::Any.name(), Appearance::Any.token()),
            (Appearance::Dark.name(), Appearance::Dark.token()),
        ];
        appearances.sort_by(|left, right| left.0.cmp(right.0));
        let mut entries = Vec::with_capacity(appearances.len());
        for (name, token) in appearances {
            let key = builder.add_block(name.as_bytes().to_vec());
            let value = builder.add_block(token.to_le_bytes().to_vec());
            entries.push(TreeEntry { value, key });
        }
        builder.add_tree("APPEARANCEKEYS", &entries, false);
    }

    let key_format = builder.add_block(key_format_block(&format));
    builder.add_var("KEYFORMAT", key_format);

    let mut bitmap_entries = Vec::with_capacity(facets.len());
    for facet in &facets {
        let keys: Vec<&[u16]> = facet.keys.iter().map(Vec::as_slice).collect();
        let value = builder.add_block(rendition::bitmap_key_value(&format, &keys));
        bitmap_entries.push(TreeEntry {
            value,
            key: facet.identifier as u32,
        });
    }
    bitmap_entries.sort_by_key(|entry| entry.key);
    builder.add_tree("BITMAPKEYS", &bitmap_entries, true);

    Ok(PackedCatalog {
        bytes: builder.build(),
        warnings,
        app_icons,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Color, ColorEntry, ColorSet, ImageEntry, ImageSet};
    use std::path::Path;

    fn png(path: &Path, rgba: [u8; 4]) {
        std::fs::create_dir_all(path.parent().unwrap()).expect("create imageset");
        let file = std::fs::File::create(path).expect("create png");
        let mut encoder = png::Encoder::new(file, 2, 2);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("png header");
        let mut data = Vec::new();
        for _ in 0..4 {
            data.extend_from_slice(&rgba);
        }
        writer.write_image_data(&data).expect("png data");
    }

    #[test]
    fn packs_images_and_colors_with_appearances() {
        let root = std::env::temp_dir().join(format!("xapple-pack-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let images = root.join("Photo.imageset");
        png(&images.join("base.png"), [30, 160, 220, 255]);
        png(&images.join("dark.png"), [220, 160, 30, 255]);

        let catalog = Catalog {
            assets: vec![
                Asset::Image(ImageSet {
                    name: "Photo".to_string(),
                    directory: images.clone(),
                    entries: vec![
                        ImageEntry {
                            filename: "base.png".to_string(),
                            scale: 1,
                            appearance: Appearance::Any,
                            idiom: "universal".to_string(),
                        },
                        ImageEntry {
                            filename: "dark.png".to_string(),
                            scale: 1,
                            appearance: Appearance::Dark,
                            idiom: "universal".to_string(),
                        },
                    ],
                }),
                Asset::Color(ColorSet {
                    name: "Tint".to_string(),
                    entries: vec![
                        ColorEntry {
                            appearance: Appearance::Any,
                            color: Color {
                                space: crate::catalog::ColorSpace::DisplayP3,
                                components: vec![0.6, 0.4, 0.2, 1.0],
                            },
                        },
                        ColorEntry {
                            appearance: Appearance::Dark,
                            color: Color {
                                space: crate::catalog::ColorSpace::Srgb,
                                components: vec![0.4, 0.6, 0.8, 1.0],
                            },
                        },
                    ],
                }),
            ],
        };

        let packed = pack_with_options(&catalog, &PackOptions::default()).expect("pack");
        assert!(packed.warnings.is_empty(), "{:?}", packed.warnings);
        assert!(packed.app_icons.is_empty());
        let store = xapple_core::bom::BomStore::parse(&packed.bytes).expect("parse packed");
        let renditions = store.tree("RENDITIONS").expect("RENDITIONS");
        assert_eq!(renditions.entries.len(), 4);
        let facets = store.tree("FACETKEYS").expect("FACETKEYS");
        assert_eq!(facets.entries.len(), 2);
        let appearances = store.tree("APPEARANCEKEYS").expect("APPEARANCEKEYS");
        assert_eq!(appearances.entries.len(), 2);
        let bitmaps = store.tree("BITMAPKEYS").expect("BITMAPKEYS");
        assert_eq!(bitmaps.flags, 1);
        assert_eq!(bitmaps.entries.len(), 2);
        assert!(bitmaps.entries.iter().all(|entry| {
            store.block(entry.value).map(|value| &value[44..48]) == Some(&2u32.to_le_bytes())
        }));

        let format = store
            .block(store.var("KEYFORMAT").unwrap())
            .expect("KEYFORMAT");
        assert_eq!(format, key_format_block(&rendition::IMAGE_KEY_FORMAT));

        // Appearance tokens 0 and 1 are both present, for images and colors.
        let mut appearance_tokens = Vec::new();
        for entry in &renditions.entries {
            let key = store.block(entry.key).expect("key");
            appearance_tokens.push(u16::from_le_bytes([key[0], key[1]]));
            let value = store.block(entry.value).expect("value");
            assert!(value.starts_with(b"ISTC"));
        }
        appearance_tokens.sort();
        assert_eq!(appearance_tokens, [0, 0, 1, 1]);

        // The sRGB and display-P3 colors serialize their RLOC payloads.
        let mut color_spaces = Vec::new();
        for entry in &renditions.entries {
            let value = store.block(entry.value).expect("value");
            if let Some(position) = value.windows(4).position(|window| window == b"RLOC") {
                color_spaces.push(u32::from_le_bytes(
                    value[position + 8..position + 12].try_into().unwrap(),
                ));
            }
        }
        color_spaces.sort();
        assert_eq!(color_spaces, [1, 3]);

        std::fs::remove_dir_all(root).expect("clean up");
    }

    #[test]
    fn packs_macos_app_icons_with_atlases_and_links() {
        let root = std::env::temp_dir().join(format!("xapple-icon-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let icons = root.join("AppIcon.appiconset");
        let mut entries = Vec::new();
        for (size, scale) in [(16u32, 1u32), (16, 2), (128, 2)] {
            let filename = format!("icon-{size}@{scale}x.png");
            let path = icons.join(&filename);
            std::fs::create_dir_all(&path.parent().unwrap()).unwrap();
            let file = std::fs::File::create(&path).unwrap();
            let pixels = size * scale;
            let mut encoder = png::Encoder::new(file, pixels, pixels);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer
                .write_image_data(&vec![0x40u8; (pixels * pixels * 4) as usize])
                .unwrap();
            entries.push(crate::catalog::AppIconEntry {
                filename,
                size: format!("{size}x{size}"),
                scale,
                idiom: "mac".to_string(),
            });
        }

        let catalog = Catalog {
            assets: vec![Asset::AppIcon(AppIconSet {
                name: "AppIcon".to_string(),
                directory: icons,
                entries,
            })],
        };
        let packed = pack_with_options(&catalog, &PackOptions::default()).expect("pack");
        assert_eq!(packed.app_icons.len(), 1);
        assert_eq!(packed.app_icons[0].images.len(), 3);
        let store = xapple_core::bom::BomStore::parse(&packed.bytes).expect("parse");
        let format = store.block(store.var("KEYFORMAT").unwrap()).unwrap();
        assert_eq!(format, key_format_block(&rendition::ICON_KEY_FORMAT));
        let renditions = store.tree("RENDITIONS").expect("RENDITIONS");
        // SISM + 1x atlas + 2x atlas + two links + one direct bitmap.
        assert_eq!(renditions.entries.len(), 6);
        let mut layouts = Vec::new();
        for entry in &renditions.entries {
            let value = store.block(entry.value).expect("value");
            layouts.push(u16::from_le_bytes([value[36], value[37]]));
        }
        layouts.sort();
        assert_eq!(
            layouts,
            [
                rendition::LAYOUT_IMAGE,
                rendition::LAYOUT_LINK,
                rendition::LAYOUT_LINK,
                rendition::LAYOUT_ATLAS,
                rendition::LAYOUT_ATLAS,
                rendition::LAYOUT_MULTISIZE,
            ]
        );
        let facets = store.tree("FACETKEYS").expect("FACETKEYS");
        assert_eq!(facets.entries.len(), 1);
        assert_eq!(
            store.block(facets.entries[0].key),
            Some(b"AppIcon".as_slice())
        );
        let bitmaps = store.tree("BITMAPKEYS").expect("BITMAPKEYS");
        assert_eq!(bitmaps.entries.len(), 1);
        let value = store.block(bitmaps.entries[0].value).unwrap();
        assert_eq!(u32::from_le_bytes(value[12..16].try_into().unwrap()), 9);
        // dimension2 mask covers the SISM entry (0) and point-size index 1..2.
        assert_eq!(u32::from_le_bytes(value[40..44].try_into().unwrap()), 0b111);
        assert_eq!(u32::from_le_bytes(value[48..52].try_into().unwrap()), 0b110);
        std::fs::remove_dir_all(root).expect("clean up");
    }

    #[test]
    fn packs_ios_app_icons_for_each_idiom() {
        let root =
            std::env::temp_dir().join(format!("xapple-ios-icon-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let icons = root.join("AppIcon.appiconset");
        std::fs::create_dir_all(&icons).unwrap();
        let path = icons.join("universal.png");
        let file = std::fs::File::create(&path).unwrap();
        let mut encoder = png::Encoder::new(file, 16, 16);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&vec![0x40u8; 16 * 16 * 4]).unwrap();
        drop(writer);

        let catalog = Catalog {
            assets: vec![Asset::AppIcon(AppIconSet {
                name: "AppIcon".to_string(),
                directory: icons,
                entries: vec![crate::catalog::AppIconEntry {
                    filename: "universal.png".to_string(),
                    size: "1024x1024".to_string(),
                    scale: 1,
                    idiom: "universal".to_string(),
                }],
            })],
        };
        let packed = pack_with_options(
            &catalog,
            &PackOptions {
                target_devices: vec!["iphone".to_string(), "ipad".to_string()],
            },
        )
        .expect("pack");
        let store = xapple_core::bom::BomStore::parse(&packed.bytes).expect("parse");
        let format = store.block(store.var("KEYFORMAT").unwrap()).unwrap();
        assert_eq!(format, key_format_block(&rendition::IOS_ICON_KEY_FORMAT));
        let renditions = store.tree("RENDITIONS").expect("RENDITIONS");
        // One SISM and one bitmap per idiom.
        assert_eq!(renditions.entries.len(), 4);
        let mut idioms = Vec::new();
        for entry in &renditions.entries {
            let key = store.block(entry.key).unwrap();
            let tokens: Vec<u16> = key
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect();
            assert_eq!(tokens[2], 1, "scale token");
            idioms.push(tokens[3]);
        }
        idioms.sort();
        assert_eq!(idioms, [1, 1, 2, 2]);
        std::fs::remove_dir_all(root).expect("clean up");
    }
}
