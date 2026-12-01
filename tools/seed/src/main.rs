//! `seed fixtures`: loads the fictional fixture schools (feature 001 T014).
//! `seed demo-template`: writes the demo school's template (feature 010 T010; a database migrated with
//! `migrate up --demo`).
//!
//! ```text
//! DATABASE_URL_OWNER=postgres://manbitna_owner@localhost/manbitna cargo run -p seed -- fixtures
//! DATABASE_URL_OWNER=postgres://manbitna_owner@localhost/manbitna cargo run -p seed -- demo-template [--erase-copies]
//! ```
//!
//! Fictional data only. Never point this at a database that holds real school data.

use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("seed: {}", describe(&*e));
            ExitCode::from(1)
        }
    }
}

/// The server's message, detail and position for a database error, which `Display` of it hides.
fn describe(e: &(dyn std::error::Error + 'static)) -> String {
    match e.downcast_ref::<tokio_postgres::Error>().and_then(|e| e.as_db_error()) {
        Some(db) => {
            let mut s = format!("{} ({})", db.message(), db.code().code());
            if let Some(detail) = db.detail() {
                s.push_str(&format!(": {detail}"));
            }
            if let Some(wher) = db.where_() {
                s.push_str(&format!(" [{wher}]"));
            }
            s
        }
        None => e.to_string(),
    }
}

async fn demo_template(args: impl Iterator<Item = String>) -> seed::Result<()> {
    let mut options = seed::demo::Options::default();
    for arg in args {
        match arg.as_str() {
            "--erase-copies" => options.erase_copies = true,
            other => return Err(format!("unknown argument `{other}`\nusage: seed demo-template [--erase-copies]").into()),
        }
    }
    let url = std::env::var("DATABASE_URL_OWNER")
        .map_err(|_| "DATABASE_URL_OWNER is not set (a postgres:// URL of the owner role)")?;
    let mut client = migrate::connect(&url).await?;
    match seed::demo::demo_template(&mut client, &options).await? {
        seed::demo::Outcome::Written(v) => println!("seed: wrote the demo template, version {v}"),
        seed::demo::Outcome::Rewritten { from, to } => {
            println!("seed: rewrote the demo template, version {from} to {to} (copies already made are left alone)");
        }
        seed::demo::Outcome::Unchanged(v) => println!("seed: the demo template is already at version {v}; nothing changed"),
    }
    Ok(())
}

async fn run() -> seed::Result<()> {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("fixtures") => {}
        Some("demo-template") => return demo_template(args).await,
        _ => return Err("usage: seed fixtures [--skip scheduling] | seed demo-template [--erase-copies]".into()),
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
