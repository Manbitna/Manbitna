//! `seed fixtures`: loads the fictional fixture schools (feature 001 T014).
//!
//! ```text
//! DATABASE_URL_OWNER=postgres://manbitna_owner@localhost/manbitna cargo run -p seed -- fixtures
//! ```
//!
//! Fictional data only. Never point this at a database that holds real school data.

use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("seed: {e}");
            ExitCode::from(1)
        }
    }
}

async fn run() -> seed::Result<()> {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("fixtures") => {}
        _ => return Err("usage: seed fixtures [--skip scheduling]".into()),
    }
    let mut options = seed::Options { timetable: true, ..seed::Options::default() };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--skip" => options.skip.push(args.next().ok_or("--skip needs a step group name (scheduling)")?),
            other => return Err(format!("unknown argument `{other}`\nusage: seed fixtures [--skip scheduling]").into()),
        }
    }
    let url = std::env::var("DATABASE_URL_OWNER")
        .map_err(|_| "DATABASE_URL_OWNER is not set (a postgres:// URL of the owner role)")?;
    let mut client = migrate::connect(&url).await?;
    if seed::fixtures_with(&mut client, &options).await? {
        println!("seed: loaded the fixture schools sidr and nour");
        println!("seed: loaded the 002 fixtures: 32 active students at sidr, 12 at nour (fictional; see tools/seed/src/students.rs)");
        if options.skip.iter().any(|s| s == seed::scheduling::STEP) {
            println!("seed: skipped the 003 step group `scheduling`");
        } else {
            println!("seed: loaded the 003 calendar fixtures (years, terms, programmes, rooms, a draft holiday) and the staff directory (7 staff members at sidr and 1 at nour, with availability and a phone number each), then the groups (5 at sidr with the second teacher's stint, 2 at nour), their teaching assignments and memberships from today, then the published timetables (sidr's week; nour's regular and special timetables) with their sessions");
        }
        println!("seed: pending invitation links (fictional; the origin is the devserver's):");
        println!("  http://localhost:8787/i/{}  (Salma, teacher, Sidr)", seed::ids::INVITATION_TOKEN_SIDR);
        println!("  http://localhost:8787/i/{}  (Huda, administrator, Nour)", seed::ids::INVITATION_TOKEN_NOUR);
    } else {
        println!("seed: the fixtures are already loaded; nothing changed");
    }
    Ok(())
}
