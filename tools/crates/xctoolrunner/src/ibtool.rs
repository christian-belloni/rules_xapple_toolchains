//! `ibtool`: compiles storyboards and xibs into `NIBArchive` nibs.
//!
//! rules_apple drives it through `xctoolrunner` in three modes:
//!
//! - `--compilation-directory <dir> <storyboard>`: one `.storyboardc` per
//!   storyboard, holding an `Info.plist` and one nib per view controller and
//!   per view.
//! - `--link <dir> <storyboardc...>`: merges compiled storyboards.
//! - `--compile <out.nib> <xib>`: a single nib.
//!
//! The lowering below reproduces the object graph `ibtool` encodes for the
//! supported storyboard elements; anything else fails loudly instead of
//! producing a wrong nib.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use roxmltree::{Document, Node};
use xapple_core::nib::{ClassName, CoderValue, CoderValueKind, NibArchive, Object};

// ---------------------------------------------------------------------------
// Command line
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
pub struct Options {
    pub device_table: Option<String>,
    pub minimum_deployment_target: Option<String>,
    pub target_devices: Vec<String>,
    pub module: Option<String>,
}

#[derive(Debug)]
pub enum Mode {
    CompilationDirectory(String),
    Link(String),
    Compile(String),
}

fn flag_value(args: &[String], index: &mut usize) -> Result<String, String> {
    let value = args
        .get(*index + 1)
        .ok_or_else(|| format!("{} requires a value", args[*index]))?;
    *index += 2;
    Ok(value.clone())
}

/// Parses the arguments rules_apple passes after the `ibtool` tool name.
pub fn parse_args(args: &[String]) -> Result<(Mode, Options, Vec<String>), String> {
    let mut options = Options::default();
    let mut mode = None;
    let mut inputs = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--compilation-directory" => {
                mode = Some(Mode::CompilationDirectory(flag_value(args, &mut index)?));
            }
            "--link" => {
                mode = Some(Mode::Link(flag_value(args, &mut index)?));
            }
            "--compile" => {
                mode = Some(Mode::Compile(flag_value(args, &mut index)?));
            }
            "--xapple-device-table" => {
                options.device_table = Some(flag_value(args, &mut index)?);
            }
            "--minimum-deployment-target" | "--minimum-deployment-os-version" => {
                options.minimum_deployment_target = Some(flag_value(args, &mut index)?);
            }
            "--target-device" => {
                options.target_devices.push(flag_value(args, &mut index)?);
            }
            "--module" => {
                options.module = Some(flag_value(args, &mut index)?);
            }
            "--output-format"
            | "--errors"
            | "--warnings"
            | "--notices"
            | "--auto-activate-custom-fonts"
            | "--flatten"
            | "--strip"
            | "--compression-format"
            | "--enable-on-demand-resources"
            | "--filter-for-device-model"
            | "--filter-for-device-os-version"
            | "--reference-external-strings-file"
            | "--signature" => {
                if matches!(
                    args[index].as_str(),
                    "--output-format" | "--compression-format" | "--signature"
                ) {
                    index += 2;
                } else {
                    index += 1;
                }
            }
            arg if arg.starts_with('-') => {
                return Err(format!("unsupported ibtool option {arg}"));
            }
            input => {
                inputs.push(input.to_string());
                index += 1;
            }
        }
    }
    let mode = mode.ok_or_else(|| {
        "expected one of --compilation-directory, --link or --compile".to_string()
    })?;
    Ok((mode, options, inputs))
}

pub fn run(args: &[String]) -> Result<(), String> {
    let (mode, options, inputs) = parse_args(args)?;
    match mode {
        Mode::CompilationDirectory(dir) => {
            if inputs.is_empty() {
                return Err("--compilation-directory requires an input storyboard".to_string());
            }
            let devices = match &options.device_table {
                Some(path) => DeviceTable::from_json(
                    &std::fs::read(path).map_err(|err| format!("{path}: {err}"))?,
                )?,
                None => DeviceTable::default(),
            };
            for input in &inputs {
                compile_storyboard(input, &dir, &options, &devices)?;
            }
            Ok(())
        }
        Mode::Compile(output) => {
            let input = inputs
                .first()
                .ok_or_else(|| "--compile requires an input xib".to_string())?;
            compile_xib(input, &output, &options)
        }
        Mode::Link(dir) => link_storyboards(&inputs, &dir),
    }
}

// ---------------------------------------------------------------------------
// Nib object graph builder
// ---------------------------------------------------------------------------

#[derive(Clone)]
enum Property {
    /// Reference to another node in the arena.
    Ref(usize),
    /// A coder value with no reference payload.
    Value(CoderValueKind),
}

struct ArchiveNode {
    class: &'static str,
    /// Fallback class registered for `classFallbacksForKeyedArchiver`.
    fallback: Option<&'static str>,
    properties: Vec<(&'static str, Property)>,
}

/// Builds a nib object graph the way `ibtool` lays it out: objects are
/// interned only when the encoder shares an instance (strings, the empty
/// array), and the tables are ordered by first use.
#[derive(Default)]
struct ArchiveBuilder {
    nodes: Vec<ArchiveNode>,
    strings: BTreeMap<String, usize>,
    empty_array: Option<usize>,
}

impl ArchiveBuilder {
    fn node(&mut self, class: &'static str) -> usize {
        self.nodes.push(ArchiveNode {
            class,
            fallback: None,
            properties: Vec::new(),
        });
        self.nodes.len() - 1
    }

    fn prop(&mut self, node: usize, key: &'static str, value: Property) {
        self.nodes[node].properties.push((key, value));
    }

    fn prop_ref(&mut self, node: usize, key: &'static str, target: usize) {
        self.prop(node, key, Property::Ref(target));
    }

    fn prop_value(&mut self, node: usize, key: &'static str, value: CoderValueKind) {
        self.prop(node, key, Property::Value(value));
    }

    fn string(&mut self, value: &str) -> usize {
        if let Some(node) = self.strings.get(value) {
            return *node;
        }
        let node = self.node("NSString");
        let bytes = value.as_bytes().to_vec();
        self.prop_value(node, "NS.bytes", CoderValueKind::Data(bytes));
        self.strings.insert(value.to_string(), node);
        node
    }

    fn empty_array(&mut self) -> usize {
        if let Some(node) = self.empty_array {
            return node;
        }
        let node = self.node("NSArray");
        self.prop_value(node, "NSInlinedValue", CoderValueKind::False);
        self.empty_array = Some(node);
        node
    }

    fn array(&mut self, class: &'static str, elements: &[usize]) -> usize {
        let node = self.node(class);
        self.prop_value(node, "NSInlinedValue", CoderValueKind::False);
        for element in elements {
            self.prop_ref(node, "UINibEncoderEmptyKey", *element);
        }
        node
    }

    fn color(&mut self, red: f32, green: f32, blue: f32, alpha: f32, space: i8) -> usize {
        let node = self.node("UIColor");
        self.nodes[node].fallback = Some("NSColor");
        self.prop_value(node, "UIColorComponentCount", CoderValueKind::Int8(4));
        self.prop_value(node, "UIRed", CoderValueKind::Float(red));
        self.prop_value(node, "UIGreen", CoderValueKind::Float(green));
        self.prop_value(node, "UIBlue", CoderValueKind::Float(blue));
        self.prop_value(node, "UIAlpha", CoderValueKind::Float(alpha));
        let components = if alpha == 1.0 {
            format!("{red} {green} {blue}")
        } else {
            format!("{red} {green} {blue} {alpha}")
        };
        self.prop_value(node, "NSRGB", CoderValueKind::Data(components.into_bytes()));
        self.prop_value(node, "NSColorSpace", CoderValueKind::Int8(space));
        node
    }

    /// Serializes the arena into an archive.
    fn finish(&self, coder_version: u32, has_trailer: bool) -> NibArchive {
        // Class table: primary classes by first use, then fallbacks.
        let mut classes: Vec<ClassName> = Vec::new();
        let mut class_index: BTreeMap<&str, u32> = BTreeMap::new();
        for node in &self.nodes {
            if !class_index.contains_key(node.class) {
                class_index.insert(node.class, classes.len() as u32);
                classes.push(ClassName {
                    extras: Vec::new(),
                    name: node.class.to_string(),
                });
            }
        }
        for node in &self.nodes {
            let Some(fallback) = node.fallback else {
                continue;
            };
            let fallback_index = if let Some(index) = class_index.get(fallback) {
                *index
            } else {
                let index = classes.len() as u32;
                class_index.insert(fallback, index);
                classes.push(ClassName {
                    extras: Vec::new(),
                    name: fallback.to_string(),
                });
                index
            };
            let primary = class_index[node.class] as usize;
            if classes[primary].extras.is_empty() {
                classes[primary].extras.push(fallback_index);
            }
        }

        let mut keys: Vec<String> = Vec::new();
        let mut key_index: BTreeMap<&str, u32> = BTreeMap::new();
        let mut values: Vec<CoderValue> = Vec::new();
        let mut objects: Vec<Object> = Vec::new();
        for node in &self.nodes {
            let value_start = values.len() as u32;
            for (key, property) in &node.properties {
                let key = *key_index.entry(key).or_insert_with(|| {
                    keys.push(key.to_string());
                    keys.len() as u32 - 1
                });
                let value = match property {
                    Property::Ref(target) => CoderValueKind::ObjectRef(*target as u32),
                    Property::Value(value) => value.clone(),
                };
                values.push(CoderValue { key, value });
            }
            objects.push(Object {
                class: class_index[node.class],
                value_start,
                value_count: values.len() as u32 - value_start,
            });
        }

        NibArchive {
            coder_version,
            objects,
            keys,
            values,
            classes,
            has_trailer,
        }
    }
}

/// `NS.bytes` payload for a struct of doubles (rects, points, insets).
fn double_struct(values: &[f64]) -> CoderValueKind {
    let mut data = vec![7u8];
    for value in values {
        data.extend_from_slice(&value.to_le_bytes());
    }
    CoderValueKind::Data(data)
}

fn rect_data(rect: Rect) -> CoderValueKind {
    double_struct(&[0.0, 0.0, rect.width, rect.height])
}

fn center_data(rect: Rect) -> CoderValueKind {
    double_struct(&[rect.x + rect.width / 2.0, rect.y + rect.height / 2.0])
}

#[derive(Clone, Copy, Debug, Default)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

fn parse_rect(node: Node) -> Rect {
    let attr = |name: &str| {
        node.attribute(name)
            .and_then(|value| value.parse::<f64>().ok())
            .unwrap_or(0.0)
    };
    Rect {
        x: attr("x"),
        y: attr("y"),
        width: attr("width"),
        height: attr("height"),
    }
}

/// Autoresizing mask bits as `UIViewAutoresizing` (width 2, height 16,
/// margins 1/4/8/32).
fn autoresizing_mask(node: Node) -> i8 {
    let yes = |name: &str| node.attribute(name) == Some("YES");
    let mut mask = 0i8;
    if yes("flexibleMinX") {
        mask |= 1;
    }
    if yes("widthSizable") {
        mask |= 2;
    }
    if yes("flexibleMaxX") {
        mask |= 4;
    }
    if yes("flexibleMinY") {
        mask |= 8;
    }
    if yes("heightSizable") {
        mask |= 16;
    }
    if yes("flexibleMaxY") {
        mask |= 32;
    }
    mask
}

/// `UIViewContentMode` for the storyboard's `contentMode` attribute.
fn content_mode(value: &str) -> Result<i8, String> {
    Ok(match value {
        "scaleToFill" => 0,
        "scaleAspectFit" => 1,
        "scaleAspectFill" => 2,
        "center" => 4,
        "top" => 5,
        "bottom" => 6,
        "left" => 7,
        "right" => 8,
        "topLeft" => 9,
        "topRight" => 10,
        "bottomLeft" => 11,
        "bottomRight" => 12,
        "redraw" => 3,
        other => return Err(format!("unsupported contentMode {other}")),
    })
}

fn child_named<'a>(node: Node<'a, 'a>, name: &str) -> Option<Node<'a, 'a>> {
    node.children().find(|child| child.has_tag_name(name))
}

fn child_keyed<'a>(node: Node<'a, 'a>, name: &str, key: &str) -> Option<Node<'a, 'a>> {
    node.children()
        .find(|child| child.has_tag_name(name) && child.attribute("key") == Some(key))
}

// ---------------------------------------------------------------------------
// Storyboard lowering
// ---------------------------------------------------------------------------

struct Storyboard<'a> {
    document: Document<'a>,
}

impl<'a> Storyboard<'a> {
    fn parse(xml: &'a str) -> Result<Self, String> {
        let document = Document::parse(xml).map_err(|err| format!("invalid storyboard XML: {err}"))?;
        if document.root_element().tag_name().name() != "document" {
            return Err("expected a storyboard <document> root".to_string());
        }
        Ok(Self { document })
    }

    fn root(&self) -> Node<'_, 'a> {
        self.document.root_element()
    }

    fn initial_view_controller(&self) -> Option<&str> {
        self.root().attribute("initialViewController")
    }

    fn scenes(&self) -> Vec<Node<'_, 'a>> {
        self.document
            .descendants()
            .filter(|node| node.has_tag_name("scene"))
            .collect()
    }

    fn view_controllers<'n, 'i: 'n>(scene: Node<'n, 'i>) -> Vec<Node<'n, 'i>> {
        scene
            .descendants()
            .filter(|node| node.has_tag_name("viewController"))
            .collect()
    }
}

struct LoweredView {
    node: usize,
    /// All subviews, depth first.
    subviews: Vec<usize>,
}

/// Canvas sizes (in points, portrait) for storyboard `<device>` ids.
///
/// The values are what Xcode's ibtool lays a storyboard out on; the default
/// table below is a snapshot. `//tools:package_sdks` regenerates the table from
/// the host Xcode and writes it next to the packaged SDKs, and
/// `--xapple-device-table` loads it.
#[derive(Clone, Debug)]
pub struct DeviceTable {
    devices: BTreeMap<String, (f64, f64)>,
    default: (f64, f64),
}

/// The canvas table generated from the host Xcode by
/// `//tools:package_sdks` and committed as `tools/ibtool_devices.json`.
const EMBEDDED_DEVICE_TABLE: &[u8] = include_bytes!("../../../ibtool_devices.json");

impl Default for DeviceTable {
    fn default() -> Self {
        Self::from_json(EMBEDDED_DEVICE_TABLE)
            .expect("tools/ibtool_devices.json is not a valid device table")
    }
}

impl DeviceTable {
    /// Parses the table written by `//tools:package_sdks`.
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        let value: serde_json::Value =
            serde_json::from_slice(bytes).map_err(|err| format!("invalid device table: {err}"))?;
        let entries = value
            .get("devices")
            .and_then(|devices| devices.as_object())
            .ok_or_else(|| "device table has no devices object".to_string())?;
        let mut devices = BTreeMap::new();
        for (id, size) in entries {
            let size = size
                .as_array()
                .filter(|size| size.len() == 2)
                .ok_or_else(|| format!("device {id} is not a [width, height] pair"))?;
            let width = size[0]
                .as_f64()
                .ok_or_else(|| format!("device {id} has a non-numeric width"))?;
            let height = size[1]
                .as_f64()
                .ok_or_else(|| format!("device {id} has a non-numeric height"))?;
            devices.insert(id.clone(), (width, height));
        }
        let default = value
            .get("default")
            .and_then(|default| default.as_array())
            .filter(|default| default.len() == 2)
            .and_then(|default| Some((default[0].as_f64()?, default[1].as_f64()?)))
            .ok_or_else(|| "device table has no default canvas".to_string())?;
        Ok(Self { devices, default })
    }

    /// The canvas size ibtool lays the storyboard out on, from the `<device>`
    /// id and orientation. Unknown ids use Xcode's fallback canvas.
    pub fn screen_size(&self, document: Node) -> (f64, f64) {
        let device = document
            .descendants()
            .find(|node| node.has_tag_name("device"));
        let id = device.and_then(|device| device.attribute("id")).unwrap_or("");
        let orientation = device
            .and_then(|device| device.attribute("orientation"))
            .unwrap_or("portrait");
        let (width, height) = self.devices.get(id).copied().unwrap_or(self.default);
        if orientation == "landscape" {
            (height, width)
        } else {
            (width, height)
        }
    }
}

/// Lowers one view (and its subview tree) into `builder`.
fn lower_view(
    builder: &mut ArchiveBuilder,
    view: Node,
    storyboard_image_names: &[String],
    root_size: Option<(f64, f64)>,
) -> Result<LoweredView, String> {
    let class = match view.tag_name().name() {
        "view" => "UIView",
        "imageView" => "UIImageView",
        other => return Err(format!("unsupported view element <{other}>")),
    };
    // Fail loudly instead of silently dropping storyboard content we do not
    // encode yet.
    for child in view.children().filter(|child| child.is_element()) {
        let name = child.tag_name().name();
        let key = child.attribute("key");
        let supported = match name {
            "rect" => key == Some("frame"),
            "autoresizingMask" | "subviews" | "viewLayoutGuide" => true,
            "color" => key == Some("backgroundColor"),
            "edgeInsets" => key == Some("layoutMargins"),
            _ => false,
        };
        if !supported {
            return Err(format!(
                "unsupported element <{name} key={}> in <{}>",
                key.unwrap_or(""),
                view.tag_name().name(),
            ));
        }
    }
    let node = builder.node(class);
    let rect = child_named(view, "rect")
        .filter(|rect| rect.attribute("key") == Some("frame"))
        .map(parse_rect)
        .unwrap_or_default();
    // ibtool encodes the root view of a view controller at the device's
    // screen size (its center keeps the canvas origin), while any other view
    // keeps its canvas rect.
    match root_size {
        Some((width, height)) => {
            builder.prop_value(node, "UIBounds", double_struct(&[0.0, 0.0, width, height]));
            builder.prop_value(
                node,
                "UICenter",
                double_struct(&[width / 2.0 + rect.x, height / 2.0 + rect.y]),
            );
        }
        None => {
            builder.prop_value(node, "UIBounds", rect_data(rect));
            builder.prop_value(node, "UICenter", center_data(rect));
        }
    }

    let subviews: Vec<Node> = child_named(view, "subviews")
        .map(|subviews| subviews.children().filter(|child| child.is_element()).collect())
        .unwrap_or_default();
    let mut subview_nodes = Vec::new();
    if !subviews.is_empty() {
        let subviews_slot = builder.node("NSMutableArray");
        builder.prop_value(subviews_slot, "NSInlinedValue", CoderValueKind::False);
        for subview in &subviews {
            let lowered = lower_view(builder, *subview, storyboard_image_names, None)?;
            subview_nodes.push(lowered.node);
            subview_nodes.extend(lowered.subviews);
        }
        for subview in &subview_nodes {
            builder.prop_ref(subviews_slot, "UINibEncoderEmptyKey", *subview);
        }
        builder.prop_ref(node, "UISubviews", subviews_slot);
    }

    if let Some(color) = child_keyed(view, "color", "backgroundColor") {
        let red = color.attribute("red").and_then(|v| v.parse::<f32>().ok());
        let (red, green, blue, alpha) = match (red, color.attribute("green"), color.attribute("blue")) {
            (Some(red), Some(green), Some(blue)) => (
                red,
                green.parse::<f32>().unwrap_or(1.0),
                blue.parse::<f32>().unwrap_or(1.0),
                color
                    .attribute("alpha")
                    .and_then(|v| v.parse::<f32>().ok())
                    .unwrap_or(1.0),
            ),
            _ => return Err("unsupported <color> element".to_string()),
        };
        let color_node = builder.color(red, green, blue, alpha, 2);
        builder.prop_ref(node, "UIBackgroundColor", color_node);
    }

    builder.prop_value(node, "UIDeepDrawRect", CoderValueKind::False);
    builder.prop_value(node, "UIOpaque", CoderValueKind::False);
    if class == "UIImageView" {
        builder.prop_value(
            node,
            "UIUserInteractionDisabled",
            if view.attribute("userInteractionEnabled") == Some("NO") {
                CoderValueKind::False
            } else {
                CoderValueKind::True
            },
        );
    }
    builder.prop_value(node, "UIAutoresizeSubviews", CoderValueKind::False);
    let mask = child_named(view, "autoresizingMask")
        .map(autoresizing_mask)
        .unwrap_or(0);
    builder.prop_value(node, "UIAutoresizingMask", CoderValueKind::Int8(mask));
    if class == "UIImageView" {
        if let Some(mode) = view.attribute("contentMode") {
            builder.prop_value(
                node,
                "UIContentMode",
                CoderValueKind::Int8(content_mode(mode)?),
            );
        }
        builder.prop_value(
            node,
            "UIClipsToBounds",
            CoderValueKind::False,
        );
        let hugging_h = view.attribute("horizontalHuggingPriority").unwrap_or("251");
        let hugging_v = view.attribute("verticalHuggingPriority").unwrap_or("251");
        let hugging_node = builder.string(&format!("{{{hugging_h}, {hugging_v}}}"));
        builder.prop_ref(node, "UIViewContentHuggingPriority", hugging_node);
        let margins = child_keyed(view, "edgeInsets", "layoutMargins");
        let insets = margins
            .map(|margins| {
                [
                    margins.attribute("top").unwrap_or("0.0"),
                    margins.attribute("left").unwrap_or("0.0"),
                    margins.attribute("bottom").unwrap_or("0.0"),
                    margins.attribute("right").unwrap_or("0.0"),
                ]
                .map(|value| value.parse::<f64>().unwrap_or(0.0))
            })
            .unwrap_or([0.0; 4]);
        builder.prop_value(
            node,
            "UIViewLayoutMargins",
            double_struct(&[insets[0], insets[1], insets[2], insets[3]]),
        );
    }
    builder.prop_value(
        node,
        "UIViewSemanticContentAttribute",
        CoderValueKind::Int8(0),
    );
    builder.prop_value(
        node,
        "UIViewLargeContentStoredProperties",
        CoderValueKind::Nil,
    );

    if class == "UIImageView" {
        if let Some(image) = view.attribute("image") {
            if !storyboard_image_names.iter().any(|name| name == image) {
                return Err(format!("image {image} is not declared in <resources>"));
            }
            let placeholder = builder.node("UIImageNibPlaceholder");
            builder.prop_value(placeholder, "UIImageWidth", CoderValueKind::Float(1.0));
            builder.prop_value(placeholder, "UIImageHeight", CoderValueKind::Float(1.0));
            let resource = builder.string(image);
            builder.prop_ref(placeholder, "UIResourceName", resource);
            builder.prop_value(
                placeholder,
                "UISystemSymbolResourceName",
                CoderValueKind::Nil,
            );
            builder.prop_value(
                placeholder,
                "UISymbolImageConfiguration",
                CoderValueKind::Nil,
            );
            builder.prop_value(placeholder, "UIResourceCatalogName", CoderValueKind::Nil);
            builder.prop_ref(node, "UIImage", placeholder);
        }
    }
    Ok(LoweredView {
        node,
        subviews: subview_nodes,
    })
}

/// Compiles one storyboard into `<dir>/<name>.storyboardc`.
/// A compiled storyboard: the nib files and the view controller -> nib name
/// mapping that goes into `Info.plist`.
struct CompiledStoryboard {
    nibs: Vec<(String, NibArchive)>,
    view_controller_nibs: Vec<(String, String)>,
    entry_point: String,
}

fn compile_storyboard_xml(xml: &str, devices: &DeviceTable) -> Result<CompiledStoryboard, String> {
    let storyboard = Storyboard::parse(xml)?;
    let image_names: Vec<String> = storyboard
        .root()
        .descendants()
        .filter(|node| {
            node.has_tag_name("image")
                && node
                    .parent()
                    .is_some_and(|parent| parent.has_tag_name("resources"))
        })
        .filter_map(|node| node.attribute("name").map(str::to_string))
        .collect();

    let mut nibs = Vec::new();
    let mut view_controller_nibs = Vec::new();
    for scene in storyboard.scenes() {
        for view_controller in Storyboard::view_controllers(scene) {
            let vc_id = view_controller
                .attribute("id")
                .ok_or_else(|| "view controller without an id".to_string())?;
            let view = child_keyed(view_controller, "view", "view")
                .ok_or_else(|| format!("view controller {vc_id} has no view"))?;
            let view_id = view
                .attribute("id")
                .ok_or_else(|| format!("view of {vc_id} has no id"))?;

            let view_nib_name = format!("{vc_id}-view-{view_id}");
            let view_nib = lower_view_nib(&view, &image_names, devices.screen_size(storyboard.root()))?;
            nibs.push((format!("{view_nib_name}.nib"), view_nib));

            let vc_nib_name = format!("UIViewController-{vc_id}");
            let vc_nib = lower_view_controller_nib(&vc_id, &view_nib_name)?;
            nibs.push((format!("{vc_nib_name}.nib"), vc_nib));
            view_controller_nibs.push((vc_id.to_string(), vc_nib_name));
        }
    }

    let entry_point = storyboard
        .initial_view_controller()
        .ok_or_else(|| "no initialViewController".to_string())?
        .to_string();
    Ok(CompiledStoryboard {
        nibs,
        view_controller_nibs,
        entry_point,
    })
}

fn compile_storyboard(
    input: &str,
    compilation_dir: &str,
    _options: &Options,
    devices: &DeviceTable,
) -> Result<(), String> {
    let xml = std::fs::read_to_string(input).map_err(|err| format!("{input}: {err}"))?;
    let compiled = compile_storyboard_xml(&xml, devices).map_err(|err| format!("{input}: {err}"))?;
    let base = input
        .rsplit('/')
        .next()
        .unwrap_or(input)
        .trim_end_matches(".storyboard");
    let bundle_dir = format!("{compilation_dir}/{base}.storyboardc");
    std::fs::create_dir_all(&bundle_dir).map_err(|err| format!("{bundle_dir}: {err}"))?;

    for (name, nib) in &compiled.nibs {
        std::fs::write(format!("{bundle_dir}/{name}"), nib.encode())
            .map_err(|err| format!("{bundle_dir}/{name}: {err}"))?;
    }
    let entry = compiled.entry_point;
    let nib_names = compiled.view_controller_nibs;
    let mut info = String::new();
    info.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    info.push_str("<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n");
    info.push_str("<plist version=\"1.0\">\n<dict>\n");
    let _ = writeln!(
        info,
        "\t<key>UIStoryboardDesignatedEntryPointIdentifier</key>\n\t<string>UIViewController-{entry}</string>"
    );
    info.push_str("\t<key>UIStoryboardVersion</key>\n\t<integer>1</integer>\n");
    info.push_str("\t<key>UIViewControllerIdentifiersToNibNames</key>\n\t<dict>\n");
    for (vc_id, nib_name) in &nib_names {
        let _ = writeln!(
            info,
            "\t\t<key>UIViewController-{vc_id}</key>\n\t\t<string>{nib_name}</string>"
        );
    }
    info.push_str("\t</dict>\n</dict>\n</plist>\n");
    std::fs::write(format!("{bundle_dir}/Info.plist"), info)
        .map_err(|err| format!("{bundle_dir}/Info.plist: {err}"))
}

fn lower_layout_guide(builder: &mut ArchiveBuilder, guide: Node) -> usize {
    let node = builder.node("UILayoutGuide");
    builder.prop_value(node, "UILayoutGuideOwningView", CoderValueKind::Nil);
    let identifier = guide.attribute("identifier").unwrap_or("");
    let identifier_node = builder.string(identifier);
    builder.prop_ref(node, "UILayoutGuideIdentifier", identifier_node);
    builder.prop_value(node, "UILayoutGuideOwningViewIsLocked", CoderValueKind::True);
    builder.prop_value(node, "UILayoutGuideShouldBeArchived", CoderValueKind::True);
    builder.prop_value(
        node,
        "UILayoutGuideAllowsNegativeDimensions",
        CoderValueKind::True,
    );
    node
}

fn lower_view_nib(
    view: &Node,
    image_names: &[String],
    root_size: (f64, f64),
) -> Result<NibArchive, String> {
    let mut builder = ArchiveBuilder::default();
    let root = builder.node("NSObject");

    let owner = builder.node("UIProxyObject");
    let owner_id = builder.string("IBFilesOwner");
    builder.prop_ref(owner, "UIProxiedObjectIdentifier", owner_id);
    let responder = builder.node("UIProxyObject");
    let responder_id = builder.string("IBFirstResponder");
    builder.prop_ref(responder, "UIProxiedObjectIdentifier", responder_id);

    let lowered = lower_view(&mut builder, *view, image_names, Some(root_size))?;
    let mut guides = Vec::new();
    for guide in view.children().filter(|child| child.has_tag_name("viewLayoutGuide")) {
        guides.push(lower_layout_guide(&mut builder, guide));
    }

    let top_level = builder.array("NSArray", &[owner, responder, lowered.node]);
    builder.prop_ref(root, "UINibTopLevelObjectsKey", top_level);
    let mut object_elements = vec![owner, responder, lowered.node];
    object_elements.extend(&guides);
    object_elements.extend(&lowered.subviews);
    let objects = builder.array("NSArray", &object_elements);
    builder.prop_ref(root, "UINibObjectsKey", objects);

    let connection = builder.node("UIRuntimeOutletConnection");
    let label = builder.string("view");
    builder.prop_ref(connection, "UILabel", label);
    builder.prop_ref(connection, "UISource", owner);
    builder.prop_ref(connection, "UIDestination", lowered.node);
    let connections = builder.array("NSArray", &[connection]);
    builder.prop_ref(root, "UINibConnectionsKey", connections);

    let empty = builder.empty_array();
    builder.prop_ref(root, "UINibVisibleWindowsKey", empty);
    builder.prop_ref(root, "UINibAccessibilityConfigurationsKey", empty);
    builder.prop_ref(root, "UINibTraitStorageListsKey", empty);
    builder.prop_ref(root, "UINibKeyValuePairsKey", empty);
    builder.prop_value(root, "IBUINibLNEVersionKey", CoderValueKind::Int8(1));

    Ok(builder.finish(10, true))
}

fn lower_view_controller_nib(vc_id: &str, view_nib_name: &str) -> Result<NibArchive, String> {
    let mut builder = ArchiveBuilder::default();
    let root = builder.node("NSObject");

    let owner = builder.node("UIProxyObject");
    let owner_id = builder.string("IBFilesOwner");
    builder.prop_ref(owner, "UIProxiedObjectIdentifier", owner_id);
    let responder = builder.node("UIProxyObject");
    let responder_id = builder.string("IBFirstResponder");
    builder.prop_ref(responder, "UIProxiedObjectIdentifier", responder_id);
    let placeholder = builder.node("UIProxyObject");
    let placeholder_id = builder.string("UIStoryboardPlaceholder");
    builder.prop_ref(placeholder, "UIProxiedObjectIdentifier", placeholder_id);

    let swapper = builder.node("UIClassSwapper");
    let external = builder.node("NSDictionary");
    builder.prop_value(external, "NSInlinedValue", CoderValueKind::False);
    builder.prop_ref(swapper, "UIExternalObjectsTableForViewLoading", external);
    let nib_name = builder.string(view_nib_name);
    builder.prop_ref(swapper, "UINibName", nib_name);
    let class_name = builder.string("UIViewController");
    builder.prop_ref(swapper, "UIClassName", class_name);
    builder.prop_ref(swapper, "UIOriginalClassName", class_name);

    let top_level = builder.array("NSArray", &[owner, responder, placeholder, swapper]);
    builder.prop_ref(root, "UINibTopLevelObjectsKey", top_level);
    let objects = builder.array("NSArray", &[owner, responder, placeholder, swapper]);
    builder.prop_ref(root, "UINibObjectsKey", objects);

    let storyboard_connection = builder.node("UIRuntimeOutletConnection");
    let storyboard_label = builder.string("storyboard");
    builder.prop_ref(storyboard_connection, "UILabel", storyboard_label);
    builder.prop_ref(storyboard_connection, "UISource", swapper);
    builder.prop_ref(storyboard_connection, "UIDestination", placeholder);
    let scene_connection = builder.node("UIRuntimeOutletConnection");
    let scene_label = builder.string("sceneViewController");
    builder.prop_ref(scene_connection, "UILabel", scene_label);
    builder.prop_ref(scene_connection, "UISource", owner);
    builder.prop_ref(scene_connection, "UIDestination", swapper);
    let connections = builder.array("NSArray", &[storyboard_connection, scene_connection]);
    builder.prop_ref(root, "UINibConnectionsKey", connections);

    let empty = builder.empty_array();
    builder.prop_ref(root, "UINibVisibleWindowsKey", empty);
    builder.prop_ref(root, "UINibAccessibilityConfigurationsKey", empty);
    builder.prop_ref(root, "UINibTraitStorageListsKey", empty);
    builder.prop_ref(root, "UINibKeyValuePairsKey", empty);
    builder.prop_value(root, "IBUINibLNEVersionKey", CoderValueKind::Int8(1));

    let _ = vc_id;
    Ok(builder.finish(10, true))
}

fn compile_xib(input: &str, _output: &str, _options: &Options) -> Result<(), String> {
    let xml = std::fs::read_to_string(input).map_err(|err| format!("{input}: {err}"))?;
    let document = Document::parse(&xml).map_err(|err| format!("invalid xib XML: {err}"))?;
    let root = document.root_element();
    let placeholder = root
        .descendants()
        .find(|node| node.has_tag_name("placeholder"))
        .ok_or_else(|| format!("{input}: unsupported xib structure"))?;
    let _ = placeholder;
    Err(format!("{input}: xib compilation is not implemented yet"))
}

fn link_storyboards(inputs: &[String], output_dir: &str) -> Result<(), String> {
    std::fs::create_dir_all(output_dir).map_err(|err| format!("{output_dir}: {err}"))?;
    for input in inputs {
        let name = input.trim_end_matches('/').rsplit('/').next().unwrap_or(input);
        let destination = format!("{output_dir}/{name}");
        copy_dir(std::path::Path::new(input), std::path::Path::new(&destination))
            .map_err(|err| format!("{input}: {err}"))?;
    }
    Ok(())
}

fn copy_dir(source: &std::path::Path, destination: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(destination)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let target = destination.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_compile_mode() {
        let args: Vec<String> = [
            "--compilation-directory",
            "/out",
            "--errors",
            "--minimum-deployment-target",
            "18.0",
            "--target-device",
            "iphone",
            "--module",
            "UIOrganization",
            "LaunchScreen.storyboard",
        ]
        .iter()
        .map(|arg| arg.to_string())
        .collect();
        let (mode, options, inputs) = parse_args(&args).expect("parse");
        assert!(matches!(mode, Mode::CompilationDirectory(dir) if dir == "/out"));
        assert_eq!(options.minimum_deployment_target.as_deref(), Some("18.0"));
        assert_eq!(options.target_devices, vec!["iphone"]);
        assert_eq!(options.module.as_deref(), Some("UIOrganization"));
        assert_eq!(inputs, vec!["LaunchScreen.storyboard"]);
    }

    #[test]
    fn rejects_unknown_options() {
        let args: Vec<String> = ["--frobnicate", "x"].iter().map(|a| a.to_string()).collect();
        assert!(parse_args(&args).is_err());
    }

    #[test]
    fn builds_archive_with_first_use_tables() {
        let mut builder = ArchiveBuilder::default();
        let root = builder.node("NSObject");
        let string = builder.string("hello");
        builder.prop_ref(root, "UINibName", string);
        let archive = builder.finish(10, true);
        assert_eq!(archive.objects.len(), 2);
        assert_eq!(archive.classes[0].name, "NSObject");
        assert_eq!(archive.classes[1].name, "NSString");
        assert_eq!(archive.keys, vec!["UINibName", "NS.bytes"]);
        assert!(archive.has_trailer);
    }

    #[test]
    fn color_registers_fallback_last() {
        let mut builder = ArchiveBuilder::default();
        builder.node("UIView");
        let color = builder.color(1.0, 0.0, 0.0, 1.0, 2);
        builder.prop_ref(0, "UIBackgroundColor", color);
        let archive = builder.finish(10, true);
        let names: Vec<&str> = archive.classes.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, vec!["UIView", "UIColor", "NSColor"]);
        assert_eq!(archive.classes[1].extras, vec![2]);
    }

    #[test]
    fn lowers_a_launch_screen_view() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<document type="com.apple.InterfaceBuilder3.CocoaTouch.Storyboard.XIB" version="3.0" initialViewController="vc-1">
  <scenes>
    <scene sceneID="s-1">
      <objects>
        <viewController id="vc-1" sceneMemberID="viewController">
          <view key="view" contentMode="scaleToFill" id="v-1">
            <rect key="frame" x="0.0" y="0.0" width="393" height="852"/>
            <autoresizingMask key="autoresizingMask" widthSizable="YES" heightSizable="YES"/>
            <subviews>
              <imageView clipsSubviews="YES" userInteractionEnabled="NO" contentMode="scaleAspectFit" horizontalHuggingPriority="251" verticalHuggingPriority="251" image="splash" id="i-1">
                <rect key="frame" x="0.0" y="0.0" width="393" height="852"/>
                <autoresizingMask key="autoresizingMask" flexibleMinX="YES" widthSizable="YES" flexibleMaxX="YES" flexibleMinY="YES" heightSizable="YES" flexibleMaxY="YES"/>
                <edgeInsets key="layoutMargins" top="0.0" left="0.0" bottom="0.0" right="0.0"/>
              </imageView>
            </subviews>
            <viewLayoutGuide key="safeArea" id="g-1"/>
            <color key="backgroundColor" red="1" green="1" blue="1" alpha="1" colorSpace="custom" customColorSpace="sRGB"/>
          </view>
        </viewController>
        <placeholder placeholderIdentifier="IBFirstResponder" id="fr-1" sceneMemberID="firstResponder"/>
      </objects>
    </scene>
  </scenes>
  <resources>
    <image name="splash" width="10" height="10"/>
  </resources>
</document>"#;
        let document = Document::parse(xml).expect("xml");
        let view = document
            .descendants()
            .find(|node| node.has_tag_name("view") && node.attribute("key") == Some("view"))
            .expect("view");
        let archive = lower_view_nib(&view, &["splash".to_string()], (393.0, 852.0)).expect("nib");
        let graph = archive.canonical_graph_dump();
        assert!(graph.contains("#0 NSObject"), "{graph}");
        assert!(graph.contains("UINibTopLevelObjectsKey"), "{graph}");
        assert!(graph.contains("UIResourceName"), "{graph}");
        // The safe-area guide is flattened into the objects array.
        assert!(graph.contains("UILayoutGuideIdentifier"), "{graph}");
    }

    #[test]
    fn matches_recorded_ibtool_output_when_present() {
        let Some(manifest) = std::env::var_os("CARGO_MANIFEST_DIR") else {
            return;
        };
        let fixtures = std::path::Path::new(&manifest).join("../../fixtures/ibtool");
        let Ok(entries) = std::fs::read_dir(&fixtures) else {
            return;
        };
        for entry in entries.flatten() {
            let dir = entry.path();
            let Some(storyboard) = std::fs::read_dir(&dir).ok().and_then(|entries| {
                entries
                    .flatten()
                    .map(|entry| entry.path())
                    .find(|path| path.extension().is_some_and(|ext| ext == "storyboard"))
            }) else {
                continue;
            };
            let name = storyboard.file_stem().unwrap().to_string_lossy().into_owned();
            let expected_dir = dir.join("expected").join(format!("{name}.storyboardc"));
            let Ok(expected_nibs) = std::fs::read_dir(&expected_dir) else {
                // The Xcode oracle output is recorded on a Mac and not checked in.
                continue;
            };
            let xml = std::fs::read_to_string(&storyboard).unwrap();
            let compiled = compile_storyboard_xml(&xml, &DeviceTable::default()).expect("compile storyboard");
            for nib in expected_nibs.flatten() {
                let file_name = nib.file_name().to_string_lossy().into_owned();
                if !file_name.ends_with(".nib") {
                    continue;
                }
                let expected = NibArchive::parse(&std::fs::read(nib.path()).unwrap())
                    .expect("parse Xcode nib");
                let (_, actual) = compiled
                    .nibs
                    .iter()
                    .find(|(n, _)| *n == file_name)
                    .unwrap_or_else(|| panic!("missing {file_name}"));
                assert_eq!(
                    actual.canonical_graph_dump(),
                    expected.canonical_graph_dump(),
                    "{file_name}",
                );
            }
        }
    }

    #[test]
    fn embedded_device_table_is_usable() {
        let table = DeviceTable::default();
        assert!(table.devices.contains_key("retina6_12"), "{:?}", table.devices);
    }

    #[test]
    fn device_table_reads_json() {
        let table = DeviceTable::from_json(
            br#"{"devices": {"retina6_12": [500, 600]}, "default": [7, 8]}"#,
        )
        .expect("table");
        let document = Document::parse(
            r#"<document><device id="retina6_12" orientation="landscape"/></document>"#,
        )
        .unwrap();
        assert_eq!(table.screen_size(document.root_element()), (600.0, 500.0));
        let document = Document::parse(r#"<document><device id="unknown"/></document>"#).unwrap();
        assert_eq!(table.screen_size(document.root_element()), (7.0, 8.0));
        assert!(DeviceTable::from_json(b"{}").is_err());
    }

    #[test]
    fn rejects_undeclared_images() {
        let xml = r#"<document initialViewController="vc-1">
  <scenes><scene><objects>
    <viewController id="vc-1"><view key="view" id="v-1">
      <subviews><imageView image="missing" id="i-1"/></subviews>
    </view></viewController>
  </objects></scene></scenes>
</document>"#;
        let document = Document::parse(xml).expect("xml");
        let view = document
            .descendants()
            .find(|node| node.has_tag_name("view"))
            .expect("view");
        let err = lower_view_nib(&view, &[], (393.0, 852.0)).unwrap_err();
        assert!(err.contains("missing"), "{err}");
    }

    #[test]
    fn rejects_unsupported_view_content() {
        let xml = r#"<document initialViewController="vc-1">
  <scenes><scene><objects>
    <viewController id="vc-1"><view key="view" id="v-1">
      <rect key="frame" x="0.0" y="0.0" width="1" height="1"/>
      <constraints><constraint firstItem="v-1" id="c-1"/></constraints>
    </view></viewController>
  </objects></scene></scenes>
</document>"#;
        let document = Document::parse(xml).expect("xml");
        let view = document
            .descendants()
            .find(|node| node.has_tag_name("view"))
            .expect("view");
        let err = lower_view_nib(&view, &[], (393.0, 852.0)).unwrap_err();
        assert!(err.contains("constraints"), "{err}");
    }
}
