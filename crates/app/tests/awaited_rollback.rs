//! Production reaches Postgres through Hyperdrive, where a `START TRANSACTION` sent right behind the
//! `ROLLBACK` that dropping a transaction only queues is never answered: the request hangs until its
//! five-second deadline. Local tests connect straight to Postgres and cannot see it, so this reads
//! the source: a request is committed or rolled back, never dropped.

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
fn no_request_is_dropped_in_place_of_an_awaited_rollback() {
    let mut files = Vec::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
    let dropped: Vec<_> = files
        .iter()
        .flat_map(|path| {
            let text = std::fs::read_to_string(path).unwrap();
            text.lines()
                .enumerate()
                .filter(|(_, line)| line.contains("drop(req)"))
                .map(|(n, _)| format!("{}:{}", path.display(), n + 1))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(dropped.is_empty(), "use `req.rollback().await`: {dropped:#?}");
}
