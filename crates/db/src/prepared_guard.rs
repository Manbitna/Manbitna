//! Production reaches Postgres through Hyperdrive, which rejects the Close message a dropped
//! prepared statement sends: `FATAL 58000 Protocol Error: Unexpected protocol code: C`. That made
//! every `conversations/preview` call a 503. `query`, `query_one`, `query_opt`, `execute` and
//! `prepare` with a SQL string all prepare a named statement; `query_typed` does not. Server code
//! must use `query_typed` (or `batch_execute`, a simple query).

use std::path::{Path, PathBuf};

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn server_code_never_prepares_a_statement() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for krate in ["db", "app", "domain"] {
        sources(&root.join(krate).join("src"), &mut files);
    }
    let calls = ["query", "query_one", "query_opt", "execute", "prepare"];
    let mut offenders = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        for (at, _) in text.match_indices('.') {
            let after = &text[at + 1..];
            for call in calls {
                if let Some(args) = after.strip_prefix(call).and_then(|a| a.strip_prefix('(')) {
                    // `uri.query()` and the like take no SQL.
                    if !args.trim_start().starts_with(')') {
                        let line = text[..at].matches('\n').count() + 1;
                        offenders.push(format!("{}:{line}", file.display()));
                    }
                }
            }
        }
    }
    assert!(offenders.is_empty(), "prepared statements (use query_typed): {offenders:#?}");
}
