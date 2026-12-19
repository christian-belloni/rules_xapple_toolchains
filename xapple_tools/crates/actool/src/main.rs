//! `actool`: compiles asset catalogs into `Assets.car`.
//!
//! Phase A0 implements inspection only: `--xapple-dump-car <path>` parses an
//! existing archive and prints its canonical form. Compilation itself fails
//! strictly until the writer phases land, so no catalog can be silently
//! miscompiled.

use std::process::ExitCode;

fn dump_car(path: &str) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|err| format!("{path}: {err}"))?;
    let store = xapple_core::bom::BomStore::parse(&bytes).map_err(|err| format!("{path}: {err}"))?;
    print!("{}", store.canonical_dump());
    Ok(())
}

fn rewrite_car(input: &str, output: &str) -> Result<(), String> {
    let bytes = std::fs::read(input).map_err(|err| format!("{input}: {err}"))?;
    let store = xapple_core::bom::BomStore::parse(&bytes).map_err(|err| format!("{input}: {err}"))?;
    let rebuilt = store.rebuild();
    std::fs::write(output, rebuilt).map_err(|err| format!("{output}: {err}"))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if let Some(position) = args.iter().position(|arg| arg == "--xapple-rewrite-car") {
        let (Some(input), Some(output)) = (args.get(position + 1), args.get(position + 2)) else {
            eprintln!("actool: --xapple-rewrite-car requires an input and an output path");
            return ExitCode::FAILURE;
        };
        return match rewrite_car(input, output) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("actool: {err}");
                ExitCode::FAILURE
            }
        };
    }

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

    eprintln!(
        "actool: catalog compilation is not implemented yet (phase A0 provides \
         --xapple-dump-car); refusing to produce an incomplete Assets.car"
    );
    ExitCode::FAILURE
}
