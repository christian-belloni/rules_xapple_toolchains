//! `actool`: compiles asset catalogs into `Assets.car`.
//!
//! This crate is being built up phase by phase. Inspection and archive
//! rewriting are implemented; catalog compilation fails strictly until the
//! writer phases land, so no catalog can be silently miscompiled.

mod car_header;

use std::process::ExitCode;

fn dump_car(path: &str) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|err| format!("{path}: {err}"))?;
    let store = xapple_core::bom::BomStore::parse(&bytes).map_err(|err| format!("{path}: {err}"))?;
    print!("{}", store.canonical_dump());
    Ok(())
}

fn rewrite_car(input: &str, output: &str, minimal_header: bool) -> Result<(), String> {
    let bytes = std::fs::read(input).map_err(|err| format!("{input}: {err}"))?;
    let store = xapple_core::bom::BomStore::parse(&bytes).map_err(|err| format!("{input}: {err}"))?;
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

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if let Some(position) = args.iter().position(|arg| arg == "--xapple-dump-car") {
        let Some(path) = args.get(position + 1) else {
            eprintln!("actool: --xapple-dump-car requires a path");
            return ExitCode::FAILURE;
        };
        return match dump_car(path) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("actool: {err}");
                ExitCode::FAILURE
            }
        };
    }

    if let Some(position) = args.iter().position(|arg| arg == "--xapple-rewrite-car") {
        let (Some(input), Some(output)) = (args.get(position + 1), args.get(position + 2)) else {
            eprintln!("actool: --xapple-rewrite-car requires an input and an output path");
            return ExitCode::FAILURE;
        };
        let minimal_header = args.iter().any(|arg| arg == "--xapple-minimal-header");
        return match rewrite_car(input, output, minimal_header) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("actool: {err}");
                ExitCode::FAILURE
            }
        };
    }

    eprintln!(
        "actool: catalog compilation is not implemented yet (inspection and \
         --xapple-rewrite-car are available); refusing to produce an \
         incomplete Assets.car"
    );
    ExitCode::FAILURE
}
