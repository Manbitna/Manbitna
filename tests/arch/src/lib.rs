//! Architecture tests (feature 002 T005; quickstart V23).
//!
//! Some rules are about where something may appear in the sources, not about types: "the `sex`
//! column is read only for Arabic grammatical gender and the 003 group filter" (FR-002, research
//! R13) is the first. This crate holds the source scanner those tests share, so each rule is a
//! few lines in `tests/*.rs`:
//!
//! ```ignore
//! let hits = arch_tests::scan(&arch_tests::repo_root(), &["rs", "sql"], |line| line.contains("students.sex"));
//! ```
//!
//! The scanner walks the repository, skipping build output, dependencies and version control, and
//! reads every file with one of the given extensions as text. It is plain `std`: no dependencies.

use std::path::{Path, PathBuf};

/// A line that matched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    /// Path relative to the scanned root, with `/` separators.
    pub file: String,
    /// 1-based line number.
    pub line: usize,
    /// The line, trimmed.
    pub text: String,
}

impl std::fmt::Display for Hit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}: {}", self.file, self.line, self.text)
    }
}

/// Directories never scanned: build output, installed dependencies, version control and the
/// worktrees of other agents.
const SKIPPED_DIRS: [&str; 7] = ["target", "node_modules", ".git", ".claude", ".agents", ".wrangler", "test-results"];

/// The root of this repository (two levels above this crate).
pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").components().collect::<PathBuf>()
}

/// Every file under `root` with one of `extensions` (no dot), sorted, skipping [`SKIPPED_DIRS`].
pub fn files(root: &Path, extensions: &[&str]) -> Vec<PathBuf> {
    fn walk(dir: &Path, extensions: &[&str], out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if path.is_dir() {
                if !SKIPPED_DIRS.contains(&name.as_ref()) {
                    walk(&path, extensions, out);
                }
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| extensions.contains(&e))
            {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, extensions, &mut out);
    out.sort();
    out
}

/// The lines of the files under `root` with one of `extensions` for which `matches` is true.
/// A file that is not valid UTF-8 is skipped.
pub fn scan(root: &Path, extensions: &[&str], matches: impl Fn(&str) -> bool) -> Vec<Hit> {
    let mut hits = Vec::new();
    for path in files(root, extensions) {
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let file = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        for (i, line) in text.lines().enumerate() {
            if matches(line) {
                hits.push(Hit { file: file.clone(), line: i + 1, text: line.trim().to_string() });
            }
        }
    }
    hits
}

/// [`scan`] without the hits in `allowed` files: a path relative to `root`, or a directory
/// prefix ending in `/`.
pub fn scan_except(
    root: &Path,
    extensions: &[&str],
    allowed: &[&str],
    matches: impl Fn(&str) -> bool,
) -> Vec<Hit> {
    scan(root, extensions, matches)
        .into_iter()
        .filter(|h| !allowed.iter().any(|a| h.file == *a || (a.ends_with('/') && h.file.starts_with(a))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("mb-arch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("crates/a/src")).unwrap();
        std::fs::create_dir_all(root.join("target/debug")).unwrap();
        std::fs::create_dir_all(root.join("migrations")).unwrap();
        std::fs::write(root.join("crates/a/src/lib.rs"), "fn a() {}\nlet s = students.sex;\n").unwrap();
        std::fs::write(root.join("migrations/0010_x.sql"), "SELECT sex FROM students;\n").unwrap();
        std::fs::write(root.join("target/debug/gen.rs"), "students.sex\n").unwrap();
        std::fs::write(root.join("notes.txt"), "students.sex\n").unwrap();
        root
    }

    #[test]
    fn finds_lines_in_the_wanted_extensions_and_skips_build_output() {
        let root = tree("scan");
        let hits = scan(&root, &["rs", "sql"], |l| l.contains("sex"));
        let files: Vec<&str> = hits.iter().map(|h| h.file.as_str()).collect();
        assert_eq!(files, ["crates/a/src/lib.rs", "migrations/0010_x.sql"]);
        assert_eq!(hits[0].line, 2);
        assert_eq!(hits[0].text, "let s = students.sex;");
        assert_eq!(hits[0].to_string(), "crates/a/src/lib.rs:2: let s = students.sex;");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn allowed_files_and_directories_are_left_out() {
        let root = tree("allow");
        let all = |l: &str| l.contains("sex");
        assert_eq!(scan_except(&root, &["rs", "sql"], &["migrations/"], all).len(), 1);
        assert_eq!(scan_except(&root, &["rs", "sql"], &["crates/a/src/lib.rs"], all).len(), 1);
        assert!(scan_except(&root, &["rs", "sql"], &["crates/a/src/lib.rs", "migrations/"], all).is_empty());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_repository_root_holds_the_workspace() {
        let root = repo_root();
        assert!(root.join("Cargo.toml").is_file());
        assert!(root.join("migrations").is_dir());
        assert!(!files(&root.join("migrations"), &["sql"]).is_empty());
    }
}
