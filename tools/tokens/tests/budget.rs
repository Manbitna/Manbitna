//! T081: the budget report (research R8, quickstart D13). Fixture trees are built in a temporary
//! directory; the last test measures the real repository's deployed assets and must be within budget.

use std::path::{Path, PathBuf};

use tokens::budget::{self, KB};

/// A minimal tree: the four product stylesheets, one font, the sprite, the base layout and two
/// pages (one with a script, one without).
fn tree(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("mb-budget-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for dir in [
        "static/css",
        "static/fonts",
        "static/js",
        "crates/app/templates/design/components",
        "crates/app/templates/layouts",
        "crates/app/templates/office",
    ] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    for css in budget::PRODUCT_CSS {
        write(&root, css, ".a { color: var(--mb-fg); }\n");
    }
    write(&root, "static/fonts/f.woff2", "x");
    write(&root, "static/icons.svg", "<svg></svg>");
    write(
        &root,
        budget::BASE_LAYOUT,
        "<head><script type=\"speculationrules\">{}</script></head>{% block content %}{% endblock %}",
    );
    write(
        &root,
        "crates/app/templates/design/index.html",
        "{% extends \"layouts/base.html\" %}{% block head %}{% endblock %}",
    );
    write(
        &root,
        "crates/app/templates/design/components/date.html",
        "{% extends \"layouts/base.html\" %}{% block head %}<script src=\"/js/big.js\" defer></script>{% endblock %}",
    );
    write(&root, "crates/app/templates/design/_chrome.html", "<script src=\"/js/never.js\"></script>");
    write(&root, "static/js/big.js", "var a = 1;\n");
    // The product pages that load an island (feature 003): the app layout, the editor and its island.
    write(&root, budget::APP_LAYOUT, "{% extends \"layouts/base.html\" %}{% block head %}<script src=\"/js/ui.js\" defer></script>{% endblock %}");
    // Every product page with an island: the timetable editor loads its grid, the others no script of
    // their own (their real islands are measured in the repository's own tree).
    for (_, page) in budget::PRODUCT_PAGES {
        let island = if page.ends_with("timetable_prepared.html") { "<script src=\"/js/timetable-grid.js\" defer></script>" } else { "" };
        write(&root, page, &format!("{{% extends \"layouts/app.html\" %}}{{% block page_head %}}{island}{{% endblock %}}"));
    }
    write(&root, "static/js/ui.js", "var u = 1;\n");
    write(&root, "static/js/install.js", "var i = 1;\n");
    write(&root, budget::GRID_ISLAND, "var g = 1;\n");
    root
}

fn write(root: &Path, rel: &str, text: &str) {
    std::fs::create_dir_all(root.join(rel).parent().unwrap()).unwrap();
    std::fs::write(root.join(rel), text).unwrap();
}

/// Text gzip can hardly shrink: a deterministic pseudo-random stream of printable ASCII (about
/// 6.6 bits of entropy per byte, so it gzips to roughly 83% of its size).
fn incompressible(bytes: usize) -> String {
    let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut s = String::with_capacity(bytes);
    for _ in 0..bytes {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        s.push((0x21 + (x >> 32) % 94) as u8 as char);
    }
    s
}

#[test]
fn a_small_tree_is_within_every_budget() {
    let root = tree("ok");
    let report = budget::measure(&root).unwrap();
    assert!(report.failures().is_empty(), "{}", report.render());
    // Pages are discovered from the templates: index and components/date, not the partial.
    let pages: Vec<&str> = report.lines.iter().filter(|l| l.group.starts_with("Page JS (scripts")).map(|l| l.name.as_str()).collect();
    assert_eq!(pages, ["/design", "/design/components/date"]);
    // The product pages that load an island are measured too, with the app layout's scripts, and the island alone.
    let product: Vec<&str> = report.lines.iter().filter(|l| l.group.starts_with("Page JS (product")).map(|l| l.name.as_str()).collect();
    assert_eq!(product.len(), budget::PRODUCT_PAGES.len() + 1, "{product:?}");
    let editor = report.lines.iter().find(|l| l.name.contains("(prepared week)")).unwrap();
    assert!(editor.note.contains("ui.js") && editor.note.contains("timetable-grid.js"), "{}", editor.note);
    let date = report.lines.iter().find(|l| l.name == "/design/components/date").unwrap();
    assert!(date.bytes > 0 && date.note.contains("big.js"));
    let index = report.lines.iter().find(|l| l.name == "/design").unwrap();
    assert_eq!(index.bytes, 0, "a page without script costs nothing, and a partial's script is not charged");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn css_over_35_kb_gzip_fails() {
    let root = tree("css");
    write(&root, "static/css/components.css", &incompressible(48 * KB as usize));
    let report = budget::measure(&root).unwrap();
    let failures: Vec<&str> = report.failures().iter().map(|l| l.group).collect();
    assert_eq!(failures, ["CSS (every product page)"], "{}", report.render());
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_font_over_100_kb_fails() {
    let root = tree("font");
    write(&root, "static/fonts/f.woff2", &incompressible(101 * KB as usize));
    let report = budget::measure(&root).unwrap();
    let failures: Vec<&str> = report.failures().iter().map(|l| l.group).collect();
    assert_eq!(failures, ["Fonts"], "{}", report.render());
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_sprite_over_15_kb_gzip_fails() {
    let root = tree("sprite");
    write(&root, "static/icons.svg", &incompressible(24 * KB as usize));
    let report = budget::measure(&root).unwrap();
    let failures: Vec<&str> = report.failures().iter().map(|l| l.group).collect();
    assert_eq!(failures, ["Icon sprite"], "{}", report.render());
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_page_whose_scripts_add_up_over_30_kb_fails_and_only_that_page() {
    let root = tree("js");
    write(&root, "static/js/big.js", &incompressible(44 * KB as usize));
    let report = budget::measure(&root).unwrap();
    let failures: Vec<&str> = report.failures().iter().map(|l| l.name.as_str()).collect();
    assert_eq!(failures, ["/design/components/date"], "{}", report.render());
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_script_loaded_from_another_host_is_refused() {
    let root = tree("cdn");
    write(
        &root,
        "crates/app/templates/design/components/date.html",
        "{% extends \"layouts/base.html\" %}<script src=\"https://cdn.example/htmx.js\"></script>",
    );
    let err = budget::measure(&root).unwrap_err();
    assert!(err.contains("cannot be budgeted"), "{err}");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn the_repository_is_within_every_budget() {
    let root = tokens::find_root(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    let report = budget::measure_shipped(&root).unwrap();
    assert!(report.failures().is_empty(), "{}", report.render());
}
