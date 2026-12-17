//! Every line the server writes goes through the typed log module (feature 032 FR-010, SC-005): no raw
//! `console_*!`, `println!`, `eprintln!` or `dbg!` outside the few places named here, each with its reason.
//! A source scan, in the style of `demo_mailbox.rs`.

use std::fs;
use std::path::{Path, PathBuf};

/// (file suffix, reason). The sink is where the typed lines finally reach the console; the dev mailer
/// prints the message a developer asked for with `EMAIL_API_KEY=dev` and is never wired in a real environment.
const ALLOWED: &[(&str, &str)] = &[
    ("crates/worker/src/obs.rs", "the console sink itself"),
    (
        "crates/worker/src/runtime.rs",
        "the dev mailer's print (EMAIL_API_KEY=dev)",
    ),
    (
        "crates/app/src/mail.rs",
        "DevMailer::stdout, the local devserver's mailer",
    ),
    ("crates/app/src/obs.rs", "doc comments naming the macros"),
    (
        "crates/app/src/obs/decorators.rs",
        "doc comments naming the macros",
    ),
];

const BANNED: &[&str] = &[
    "console_log!",
    "console_error!",
    "console_warn!",
    "console_debug!",
    "println!(",
    "eprintln!(",
    "dbg!(",
];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn no_server_source_writes_to_the_console_outside_the_log_module() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for dir in ["crates/app/src", "crates/worker/src"] {
        rust_files(&root.join(dir), &mut files);
    }
    assert!(files.len() > 20, "the scan found the sources");
    let mut offenders = Vec::new();
    for file in files {
        let relative = file
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let relative = relative.trim_start_matches("./").to_owned();
        if ALLOWED.iter().any(|(suffix, _)| relative.ends_with(suffix)) {
            continue;
        }
        for (number, line) in fs::read_to_string(&file).unwrap().lines().enumerate() {
            let code = line.trim_start();
            if code.starts_with("//") {
                continue;
            }
            if let Some(hit) = BANNED.iter().find(|b| line.contains(**b)) {
                offenders.push(format!("{relative}:{}: {hit}", number + 1));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "raw console output, use app::obs instead:\n{}",
        offenders.join("\n")
    );
}
