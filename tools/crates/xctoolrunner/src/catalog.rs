//! Parser for the subset of Xcode asset catalogs used by the Apple client
//! targets.
//!
//! A catalog is a directory tree of `Contents.json` files. Directories
//! ending in `.imageset`, `.colorset` and `.appiconset` are assets; other
//! directories are groups and may contribute a namespace. We understand the
//! entries actool writes for the client catalogs: scales, dark appearances,
//! sRGB/display-P3 colors and macOS/iOS app icon entries.
//!
//! App icon sets are parsed but not compiled by [`crate::pack`] yet.

use serde_json::Value;
use std::fmt;
use std::path::{Path, PathBuf};

/// Appearance variant of a rendition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Appearance {
    /// The default (light) appearance.
    Any,
    /// Dark appearance (`NSAppearanceNameDarkAqua`).
    Dark,
}

impl Appearance {
    /// Value of the `kCRThemeAppearanceName` key token.
    pub fn token(self) -> u16 {
        match self {
            Appearance::Any => 0,
            Appearance::Dark => 1,
        }
    }

    /// Name used in the `APPEARANCEKEYS` tree.
    pub fn name(self) -> &'static str {
        match self {
            Appearance::Any => "NSAppearanceNameSystem",
            Appearance::Dark => "NSAppearanceNameDarkAqua",
        }
    }
}

/// One image in an image set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageEntry {
    /// File name relative to the image set directory.
    pub filename: String,
    /// Scale factor (1, 2, 3).
    pub scale: u32,
    /// Appearance variant.
    pub appearance: Appearance,
    /// Idiom string (`universal`, `mac`, `iphone`, ...).
    pub idiom: String,
}

/// An `.imageset` asset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageSet {
    /// Asset name (without the extension).
    pub name: String,
    /// Directory containing `Contents.json` and the images.
    pub directory: PathBuf,
    /// Images with a file name, in catalog order.
    pub entries: Vec<ImageEntry>,
}

/// Color space of a color set entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorSpace {
    /// sRGB.
    Srgb,
    /// Display P3.
    DisplayP3,
    /// Gray gamma 2.2.
    Gray,
}

impl ColorSpace {
    /// Id written in the `RLOC` payload.
    pub fn id(self) -> u32 {
        match self {
            ColorSpace::Srgb => 1,
            ColorSpace::Gray => 2,
            ColorSpace::DisplayP3 => 3,
        }
    }
}

/// A color value.
#[derive(Clone, Debug, PartialEq)]
pub struct Color {
    /// Color space.
    pub space: ColorSpace,
    /// Four components for RGB spaces (r, g, b, a), two for gray (white, a).
    pub components: Vec<f64>,
}

/// One appearance variant of a color set.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorEntry {
    /// Appearance variant.
    pub appearance: Appearance,
    /// Color value.
    pub color: Color,
}

/// A `.colorset` asset.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorSet {
    /// Asset name (without the extension).
    pub name: String,
    /// Base and optional dark variants.
    pub entries: Vec<ColorEntry>,
}

/// One entry of an `.appiconset`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppIconEntry {
    /// File name relative to the app icon set directory.
    pub filename: String,
    /// Slot size, e.g. `16x16`.
    pub size: String,
    /// Scale factor.
    pub scale: u32,
    /// Idiom string.
    pub idiom: String,
}

/// An `.appiconset` asset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppIconSet {
    /// Icon set name.
    pub name: String,
    /// Directory containing `Contents.json` and the images.
    pub directory: PathBuf,
    /// Icon image entries.
    pub entries: Vec<AppIconEntry>,
}

/// An asset in a catalog.
#[derive(Clone, Debug, PartialEq)]
pub enum Asset {
    /// Image set.
    Image(ImageSet),
    /// Color set.
    Color(ColorSet),
    /// App icon set.
    AppIcon(AppIconSet),
}

impl Asset {
    /// Asset name.
    pub fn name(&self) -> &str {
        match self {
            Asset::Image(set) => &set.name,
            Asset::Color(set) => &set.name,
            Asset::AppIcon(set) => &set.name,
        }
    }
}

/// A parsed catalog (possibly merged from several catalog directories).
#[derive(Clone, Debug, Default)]
pub struct Catalog {
    /// Assets in discovery order.
    pub assets: Vec<Asset>,
}

/// Errors from catalog parsing.
#[derive(Debug)]
pub enum CatalogError {
    /// A file or directory could not be read.
    Io { path: PathBuf, message: String },
    /// A `Contents.json` file is not valid JSON.
    Json { path: PathBuf, message: String },
    /// The catalog uses a feature we do not implement yet.
    Unsupported { path: PathBuf, what: String },
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CatalogError::Io { path, message } => write!(f, "{}: {message}", path.display()),
            CatalogError::Json { path, message } => {
                write!(f, "{}: invalid Contents.json: {message}", path.display())
            }
            CatalogError::Unsupported { path, what } => {
                write!(f, "{}: unsupported catalog feature: {what}", path.display())
            }
        }
    }
}

impl std::error::Error for CatalogError {}

impl Catalog {
    /// Parses one catalog directory.
    pub fn parse_dir(root: &Path) -> Result<Self, CatalogError> {
        let mut catalog = Catalog::default();
        walk(root, "", &mut catalog.assets)?;
        catalog
            .assets
            .sort_by(|left, right| left.name().cmp(right.name()));
        Ok(catalog)
    }

    /// Parses and merges several catalog directories.
    pub fn parse_dirs<'a>(roots: impl IntoIterator<Item = &'a Path>) -> Result<Self, CatalogError> {
        let mut catalog = Catalog::default();
        for root in roots {
            catalog.assets.extend(Catalog::parse_dir(root)?.assets);
        }
        catalog
            .assets
            .sort_by(|left, right| left.name().cmp(right.name()));
        Ok(catalog)
    }
}

fn read_json(path: &Path) -> Result<Value, CatalogError> {
    let text = std::fs::read_to_string(path).map_err(|err| CatalogError::Io {
        path: path.to_path_buf(),
        message: err.to_string(),
    })?;
    serde_json::from_str(&text).map_err(|err| CatalogError::Json {
        path: path.to_path_buf(),
        message: err.to_string(),
    })
}

fn array<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn appearance(entry: &Value) -> Appearance {
    let dark = entry
        .get("appearances")
        .and_then(Value::as_array)
        .map(|appearances| {
            appearances
                .iter()
                .any(|appearance| appearance.get("value").and_then(Value::as_str) == Some("dark"))
        })
        .unwrap_or(false);
    if dark {
        Appearance::Dark
    } else {
        Appearance::Any
    }
}

fn scale(entry: &Value) -> u32 {
    match entry.get("scale").and_then(Value::as_str) {
        Some("2x") => 2,
        Some("3x") => 3,
        _ => 1,
    }
}

fn idiom(entry: &Value) -> String {
    entry
        .get("idiom")
        .and_then(Value::as_str)
        .unwrap_or("universal")
        .to_string()
}

fn asset_name(directory: &Path, suffix: &str, namespace: &str) -> String {
    let stem = directory
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .strip_suffix(suffix)
        .unwrap_or_default();
    format!("{namespace}{stem}")
}

fn parse_imageset(
    directory: &Path,
    namespace: &str,
    contents: &Value,
) -> Result<ImageSet, CatalogError> {
    let mut entries = Vec::new();
    for entry in array(contents, "images") {
        let Some(filename) = entry.get("filename").and_then(Value::as_str) else {
            continue;
        };
        entries.push(ImageEntry {
            filename: filename.to_string(),
            scale: scale(entry),
            appearance: appearance(entry),
            idiom: idiom(entry),
        });
    }
    Ok(ImageSet {
        name: asset_name(directory, ".imageset", namespace),
        directory: directory.to_path_buf(),
        entries,
    })
}

fn parse_colorset(
    directory: &Path,
    namespace: &str,
    contents: &Value,
) -> Result<ColorSet, CatalogError> {
    let mut entries = Vec::new();
    for entry in array(contents, "colors") {
        entries.push(ColorEntry {
            appearance: appearance(entry),
            color: parse_color(entry, directory)?,
        });
    }
    Ok(ColorSet {
        name: asset_name(directory, ".colorset", namespace),
        entries,
    })
}

fn parse_color(entry: &Value, directory: &Path) -> Result<Color, CatalogError> {
    let color = entry
        .get("color")
        .ok_or_else(|| CatalogError::Unsupported {
            path: directory.to_path_buf(),
            what: "color entry without a color value".to_string(),
        })?;
    let space = match color
        .get("color-space")
        .and_then(Value::as_str)
        .unwrap_or("srgb")
    {
        "srgb" => ColorSpace::Srgb,
        "display-p3" => ColorSpace::DisplayP3,
        "gray-gamma-22" => ColorSpace::Gray,
        other => {
            return Err(CatalogError::Unsupported {
                path: directory.to_path_buf(),
                what: format!("color space {other}"),
            });
        }
    };
    let components = color
        .get("components")
        .and_then(Value::as_object)
        .ok_or_else(|| CatalogError::Unsupported {
            path: directory.to_path_buf(),
            what: "color entry without components".to_string(),
        })?;
    let component = |name: &str, default: f64| -> Result<f64, CatalogError> {
        match components.get(name) {
            Some(value) => parse_component(value, directory),
            None => Ok(default),
        }
    };
    let values = match space {
        ColorSpace::Gray => vec![component("white", 1.0)?, component("alpha", 1.0)?],
        _ => vec![
            component("red", 0.0)?,
            component("green", 0.0)?,
            component("blue", 0.0)?,
            component("alpha", 1.0)?,
        ],
    };
    Ok(Color {
        space,
        components: values,
    })
}

fn parse_component(value: &Value, directory: &Path) -> Result<f64, CatalogError> {
    let number = match value {
        Value::Number(number) => number.as_f64().unwrap_or(0.0),
        Value::String(text) => {
            if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
                let value =
                    u32::from_str_radix(hex, 16).map_err(|_| CatalogError::Unsupported {
                        path: directory.to_path_buf(),
                        what: format!("color component {text}"),
                    })?;
                value as f64 / 255.0
            } else {
                text.parse::<f64>().map_err(|_| CatalogError::Unsupported {
                    path: directory.to_path_buf(),
                    what: format!("color component {text}"),
                })?
            }
        }
        _ => {
            return Err(CatalogError::Unsupported {
                path: directory.to_path_buf(),
                what: "color component is not a number or string".to_string(),
            });
        }
    };
    // Xcode accepts both unit floats and 8-bit component values.
    Ok(if number > 1.0 { number / 255.0 } else { number })
}

fn parse_appiconset(directory: &Path, namespace: &str, contents: &Value) -> AppIconSet {
    let mut entries = Vec::new();
    for entry in array(contents, "images") {
        let Some(filename) = entry.get("filename").and_then(Value::as_str) else {
            continue;
        };
        entries.push(AppIconEntry {
            filename: filename.to_string(),
            size: entry
                .get("size")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            scale: scale(entry),
            idiom: idiom(entry),
        });
    }
    AppIconSet {
        name: asset_name(directory, ".appiconset", namespace),
        directory: directory.to_path_buf(),
        entries,
    }
}

fn walk(directory: &Path, namespace: &str, assets: &mut Vec<Asset>) -> Result<(), CatalogError> {
    let contents_path = directory.join("Contents.json");
    let contents = if contents_path.is_file() {
        Some(read_json(&contents_path)?)
    } else {
        None
    };
    let mut child_namespace = namespace.to_string();
    if let Some(contents) = &contents {
        let provides = contents
            .pointer("/properties/provides-namespace")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if provides {
            if let Some(name) = directory.file_name().and_then(|name| name.to_str()) {
                child_namespace = format!("{namespace}{name}/");
            }
        }
    }

    let mut entries: Vec<PathBuf> = std::fs::read_dir(directory)
        .map_err(|err| CatalogError::Io {
            path: directory.to_path_buf(),
            message: err.to_string(),
        })?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    entries.sort();

    for path in entries {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_string();
        let is_imageset = name.ends_with(".imageset");
        let is_colorset = name.ends_with(".colorset");
        let is_appiconset = name.ends_with(".appiconset");
        if is_imageset || is_colorset || is_appiconset {
            let contents_path = path.join("Contents.json");
            if !contents_path.is_file() {
                continue;
            }
            let contents = read_json(&contents_path)?;
            if is_imageset {
                assets.push(Asset::Image(parse_imageset(
                    &path,
                    &child_namespace,
                    &contents,
                )?));
            } else if is_colorset {
                assets.push(Asset::Color(parse_colorset(
                    &path,
                    &child_namespace,
                    &contents,
                )?));
            } else {
                assets.push(Asset::AppIcon(parse_appiconset(
                    &path,
                    &child_namespace,
                    &contents,
                )));
            }
        } else {
            walk(&path, &child_namespace, assets)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("xapple-catalog-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        path
    }

    fn write(path: &Path, contents: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).expect("create parent");
        std::fs::write(path, contents).expect("write file");
    }

    #[test]
    fn parses_image_and_color_sets() {
        let root = temp_dir("parse");
        let catalog = root.join("Test.xcassets");
        write(
            &catalog.join("Contents.json"),
            r#"{"info":{"author":"xcode","version":1}}"#,
        );
        write(
            &catalog.join("Photo.imageset/Contents.json"),
            r#"{"images":[
                {"filename":"base.png","idiom":"universal","scale":"1x"},
                {"appearances":[{"appearance":"luminosity","value":"dark"}],
                 "filename":"dark.png","idiom":"universal","scale":"2x"},
                {"idiom":"universal","scale":"3x"}
            ],"info":{"author":"xcode","version":1}}"#,
        );
        write(
            &catalog.join("Tint.colorset/Contents.json"),
            r#"{"colors":[
                {"color":{"color-space":"display-p3","components":
                  {"alpha":"255","blue":"0x33","green":"0x66","red":"0x99"}},
                 "idiom":"universal"},
                {"appearances":[{"appearance":"luminosity","value":"dark"}],
                 "color":{"color-space":"srgb","components":
                  {"alpha":"1.0","blue":"0.25","green":"0.5","red":"0.75"}},
                 "idiom":"universal"}
            ],"info":{"author":"xcode","version":1}}"#,
        );

        let parsed = Catalog::parse_dir(&catalog).expect("parse");
        assert_eq!(parsed.assets.len(), 2);
        match &parsed.assets[0] {
            Asset::Image(set) => {
                assert_eq!(set.name, "Photo");
                assert_eq!(set.entries.len(), 2);
                assert_eq!(set.entries[0].scale, 1);
                assert_eq!(set.entries[0].appearance, Appearance::Any);
                assert_eq!(set.entries[1].scale, 2);
                assert_eq!(set.entries[1].appearance, Appearance::Dark);
            }
            other => panic!("expected image set, got {other:?}"),
        }
        match &parsed.assets[1] {
            Asset::Color(set) => {
                assert_eq!(set.name, "Tint");
                assert_eq!(set.entries.len(), 2);
                assert_eq!(set.entries[0].color.space, ColorSpace::DisplayP3);
                let components = &set.entries[0].color.components;
                assert!((components[0] - 0x99 as f64 / 255.0).abs() < 1e-9);
                assert!((components[1] - 0x66 as f64 / 255.0).abs() < 1e-9);
                assert!((components[2] - 0x33 as f64 / 255.0).abs() < 1e-9);
                assert_eq!(components[3], 1.0);
                assert_eq!(set.entries[1].appearance, Appearance::Dark);
                assert_eq!(set.entries[1].color.space, ColorSpace::Srgb);
                assert_eq!(set.entries[1].color.components, [0.75, 0.5, 0.25, 1.0]);
            }
            other => panic!("expected color set, got {other:?}"),
        }
        std::fs::remove_dir_all(root).expect("clean up");
    }

    #[test]
    fn applies_namespace_groups() {
        let root = temp_dir("namespace");
        let catalog = root.join("Test.xcassets");
        write(
            &catalog.join("Contents.json"),
            r#"{"info":{"author":"xcode","version":1}}"#,
        );
        write(
            &catalog.join("Group/Contents.json"),
            r#"{"properties":{"provides-namespace":true},"info":{"author":"xcode","version":1}}"#,
        );
        write(
            &catalog.join("Group/Icon.imageset/Contents.json"),
            r#"{"images":[{"filename":"icon.png","idiom":"universal","scale":"1x"}]}"#,
        );
        let parsed = Catalog::parse_dir(&catalog).expect("parse");
        assert_eq!(parsed.assets.len(), 1);
        assert_eq!(parsed.assets[0].name(), "Group/Icon");
        std::fs::remove_dir_all(root).expect("clean up");
    }
}
