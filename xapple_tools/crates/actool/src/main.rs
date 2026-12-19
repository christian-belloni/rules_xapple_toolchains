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

    eprintln!(
        "actool: catalog compilation is not implemented yet (phase A0 provides \
         --xapple-dump-car); refusing to produce an incomplete Assets.car"
    );
    ExitCode::FAILURE
}
