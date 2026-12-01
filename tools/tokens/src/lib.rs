//! `tokens`: the design token generator and checker (feature 009, research R1/R2).
//!
//! - `check`: schema, contrast rules, catalog stability, typeface coverage
//! - `derive`: writes derived palette values into `design/catalog.json`
//! - `build`: writes the CSS, Rust, Kotlin and icon outputs
//! - `verify`: fails when a generated file differs from a fresh build (CI)
//! - `budget`: fails when CSS, a font, the icon sprite or a page's JavaScript is over budget

pub mod budget;
pub mod check;
pub mod colour;
pub mod derive;
pub mod font;
pub mod gen_components_css;
pub mod gen_css;
pub mod gen_icons;
pub mod gen_kotlin;
pub mod gen_rust;
pub mod model;
pub mod outputs;
pub mod parity;
pub mod schema;

use std::path::{Path, PathBuf};

pub const CATALOG_PATH: &str = "design/catalog.json";
pub const TOKENS_PATH: &str = "design/tokens.json";

/// Finds the repository root: the nearest ancestor of `start` holding `design/tokens.json`.
pub fn find_root(start: &Path) -> Result<PathBuf, String> {
    let mut dir = start.to_path_buf();
    loop {
        if dir.join(TOKENS_PATH).is_file() {
            return Ok(dir);
        }
        if !dir.pop() {
            return Err(format!("no {TOKENS_PATH} above {}; run from the repository or pass --root", start.display()));
        }
    }
}

pub fn load(root: &Path) -> Result<(model::Catalog, model::Tokens), String> {
    Ok((schema::load_catalog(&root.join(CATALOG_PATH))?, schema::load_tokens(&root.join(TOKENS_PATH))?))
}

/// `tokens derive`: rewrites `design/catalog.json`. Returns the changed fields.
pub fn run_derive(root: &Path) -> Result<Vec<String>, String> {
    let (mut cat, tokens) = load(root)?;
    let changes = derive::derive_catalog(&mut cat, &tokens)?;
    let path = root.join(CATALOG_PATH);
    let text = derive::catalog_to_json(&cat);
    if std::fs::read_to_string(&path).map(|old| old != text).unwrap_or(true) {
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(changes)
}

/// `tokens build`: writes every generated file. Returns the relative paths written.
pub fn run_build(root: &Path) -> Result<Vec<String>, String> {
    let (cat, tokens) = load(root)?;
    let outputs = outputs::generate_all(root, &cat, &tokens)?;
    let mut written = Vec::new();
    for (rel, content) in &outputs {
        let path = root.join(rel);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        if std::fs::read_to_string(&path).map(|old| old != *content).unwrap_or(true) {
            std::fs::write(&path, content).map_err(|e| format!("{}: {e}", path.display()))?;
            written.push(rel.clone());
        }
    }
    // Remove stale generated drawables of icons that left tokens.json.
    for rel in stale_drawables(root, &outputs) {
        std::fs::remove_file(root.join(&rel)).map_err(|e| format!("{rel}: {e}"))?;
        written.push(format!("{rel} (removed)"));
    }
    Ok(written)
}

/// Generated drawables on disk that no icon in `tokens.json` produces. Only files carrying the
/// generated header are considered, so hand-written `ic_*` drawables (launcher icons) are safe.
pub fn stale_drawables(root: &Path, outputs: &[(String, String)]) -> Vec<String> {
    let dir = root.join(gen_icons::DRAWABLE_DIR);
    let expected: std::collections::BTreeSet<&str> = outputs.iter().map(|(p, _)| p.as_str()).collect();
    let mut stale = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let rel = format!("{}/{name}", gen_icons::DRAWABLE_DIR);
            if name.starts_with("ic_") && name.ends_with(".xml") && !expected.contains(rel.as_str()) {
                let generated = std::fs::read_to_string(e.path()).map(|t| t.contains(gen_icons::GENERATED_HEADER)).unwrap_or(false);
                if generated {
                    stale.push(rel);
                }
            }
        }
    }
    stale.sort();
    stale
}

/// `tokens verify`: every generated file equals a fresh build. Returns the problems found.
pub fn run_verify(root: &Path) -> Result<Vec<String>, String> {
    let (cat, tokens) = load(root)?;
    let outputs = outputs::generate_all(root, &cat, &tokens)?;
    let mut problems = Vec::new();
    for (rel, content) in &outputs {
        match std::fs::read_to_string(root.join(rel)) {
            Err(_) => problems.push(format!("{rel}: missing (run `tokens build`)")),
            Ok(old) if old != *content => problems.push(format!("{rel}: differs from a fresh build (run `tokens build`)")),
            Ok(_) => {}
        }
    }
    for rel in stale_drawables(root, &outputs) {
        problems.push(format!("{rel}: stale generated file (run `tokens build`)"));
    }
    Ok(problems)
}
