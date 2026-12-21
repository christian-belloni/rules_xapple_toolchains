//! `xctoolrunner`: dispatches the Xcode resource tools (actool, ibtool).
//!
//! This crate is being built up phase by phase. Inspection, archive
//! rewriting, catalog parsing and packing of image/color renditions are
//! implemented; app icon compilation and the remaining Xcode-only resource
//! tools are not, so incomplete catalogs fail loudly instead of being
//! silently miscompiled.

mod car_header;
mod catalog;
mod ibtool;
mod icns;
mod image;
mod pack;
mod rendition;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn dump_car(path: &str) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|err| format!("{path}: {err}"))?;
    let store =
        xapple_core::bom::BomStore::parse(&bytes).map_err(|err| format!("{path}: {err}"))?;
    print!("{}", store.canonical_dump());
    Ok(())
}

fn rewrite_car(input: &str, output: &str, minimal_header: bool) -> Result<(), String> {
    let bytes = std::fs::read(input).map_err(|err| format!("{input}: {err}"))?;
    let store =
        xapple_core::bom::BomStore::parse(&bytes).map_err(|err| format!("{input}: {err}"))?;
    let rebuilt = if minimal_header {
        let car_header = store
            .var("CARHEADER")
            .ok_or_else(|| format!("{input}: no CARHEADER block"))?;
        let rendition_count = store
            .tree("RENDITIONS")
            .map(|tree| tree.entries.len() as u32)
            .unwrap_or(0);
        store.rebuild_with_overrides(&[(car_header, car_header::minimal(rendition_count))])
    } else {
        store.rebuild()
    };
    std::fs::write(output, rebuilt).map_err(|err| format!("{output}: {err}"))
}

fn dump_nib(path: &str) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|err| format!("{path}: {err}"))?;
    let archive =
        xapple_core::nib::NibArchive::parse(&bytes).map_err(|err| format!("{path}: {err}"))?;
    print!("{}", archive.canonical_dump());
    Ok(())
}

/// Prints "width height" of the first view bounds in a compiled nib. Used by
/// the SDK packaging to record the storyboard canvas size per device.
fn canvas_size(path: &str) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|err| format!("{path}: {err}"))?;
    let archive =
        xapple_core::nib::NibArchive::parse(&bytes).map_err(|err| format!("{path}: {err}"))?;
    for object in &archive.objects {
        for value in &archive.values
            [object.value_start as usize..(object.value_start + object.value_count) as usize]
        {
            if archive.keys[value.key as usize] != "UIBounds" {
                continue;
            }
            if let xapple_core::nib::CoderValueKind::Data(data) = &value.value {
                if data.len() == 33 && data[0] == 7 {
                    // The payload is (origin x, origin y, width, height).
                    let width = f64::from_le_bytes(data[17..25].try_into().unwrap());
                    let height = f64::from_le_bytes(data[25..33].try_into().unwrap());
                    println!("{width} {height}");
                    return Ok(());
                }
            }
        }
    }
    Err(format!("{path}: no view bounds found"))
}

fn dump_nib_graph(path: &str) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|err| format!("{path}: {err}"))?;
    let archive =
        xapple_core::nib::NibArchive::parse(&bytes).map_err(|err| format!("{path}: {err}"))?;
    print!("{}", archive.canonical_graph_dump());
    Ok(())
}

fn rewrite_nib(input: &str, output: &str) -> Result<(), String> {
    let bytes = std::fs::read(input).map_err(|err| format!("{input}: {err}"))?;
    let archive =
        xapple_core::nib::NibArchive::parse(&bytes).map_err(|err| format!("{input}: {err}"))?;
    std::fs::write(output, archive.encode()).map_err(|err| format!("{output}: {err}"))
}

fn pack_image(png: &str, name: &str, output: &str, scale: u32) -> Result<(), String> {
    let decoded = image::read_png(Path::new(png))?;
    let source_name = format!("{name}.png");
    let asset = rendition::ImageAsset {
        name,
        identifier: rendition::identifier_for_name(name),
        image: rendition::BgraImage {
            name: &source_name,
            width: decoded.width,
            height: decoded.height,
            scale,
            pixels: &decoded.bgra,
        },
    };
    let car = rendition::pack_image(&asset).map_err(|err| err.to_string())?;
    std::fs::write(output, car).map_err(|err| format!("{output}: {err}"))
}

/// Partial Info.plist actool writes when a catalog has no icon or launch
/// image entries.
const EMPTY_PARTIAL_PLIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict/>
</plist>
"#;

fn partial_plist_contents(
    icon: Option<&str>,
    platform: Option<&str>,
    target_devices: &[String],
) -> String {
    let Some(icon) = icon else {
        return EMPTY_PARTIAL_PLIST.to_string();
    };
    if platform == Some("macosx") {
        return format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleIconFile</key>
	<string>{icon}</string>
	<key>CFBundleIconName</key>
	<string>{icon}</string>
</dict>
</plist>
"#
        );
    }
    let primary = format!(
        "\t<key>CFBundleIcons</key>\n\t<dict>\n\t\t<key>CFBundlePrimaryIcon</key>\n\t\t<dict>\n\t\t\t<key>CFBundleIconFiles</key>\n\t\t\t<array>\n\t\t\t\t<string>{icon}60x60</string>\n\t\t\t</array>\n\t\t\t<key>CFBundleIconName</key>\n\t\t\t<string>{icon}</string>\n\t\t</dict>\n\t</dict>\n"
    );
    let ipad = if target_devices.iter().any(|device| device == "ipad") {
        format!(
            "\t<key>CFBundleIcons~ipad</key>\n\t<dict>\n\t\t<key>CFBundlePrimaryIcon</key>\n\t\t<dict>\n\t\t\t<key>CFBundleIconFiles</key>\n\t\t\t<array>\n\t\t\t\t<string>{icon}60x60</string>\n\t\t\t\t<string>{icon}76x76</string>\n\t\t\t</array>\n\t\t\t<key>CFBundleIconName</key>\n\t\t\t<string>{icon}</string>\n\t\t</dict>\n\t</dict>\n"
        )
    } else {
        String::new()
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
{primary}{ipad}</dict>
</plist>
"#
    )
}

/// The subset of actool's command line we act on.
struct CompileArgs {
    output: String,
    catalogs: Vec<String>,
    partial_plist: Option<String>,
    platform: Option<String>,
    target_devices: Vec<String>,
}

/// Writes the loose `AppIcon*.png` files iOS references from
/// `CFBundleIconFiles`, resizing the largest available icon rendition.
fn write_loose_icons(
    output_dir: &str,
    icon: &pack::IconSetOutput,
    target_devices: &[String],
) -> Result<(), String> {
    let Some(source) = icon.images.iter().max_by_key(|image| image.width) else {
        return Ok(());
    };
    let decoded = image::DecodedImage {
        width: source.width,
        height: source.height,
        bgra: source.bgra.clone(),
    };
    let sizes = if target_devices.iter().any(|device| device == "ipad") {
        vec![(120u32, 120u32, "60x60@2x"), (152, 152, "76x76@2x~ipad")]
    } else {
        vec![(120u32, 120u32, "60x60@2x")]
    };
    for (width, height, suffix) in sizes {
        let resized = image::resize_bgra(&decoded, width, height);
        let png = image::encode_png(width, height, &resized.bgra)?;
        let path = Path::new(output_dir).join(format!("{}{suffix}.png", icon.name));
        std::fs::write(&path, png).map_err(|err| format!("{}: {err}", path.display()))?;
    }
    Ok(())
}

fn compile_catalogs(args: &CompileArgs) -> Result<(), String> {
    if args.catalogs.is_empty() {
        return Err("no asset catalogs were given".to_string());
    }
    let roots: Vec<PathBuf> = args.catalogs.iter().map(PathBuf::from).collect();
    let catalog = catalog::Catalog::parse_dirs(roots.iter().map(PathBuf::as_path))
        .map_err(|err| err.to_string())?;
    let packed = pack::pack_with_options(
        &catalog,
        &pack::PackOptions {
            target_devices: args.target_devices.clone(),
        },
    )?;
    std::fs::create_dir_all(&args.output).map_err(|err| format!("{}: {err}", args.output))?;
    let car = Path::new(&args.output).join("Assets.car");
    std::fs::write(&car, &packed.bytes).map_err(|err| format!("{}: {err}", car.display()))?;

    if args.platform.as_deref() == Some("macosx") {
        for icon in &packed.app_icons {
            let path = Path::new(&args.output).join(format!("{}.icns", icon.name));
            let bytes = icns::encode(&icon.images)?;
            std::fs::write(&path, bytes).map_err(|err| format!("{}: {err}", path.display()))?;
        }
    } else {
        for icon in &packed.app_icons {
            write_loose_icons(&args.output, icon, &args.target_devices)?;
        }
    }

    if let Some(path) = &args.partial_plist {
        let icon = if packed.app_icons.len() == 1 {
            Some(packed.app_icons[0].name.as_str())
        } else {
            None
        };
        std::fs::write(
            path,
            partial_plist_contents(icon, args.platform.as_deref(), &args.target_devices),
        )
        .map_err(|err| format!("{path}: {err}"))?;
    }
    for warning in &packed.warnings {
        eprintln!("xctoolrunner: warning: {warning}");
    }
    Ok(())
}

/// Extracts the subset of actool's command line we act on. The remaining
/// flags are accepted (and ignored) so rules_apple can drive the tool.
fn parse_compile_args(args: &[String]) -> Result<CompileArgs, String> {
    let mut output = None;
    let mut catalogs = Vec::new();
    let mut partial_plist = None;
    let mut platform = None;
    let mut target_devices = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        match arg {
            "--compile" => {
                output = args.get(index + 1).cloned();
                index += 2;
            }
            "--output-partial-info-plist" => {
                partial_plist = args.get(index + 1).cloned();
                index += 2;
            }
            "--platform" => {
                platform = args.get(index + 1).cloned();
                index += 2;
            }
            "--target-device" => {
                if let Some(device) = args.get(index + 1) {
                    target_devices.push(device.clone());
                }
                index += 2;
            }
            "--minimum-deployment-target"
            | "--minimum-deployment-os-version"
            | "--app-icon"
            | "--alternate-app-icon"
            | "--launch-image"
            | "--output-format" => {
                index += 2;
            }
            _ if arg.starts_with('-') => {
                index += 1;
            }
            _ => {
                catalogs.push(arg.to_string());
                index += 1;
            }
        }
    }
    Ok(CompileArgs {
        output: output.ok_or_else(|| "--compile requires an output directory".to_string())?,
        catalogs,
        partial_plist,
        platform,
        target_devices,
    })
}

/// Adapts the argv rules_apple passes to `xctoolrunner` to the tool's own
/// CLI: selects the tool, drops its subcommand and resolves `[ABSOLUTE]`
/// path prefixes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Tool {
    Actool,
    Ibtool,
}

fn normalize_tool_args(mut args: Vec<String>) -> Result<(Tool, Vec<String>), String> {
    let mut tool = Tool::Actool;
    if let Some(first) = args.first().cloned() {
        if !first.starts_with('-') {
            tool = match first.as_str() {
                "actool" => Tool::Actool,
                "ibtool" => Tool::Ibtool,
                other => return Err(format!("{other} is not available on this platform yet")),
            };
            args.remove(0);
            for arg in &mut args {
                if let Some(path) = arg.strip_prefix("[ABSOLUTE]") {
                    *arg = std::fs::canonicalize(path)
                        .map(|resolved| resolved.to_string_lossy().into_owned())
                        .unwrap_or_else(|_| path.to_string());
                }
            }
        }
    }
    Ok((tool, args))
}

fn main() -> ExitCode {
    // rules_apple drives Xcode tools through `xctoolrunner <tool> <args...>`.
    // When we are installed as that runner, accept the tool subcommand.
    let (tool, args) = match normalize_tool_args(std::env::args().skip(1).collect()) {
        Ok(normalized) => normalized,
        Err(err) => {
            eprintln!("xctoolrunner: {err}");
            return ExitCode::FAILURE;
        }
    };

    if tool == Tool::Ibtool {
        return match ibtool::run(&args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("ibtool: {err}");
                ExitCode::FAILURE
            }
        };
    }

    if let Some(position) = args.iter().position(|arg| arg == "--xapple-dump-car") {
        let Some(path) = args.get(position + 1) else {
            eprintln!("xctoolrunner: --xapple-dump-car requires a path");
            return ExitCode::FAILURE;
        };
        return match dump_car(path) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("xctoolrunner: {err}");
                ExitCode::FAILURE
            }
        };
    }

    if let Some(position) = args.iter().position(|arg| arg == "--xapple-rewrite-car") {
        let (Some(input), Some(output)) = (args.get(position + 1), args.get(position + 2)) else {
            eprintln!("xctoolrunner: --xapple-rewrite-car requires an input and an output path");
            return ExitCode::FAILURE;
        };
        let minimal_header = args.iter().any(|arg| arg == "--xapple-minimal-header");
        return match rewrite_car(input, output, minimal_header) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("xctoolrunner: {err}");
                ExitCode::FAILURE
            }
        };
    }

    if let Some(position) = args.iter().position(|arg| arg == "--xapple-canvas-size") {
        let Some(path) = args.get(position + 1) else {
            eprintln!("xctoolrunner: --xapple-canvas-size requires a path");
            return ExitCode::FAILURE;
        };
        return match canvas_size(path) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("xctoolrunner: {err}");
                ExitCode::FAILURE
            }
        };
    }

    if let Some(position) = args.iter().position(|arg| arg == "--xapple-dump-nib-graph") {
        let Some(path) = args.get(position + 1) else {
            eprintln!("xctoolrunner: --xapple-dump-nib-graph requires a path");
            return ExitCode::FAILURE;
        };
        return match dump_nib_graph(path) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("xctoolrunner: {err}");
                ExitCode::FAILURE
            }
        };
    }

    if let Some(position) = args.iter().position(|arg| arg == "--xapple-dump-nib") {
        let Some(path) = args.get(position + 1) else {
            eprintln!("xctoolrunner: --xapple-dump-nib requires a path");
            return ExitCode::FAILURE;
        };
        return match dump_nib(path) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("xctoolrunner: {err}");
                ExitCode::FAILURE
            }
        };
    }

    if let Some(position) = args.iter().position(|arg| arg == "--xapple-rewrite-nib") {
        let (Some(input), Some(output)) = (args.get(position + 1), args.get(position + 2)) else {
            eprintln!("xctoolrunner: --xapple-rewrite-nib requires an input and an output path");
            return ExitCode::FAILURE;
        };
        return match rewrite_nib(input, output) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("xctoolrunner: {err}");
                ExitCode::FAILURE
            }
        };
    }

    if let Some(position) = args.iter().position(|arg| arg == "--xapple-pack-image") {
        let (Some(png), Some(name), Some(output)) = (
            args.get(position + 1),
            args.get(position + 2),
            args.get(position + 3),
        ) else {
            eprintln!(
                "actool: --xapple-pack-image requires a PNG path, an asset name and an output path"
            );
            return ExitCode::FAILURE;
        };
        let scale = args
            .iter()
            .position(|arg| arg == "--xapple-scale")
            .and_then(|position| args.get(position + 1))
            .map(|value| value.parse::<u32>())
            .transpose();
        let scale = match scale {
            Ok(scale) => scale.unwrap_or(1),
            Err(err) => {
                eprintln!("xctoolrunner: invalid --xapple-scale value: {err}");
                return ExitCode::FAILURE;
            }
        };
        return match pack_image(png, name, output, scale) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("xctoolrunner: {err}");
                ExitCode::FAILURE
            }
        };
    }

    if args.iter().any(|arg| arg == "--compile") {
        let compile = match parse_compile_args(&args) {
            Ok(parsed) => parsed,
            Err(err) => {
                eprintln!("xctoolrunner: {err}");
                return ExitCode::FAILURE;
            }
        };
        return match compile_catalogs(&compile) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("xctoolrunner: {err}");
                ExitCode::FAILURE
            }
        };
    }

    eprintln!("xctoolrunner: nothing to do (expected --compile or an --xapple-* inspection flag)");
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_xctoolrunner_subcommand_and_path_prefix() {
        let args = vec![
            "actool".to_string(),
            "--compile".to_string(),
            "[ABSOLUTE]bazel-out/some/where".to_string(),
        ];
        let (tool, normalized) = normalize_tool_args(args).expect("normalize");
        assert_eq!(tool, Tool::Actool);
        assert_eq!(normalized[0], "--compile");
        assert_eq!(normalized[1], "bazel-out/some/where");
    }

    #[test]
    fn selects_the_ibtool_subcommand() {
        let args = vec!["ibtool".to_string(), "--compile".to_string()];
        let (tool, normalized) = normalize_tool_args(args).expect("normalize");
        assert_eq!(tool, Tool::Ibtool);
        assert_eq!(normalized, vec!["--compile"]);
    }

    #[test]
    fn rejects_unimplemented_tools() {
        let err = normalize_tool_args(vec!["momc".to_string()]).unwrap_err();
        assert!(err.contains("momc"), "{err}");
    }

    #[test]
    fn leaves_standalone_invocations_alone() {
        let args = vec!["--compile".to_string(), "out".to_string()];
        let (tool, normalized) = normalize_tool_args(args.clone()).expect("normalize");
        assert_eq!(tool, Tool::Actool);
        assert_eq!(normalized, args);
    }
}
