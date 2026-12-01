//! `migrate up` and `migrate status` (feature 001 T013).
//!
//! ```text
//! DATABASE_URL_OWNER=postgres://manbitna_owner@localhost/manbitna cargo run -p migrate -- up
//! ```
//!
//! Connects as the owner role (a direct connection, never Hyperdrive) and applies the files of
//! `migrations/` in order. `--dir <path>` points at another directory. `--demo` also applies
//! `migrations/demo/` after them (feature 010: only demo databases receive it); without it that
//! folder is never read.

use std::path::PathBuf;
use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("migrate: {e}");
            ExitCode::from(1)
        }
    }
}

async fn run() -> migrate::Result<()> {
    let mut args = std::env::args().skip(1);
    let mut command = None;
    let mut dir = migrate::default_dir();
    let mut demo = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--dir" => dir = PathBuf::from(args.next().ok_or("--dir needs a path")?),
            "--demo" => demo = true,
            "up" | "status" => command = Some(arg),
            other => return Err(format!("unknown argument `{other}`\nusage: migrate [--dir <path>] [--demo] up|status").into()),
        }
    }
    let command = command.ok_or("usage: migrate [--dir <path>] [--demo] up|status")?;
    let url = std::env::var("DATABASE_URL_OWNER")
        .map_err(|_| "DATABASE_URL_OWNER is not set (a postgres:// URL of the owner role)")?;
    let migrations = migrate::load_set(&dir, demo)?;
    let mut client = migrate::connect(&url).await?;
    match command.as_str() {
        "up" => {
            let report = migrate::up(&mut client, &migrations).await?;
            if report.applied.is_empty() {
                println!("migrate: nothing to apply ({} already applied)", report.already_applied);
            } else {
                for name in &report.applied {
                    println!("migrate: applied {name}");
                }
                println!(
                    "migrate: {} applied, {} already applied",
                    report.applied.len(),
                    report.already_applied
                );
            }
        }
        _ => {
            for (name, applied) in migrate::status(&client, &migrations).await? {
                println!("{} {name}", if applied { "applied " } else { "pending " });
            }
        }
    }
    Ok(())
}
