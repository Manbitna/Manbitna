//! `brand`: exports the brand asset set (feature 009 T076).
//!
//! brand export   write brand/export/, the Android icon layers, static/manifest.webmanifest and the favicons
//! brand check    fail when any generated file is missing or stale (run in CI)

use std::process::ExitCode;

fn main() -> ExitCode {
    let root = brand::repo_root();
    let result = match std::env::args().nth(1).as_deref() {
        Some("export") => brand::generate(root).and_then(|out| {
            let changed = brand::write(root, &out)?;
            println!("brand: {} files, {} written", out.len(), changed.len());
            for c in changed {
                println!("  {c}");
            }
            Ok(())
        }),
        Some("check") => brand::generate(root).and_then(|out| {
            let stale = brand::stale(root, &out);
            if stale.is_empty() {
                println!("brand: {} files up to date", out.len());
                Ok(())
            } else {
                Err(format!(
                    "stale or missing generated files (run `cargo run -p brand -- export`):\n  {}",
                    stale.join("\n  ")
                ))
            }
        }),
        _ => Err("usage: brand export | brand check".to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("brand: {e}");
            ExitCode::FAILURE
        }
    }
}
