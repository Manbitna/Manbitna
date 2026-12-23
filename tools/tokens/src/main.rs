//! `tokens` command line (feature 009 T020).
//!
//! ```text
//! tokens check [--previous <catalog.json>] [--root <dir>]
//! tokens derive [--root <dir>]
//! tokens build  [--root <dir>]
//! tokens verify [--root <dir>]
//! tokens budget [--root <dir>]
//! ```
//!
//! Exit status 0 on success, 1 when a check or verification fails, 2 on usage or I/O errors.

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: tokens <check [--previous FILE] | derive | build | verify | budget | parity> [--root DIR]";

struct Args {
    command: String,
    previous: Option<PathBuf>,
    root: Option<PathBuf>,
}

fn parse_args() -> Result<Args, String> {
    let mut it = std::env::args().skip(1);
    let command = it.next().ok_or(USAGE)?;
    let (mut previous, mut root) = (None, None);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--previous" => previous = Some(PathBuf::from(it.next().ok_or("--previous needs a file")?)),
            "--root" => root = Some(PathBuf::from(it.next().ok_or("--root needs a directory")?)),
            other => return Err(format!("unknown argument `{other}`\n{USAGE}")),
        }
    }
    if previous.is_some() && command != "check" {
        return Err("--previous only applies to `check`".to_string());
    }
    Ok(Args { command, previous, root })
}

fn run() -> Result<bool, String> {
    let args = parse_args()?;
    let explicit_root = args.root.is_some();
    let root = match args.root {
        Some(r) => r,
        None => tokens::find_root(&std::env::current_dir().map_err(|e| e.to_string())?)?,
    };
    match args.command.as_str() {
        "check" => {
            let (cat, tok) = tokens::load(&root)?;
            let previous = match &args.previous {
                Some(p) => {
                    let text = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
                    Some(tokens::check::PreviousCatalog::parse(&text).map_err(|e| format!("{}: {e}", p.display()))?)
                }
                None => None,
            };
            let report = tokens::check::check_all(&cat, &tok, previous.as_ref(), &root)?;
            print!("{}", report.render());
            let failed = report.failures().len();
            if failed == 0 {
                println!("\ntokens check: {} rules passed", report.lines.len());
                Ok(true)
            } else {
                println!("\ntokens check: {failed} of {} rules FAILED", report.lines.len());
                Ok(false)
            }
        }
        "derive" => {
            let changes = tokens::run_derive(&root)?;
            if changes.is_empty() {
                println!("tokens derive: design/catalog.json already up to date");
            } else {
                for c in &changes {
                    println!("  {c}");
                }
                println!("tokens derive: updated {} values in design/catalog.json", changes.len());
            }
            Ok(true)
        }
        "build" => {
            let written = tokens::run_build(&root)?;
            if written.is_empty() {
                println!("tokens build: all generated files already up to date");
            } else {
                for w in &written {
                    println!("  wrote {w}");
                }
                println!("tokens build: {} files written", written.len());
            }
            Ok(true)
        }
        "verify" => {
            let problems = tokens::run_verify(&root)?;
            if problems.is_empty() {
                println!("tokens verify: every generated file matches a fresh build");
                Ok(true)
            } else {
                for p in &problems {
                    println!("  {p}");
                }
                println!("tokens verify: {} problems", problems.len());
                Ok(false)
            }
        }
        "budget" => {
            // `--root` names an already staged tree; the repository itself is staged first.
            let report = if explicit_root { tokens::budget::measure(&root)? } else { tokens::budget::measure_shipped(&root)? };
            print!("{}", report.render());
            let over = report.failures().len();
            if over == 0 {
                println!("\ntokens budget: every figure is within its budget");
                Ok(true)
            } else {
                println!("\ntokens budget: {over} figures OVER budget");
                Ok(false)
            }
        }
        "parity" => {
            let report = tokens::parity::check_parity(&root)?;
            print!("{}", report.render());
            let (android_only, ios_only) = tokens::parity::school_pages_diff(&root)?;
            if !android_only.is_empty() || !ios_only.is_empty() {
                println!("\ntokens parity: school pages differ between Android and iPhone (017 FR-003): Android only {android_only:?}, iPhone only {ios_only:?}");
                return Ok(false);
            }
            let web = tokens::parity::phone_web_diff(&root)?;
            if !web.is_empty() {
                println!("\ntokens parity: phone web and Android differ (033 FR-028):\n  {}", web.join("\n  "));
                return Ok(false);
            }
            let blocks = tokens::parity::check_blocks(&root)?;
            print!("{}", blocks.render());
            let block_gaps = blocks.failures().len();
            if block_gaps > 0 {
                println!("\ntokens parity: {block_gaps} shell or home block rows have gaps (012 FR-055)");
                return Ok(false);
            }
            println!("\ntokens parity: shell and home blocks: {} rows, {} not built yet", blocks.rows.len(), blocks.pending());
            let missing = report.failures().len();
            let ios_missing = report.ios_missing().len();
            if missing == 0 {
                if ios_missing == 0 {
                    println!("\ntokens parity: all {} contract components present on web, Android and iOS", report.rows.len());
                } else {
                    println!("\ntokens parity: all {} contract components present on web and Android; {ios_missing} not on iOS yet (not required, see IOS_PARITY_REQUIRED)", report.rows.len());
                }
                Ok(true)
            } else {
                println!("\ntokens parity: {missing} of {} components have parity gaps", report.rows.len());
                Ok(false)
            }
        }
        other => Err(format!("unknown command `{other}`\n{USAGE}")),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("tokens: {e}");
            ExitCode::from(2)
        }
    }
}
