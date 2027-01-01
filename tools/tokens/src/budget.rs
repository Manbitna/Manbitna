//! `tokens budget`: the performance budgets of feature 009 (plan.md Performance Goals, research R8,
//! quickstart D13, task T081). The command fails when any figure is over budget.
//!
//! | Budget | Limit | What is measured |
//! |---|---|---|
//! | Product CSS | 35 KB gzip | `tokens.css` + `base.css` + `components.css` + `print.css`, each gzipped on its own and added up (the bytes a product page downloads) |
//! | Each font | 100 KB | the `.woff2` file in `static/fonts/` (already compressed, so raw size) |
//! | Icon sprite | 15 KB gzip | `static/icons.svg` |
//! | Page JS | 30 KB gzip | per `/design` page, the scripts that page references |
//! | Product page JS | 30 KB gzip | per product page that loads islands (`PRODUCT_PAGES`): the base layout's scripts, the app layout's and the page's own |
//! | Timetable grid island | 3.8 KB gzip | `static/js/timetable-grid.js` on its own (feature 003 research R10) |
//!
//! The `/design`-only stylesheets (`design*.css`) are reported but not budgeted: product pages
//! never load them. KB means 1024 bytes. Gzip uses level 6, the level a CDN typically serves, so
//! the figures are not flattered by the slowest setting.
//!
//! **Page JS is computed from the pages themselves, not from a manifest.** Every template under
//! `crates/app/templates/design/` that extends `layouts/base.html` is a page; its scripts are the
//! `<script src="/js/…">` tags in that template plus those of the base layout, and any inline
//! `<script>` body (speculation rules and other data blocks are not code and are skipped). A new
//! island is therefore counted the moment a page references it, with no list to forget to update.
//! htmx is not vendored yet; when it is, a page that loads it is charged for it automatically,
//! which is what the plan's "htmx plus small islands" budget means.

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::write::GzEncoder;

pub const KB: u64 = 1024;
// Raised 25 → 26 KB on 2026-12-20: the 038–040 foundation (needs-attention list, per-pupil audience) and 039's extra-session styles add ~1.9 KB gzip of new components with no duplicate left to trim.
// Raised 26 → 27 KB on 2026-12-22: 26 KB had 9 bytes of room left, and 033 phone web adds the School page, the Messages segments and the scanner destination, with no unused style to remove.
// Raised 27 → 30 KB on 2026-12-23: the 046 data view adds ~2.3 KB while the lists it replaces still use the old
// list styles. Lower it again when the last list is converted and those styles are deleted.
// Raised 30 → 35 KB on 2026-12-27 (owner decision): the 056 column picker did not fit.
pub const CSS_GZIP_MAX: u64 = 35 * KB;
pub const FONT_MAX: u64 = 100 * KB;
pub const SPRITE_GZIP_MAX: u64 = 15 * KB;
// Raised 30 → 31 KB on 2027-01-01: floating toast auto-dismiss and notice param stripping in ui.js (#196) pushed /teacher/sessions/{id}/register to 30.2 KB gzip.
pub const PAGE_JS_GZIP_MAX: u64 = 31 * KB;
/// The week-grid island of the timetable editor (feature 003 research R10).
/// What is left for it on the week page (066 research R7): 3.8 KB.
pub const GRID_ISLAND_GZIP_MAX: u64 = 38 * KB / 10;
pub const GRID_ISLAND: &str = "static/js/timetable-grid.js";
/// Feature 004 islands and service worker (plan.md Performance Goals, research R5, R13).
pub const REGISTER_ISLAND: &str = "static/js/register.js";
pub const REGISTER_ISLAND_GZIP_MAX: u64 = 6 * KB;
pub const SW_REGISTER: &str = "static/sw/register.js";
pub const SW_REGISTER_GZIP_MAX: u64 = 3 * KB;
pub const CONTACT_ISLAND: &str = "static/js/contact.js";
pub const CONTACT_ISLAND_GZIP_MAX: u64 = 512;
/// The week of a teacher's free times (feature 048).
pub const AVAILABILITY_ISLAND: &str = "static/js/availability.js";
pub const AVAILABILITY_ISLAND_GZIP_MAX: u64 = 4 * KB;

/// The stylesheets every product page loads (the base layout links them in this order).
pub const PRODUCT_CSS: [&str; 4] = [
    "static/css/tokens.css",
    "static/css/base.css",
    "static/css/components.css",
    "static/css/print.css",
];
pub const FONT_DIR: &str = "static/fonts";
pub const SPRITE: &str = "static/icons.svg";
pub const PAGES_DIR: &str = "crates/app/templates/design";
pub const BASE_LAYOUT: &str = "crates/app/templates/layouts/base.html";
/// The signed-in shell, which adds `ui.js` and `forms.js` to every product page.
pub const APP_LAYOUT: &str = "crates/app/templates/layouts/app.html";
/// Product pages that load an island of their own, measured like the `/design` pages (base layout,
/// app layout, the page's own scripts): feature 002's import pages carry `import.js`, 003's timetable editor `timetable-grid.js`.
/// The week where the timetable is changed (066): its install script is counted too (research R7).
const WEEK_PAGE: &str = "crates/app/templates/office/timetable_week.html";
pub const PRODUCT_PAGES: [(&str, &str); 13] = [
    ("/office/timetables (066)", WEEK_PAGE),
    // The data view (046): the same scripts on every list.
    ("/students (046)", "crates/app/templates/students/index.html"),
    ("/students/new", "crates/app/templates/students/new.html"),
    ("/office/staff/new", "crates/app/templates/office/staff_new.html"),
    ("/students/import", "crates/app/templates/students/import_index.html"),
    ("/students/import/{batchId}", "crates/app/templates/students/import_batch.html"),
    ("/office/timetables/{id} (prepared week)", "crates/app/templates/office/timetable_prepared.html"),
    ("/teacher/sessions/{id}/register (004)", "crates/app/templates/attendance/teacher/register.html"),
    ("/students/{id}/contact (004)", "crates/app/templates/attendance/office/call_sheet.html"),
    ("/inbox/drafts/{id}", "crates/app/templates/inbox/compose.html"),
    ("/director/", "crates/app/templates/homes/director.html"),
    ("/notifications", "crates/app/templates/notifications/index.html"),
    ("/notifications/preferences", "crates/app/templates/inbox/preferences.html"),
];

/// One measured figure against its limit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub group: &'static str,
    pub name: String,
    /// The measured size in bytes (gzip or raw, see `how`).
    pub bytes: u64,
    /// The budget in bytes, `None` for figures that are only reported.
    pub limit: Option<u64>,
    /// `gzip` or `raw`.
    pub how: &'static str,
    /// Extra words after the figure (the pieces it is made of).
    pub note: String,
}

impl Line {
    pub fn over(&self) -> bool {
        self.limit.is_some_and(|l| self.bytes > l)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub lines: Vec<Line>,
}

impl Report {
    pub fn failures(&self) -> Vec<&Line> {
        self.lines.iter().filter(|l| l.over()).collect()
    }

    pub fn render(&self) -> String {
        let mut out = String::new();
        let mut group = "";
        for l in &self.lines {
            if l.group != group {
                group = l.group;
                let _ = writeln!(out, "\n{group}");
            }
            let status = match l.limit {
                Some(_) if l.over() => "OVER ",
                Some(_) => "ok   ",
                None => "info ",
            };
            let limit = l.limit.map(|b| format!(" / {}", kb(b))).unwrap_or_default();
            let note = if l.note.is_empty() { String::new() } else { format!("  ({})", l.note) };
            let _ = writeln!(out, "  {status} {:<46} {:>9}{limit} {}{note}", l.name, kb(l.bytes), l.how);
        }
        out
    }
}

fn kb(bytes: u64) -> String {
    format!("{:.1} KB", bytes as f64 / KB as f64)
}

/// Size of `data` gzipped at level 6.
pub fn gzip_len(data: &[u8]) -> Result<u64, String> {
    let mut enc = GzEncoder::new(Vec::new(), Compression::new(6));
    enc.write_all(data).map_err(|e| e.to_string())?;
    let out = enc.finish().map_err(|e| e.to_string())?;
    Ok(out.len() as u64)
}

fn read(root: &Path, rel: &str) -> Result<Vec<u8>, String> {
    let p = root.join(rel);
    std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))
}

/// The scripts of one template: `src` URLs of `<script src="…">` tags and the bodies of inline
/// scripts that are code (not `type="speculationrules"`, `application/json`, `importmap`, …).
pub fn scripts_of(html: &str) -> (Vec<String>, Vec<String>) {
    let mut srcs = Vec::new();
    let mut inline = Vec::new();
    let mut rest = html;
    while let Some(i) = rest.find("<script") {
        let after = &rest[i + "<script".len()..];
        // `<scripts>` or similar is not a tag.
        if !after.starts_with(|c: char| c.is_whitespace() || c == '>') {
            rest = after;
            continue;
        }
        let Some(open_end) = after.find('>') else { break };
        let attrs = &after[..open_end];
        let body_start = &after[open_end + 1..];
        let (body, next) = match body_start.find("</script>") {
            Some(j) => (&body_start[..j], &body_start[j + "</script>".len()..]),
            None => (body_start, ""),
        };
        let ty = attr(attrs, "type");
        let is_code = matches!(ty.as_deref(), None | Some("") | Some("module") | Some("text/javascript") | Some("application/javascript"));
        if let Some(src) = attr(attrs, "src") {
            if is_code {
                srcs.push(src);
            }
        } else if is_code && !body.trim().is_empty() {
            inline.push(body.to_string());
        }
        rest = next;
    }
    (srcs, inline)
}

/// Value of `name="…"` (or `'…'`) in a tag's attribute text.
fn attr(attrs: &str, name: &str) -> Option<String> {
    let mut search = attrs;
    while let Some(i) = search.find(name) {
        let before_ok = search[..i].chars().last().is_none_or(|c| c.is_whitespace());
        let tail = &search[i + name.len()..];
        if before_ok && let Some(t) = tail.trim_start().strip_prefix('=') {
            let t = t.trim_start();
            let quote = t.chars().next()?;
            if quote == '"' || quote == '\'' {
                let end = t[1..].find(quote)?;
                return Some(t[1..1 + end].to_string());
            }
            let end = t.find(char::is_whitespace).unwrap_or(t.len());
            return Some(t[..end].to_string());
        }
        search = tail;
    }
    None
}

/// Every page template under `templates/design/` (recursively) that extends the base layout,
/// with the route it answers: `design/index.html` is `/design`, `design/x.html` is `/design/x`
/// and `design/components/x.html` is `/design/components/x`. Partials (`_name.html`) are skipped.
pub fn page_templates(root: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let base = root.join(PAGES_DIR);
    let mut out = Vec::new();
    let mut stack = vec![base.clone()];
    while let Some(dir) = stack.pop() {
        let entries = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for e in entries {
            let path = e.map_err(|e| e.to_string())?.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
            if !name.ends_with(".html") || name.starts_with('_') {
                continue;
            }
            let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            if !text.contains("{% extends \"layouts/base.html\" %}") {
                continue;
            }
            let rel = path.strip_prefix(&base).map_err(|e| e.to_string())?;
            let mut route = String::from("/design");
            let stem = rel.with_extension("");
            let parts: Vec<String> = stem.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
            if parts != ["index"] {
                for p in parts {
                    route.push('/');
                    route.push_str(&p);
                }
            }
            out.push((route, path));
        }
    }
    out.sort();
    Ok(out)
}

/// `/js/x.js` → `static/js/x.js`. Absolute URLs (a CDN) are not ours to measure and are refused,
/// because the budget could not see them.
fn script_path(src: &str) -> Result<String, String> {
    let clean = src.split(['?', '#']).next().unwrap_or(src);
    match clean.strip_prefix('/') {
        Some(rel) if !clean.starts_with("//") => Ok(format!("static/{rel}")),
        _ => Err(format!("script `{src}` is not a root-relative URL under static/, so its size cannot be budgeted")),
    }
}

/// Measures what is deployed: `tools/deploy/build-static.sh` stages the assets (it minifies the shared
/// scripts, feature 032) and they are measured there. Needs `npx`, or `ESBUILD_BIN` naming esbuild.
pub fn measure_shipped(root: &Path) -> Result<Report, String> {
    let staged = std::env::temp_dir().join(format!("manbitna-web-build-{}", std::process::id()));
    let status = std::process::Command::new(root.join("tools/deploy/build-static.sh"))
        .arg(&staged)
        .status()
        .map_err(|e| format!("tools/deploy/build-static.sh: {e}"))?;
    let report = if status.success() { measure(&staged) } else { Err(format!("tools/deploy/build-static.sh failed: {status}")) };
    let _ = std::fs::remove_dir_all(&staged); // does not follow the `crates` symlink
    report
}

/// Measures the files under `root` as they are and compares them with the budgets.
pub fn measure(root: &Path) -> Result<Report, String> {
    let mut lines = Vec::new();

    // CSS.
    let mut total = 0;
    let mut parts = Vec::new();
    for rel in PRODUCT_CSS {
        let g = gzip_len(&read(root, rel)?)?;
        total += g;
        parts.push(format!("{} {}", rel.rsplit('/').next().unwrap_or(rel), kb(g)));
    }
    lines.push(Line {
        group: "CSS (every product page)",
        name: "tokens + base + components + print".into(),
        bytes: total,
        limit: Some(CSS_GZIP_MAX),
        how: "gzip",
        note: parts.join(", "),
    });
    let mut dev_css: Vec<String> = std::fs::read_dir(root.join("static/css"))
        .map_err(|e| format!("static/css: {e}"))?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("design") && n.ends_with(".css"))
        .collect();
    dev_css.sort();
    for n in dev_css {
        lines.push(Line {
            group: "CSS (every product page)",
            name: format!("{n} (/design only, not budgeted)"),
            bytes: gzip_len(&read(root, &format!("static/css/{n}"))?)?,
            limit: None,
            how: "gzip",
            note: String::new(),
        });
    }

    // Fonts.
    let mut fonts: Vec<String> = std::fs::read_dir(root.join(FONT_DIR))
        .map_err(|e| format!("{FONT_DIR}: {e}"))?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".woff2"))
        .collect();
    fonts.sort();
    for n in fonts {
        let bytes = read(root, &format!("{FONT_DIR}/{n}"))?.len() as u64;
        lines.push(Line { group: "Fonts", name: n, bytes, limit: Some(FONT_MAX), how: "raw", note: String::new() });
    }

    // Sprite.
    let sprite = read(root, SPRITE)?;
    lines.push(Line {
        group: "Icon sprite",
        name: SPRITE.into(),
        bytes: gzip_len(&sprite)?,
        limit: Some(SPRITE_GZIP_MAX),
        how: "gzip",
        note: format!("{} raw", kb(sprite.len() as u64)),
    });

    // Page JS.
    let base_html = read(root, BASE_LAYOUT).map(|b| String::from_utf8_lossy(&b).into_owned())?;
    let (base_srcs, base_inline) = scripts_of(&base_html);
    for (route, path) in page_templates(root)? {
        let html = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let (mut srcs, mut inline) = scripts_of(&html);
        srcs.splice(0..0, base_srcs.clone());
        inline.splice(0..0, base_inline.clone());
        let mut bytes = 0;
        let mut names = Vec::new();
        for src in &srcs {
            let rel = script_path(src)?;
            let g = gzip_len(&read(root, &rel)?)?;
            bytes += g;
            names.push(format!("{} {}", rel.rsplit('/').next().unwrap_or(&rel), kb(g)));
        }
        for body in &inline {
            let g = gzip_len(body.as_bytes())?;
            bytes += g;
            names.push(format!("inline {}", kb(g)));
        }
        lines.push(Line {
            group: "Page JS (scripts each /design page references)",
            name: route,
            bytes,
            limit: Some(PAGE_JS_GZIP_MAX),
            how: "gzip",
            note: if names.is_empty() { "no script".into() } else { names.join(", ") },
        });
    }
    let app_html = read(root, APP_LAYOUT).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let task_layout = std::fs::read_to_string(root.join("crates/app/templates/layouts/task.html")).unwrap_or_default();
    for (route, rel) in PRODUCT_PAGES.into_iter().filter(|_| root.join(APP_LAYOUT).exists()) {
        let html = read(root, rel).map(|b| String::from_utf8_lossy(&b).into_owned())?;
        let inherits_task = html.contains(r#"{% extends "layouts/task.html" %}"#);
        let push_block = "{% block web_push_head %}";
        let omits_offer = html.contains(push_block) || (inherits_task && task_layout.contains(push_block));
        let inherited = if omits_offer {
            if let Some((before, after)) = app_html.split_once(push_block) {
                let (_, after) = after.split_once("{% endblock %}").ok_or("unclosed web_push_head block")?;
                format!("{before}{after}")
            } else {
                app_html.clone()
            }
        } else {
            app_html.clone()
        };
        let (app_srcs, app_inline) = scripts_of(&inherited);
        let (mut srcs, mut inline) = scripts_of(&html);
        // `nav::tabs` writes its own script tag, out of sight of the scan (046).
        if html.contains("nav::tabs(") {
            srcs.push("/js/tabs.js".into());
        }
        // So does the install offer of a school's own address.
        if rel == WEEK_PAGE {
            srcs.push("/js/install.js".into());
        }
        srcs.splice(0..0, base_srcs.iter().chain(&app_srcs).cloned());
        inline.splice(0..0, base_inline.iter().chain(&app_inline).cloned());
        let mut bytes = 0;
        let mut names = Vec::new();
        for src in &srcs {
            let rel = script_path(src)?;
            let g = gzip_len(&read(root, &rel)?)?;
            bytes += g;
            names.push(format!("{} {}", rel.rsplit('/').next().unwrap_or(&rel), kb(g)));
        }
        for body in &inline {
            let g = gzip_len(body.as_bytes())?;
            bytes += g;
            names.push(format!("inline {}", kb(g)));
        }
        lines.push(Line {
            group: "Page JS (product pages with an island)",
            name: route.to_string(),
            bytes,
            limit: Some(PAGE_JS_GZIP_MAX),
            how: "gzip",
            note: names.join(", "),
        });
    }
    lines.push(Line {
        group: "Page JS (product pages with an island)",
        name: format!("{GRID_ISLAND} (the island alone)"),
        bytes: gzip_len(&read(root, GRID_ISLAND)?)?,
        limit: Some(GRID_ISLAND_GZIP_MAX),
        how: "gzip",
        note: String::new(),
    });
    for (rel, limit, label) in [
        (REGISTER_ISLAND, REGISTER_ISLAND_GZIP_MAX, "004 register island"),
        (SW_REGISTER, SW_REGISTER_GZIP_MAX, "004 service worker"),
        (CONTACT_ISLAND, CONTACT_ISLAND_GZIP_MAX, "004 contact beacon"),
        (AVAILABILITY_ISLAND, AVAILABILITY_ISLAND_GZIP_MAX, "048 week of free times"),
    ] {
        if root.join(rel).exists() {
            lines.push(Line {
                group: "Page JS (product pages with an island)",
                name: format!("{rel} ({label})"),
                bytes: gzip_len(&read(root, rel)?)?,
                limit: Some(limit),
                how: "gzip",
                note: String::new(),
            });
        }
    }
    Ok(Report { lines })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_external_and_inline_code_but_not_data_blocks() {
        let html = r#"<head>
<script src="/js/ui.js" defer></script><script src='/js/toast.js'></script>
<script type="speculationrules" nonce="x">{"prefetch":[]}</script>
<script type="application/json">{"a":1}</script>
<script>console.log(1)</script>
<script nonce="n" src="/js/forms.js?v=2"></script>
</head>"#;
        let (srcs, inline) = scripts_of(html);
        assert_eq!(srcs, ["/js/ui.js", "/js/toast.js", "/js/forms.js?v=2"]);
        assert_eq!(inline, ["console.log(1)"]);
    }

    #[test]
    fn script_urls_must_be_ours() {
        assert_eq!(script_path("/js/ui.js?v=2").unwrap(), "static/js/ui.js");
        assert!(script_path("https://cdn.example/htmx.js").is_err());
        assert!(script_path("//cdn.example/htmx.js").is_err());
    }

    #[test]
    fn gzip_shrinks_repetitive_text() {
        let text = "a { color: red; }\n".repeat(500);
        let g = gzip_len(text.as_bytes()).unwrap();
        assert!(g < 200, "{g}");
    }
}
