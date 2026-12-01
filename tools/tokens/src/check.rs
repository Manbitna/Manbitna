//! `tokens check` (feature 009 T015): contrast rules, catalog stability, typeface coverage,
//! icon files. Thresholds are the WCAG 2.2 gates of research R2 and are never loosened here.

use crate::colour::{contrast_hex, parse_hex};
use crate::derive::{self, resolve, resolve_ink};
use crate::model::{Catalog, Mode, Palette, PaletteStatus, Tokens};
use std::path::Path;

/// Text on a fill, secondary text, `main_text`.
pub const TEXT_MIN: f64 = 4.5;
/// Control boundaries, inactive icons, small marks (non-text contrast).
pub const UI_MIN: f64 = 3.0;

/// One finding. `ratio`/`min` are set for contrast rules.
#[derive(Clone, Debug)]
pub struct Line {
    pub name: String,
    pub ratio: Option<f64>,
    pub min: Option<f64>,
    pub ok: bool,
    pub note: String,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub lines: Vec<Line>,
}

impl Report {
    pub fn failures(&self) -> Vec<&Line> {
        self.lines.iter().filter(|l| !l.ok).collect()
    }
    pub fn ok(&self) -> bool {
        self.lines.iter().all(|l| l.ok)
    }
    pub fn extend(&mut self, other: Report) {
        self.lines.extend(other.lines);
    }
    /// A rule that is a plain yes/no.
    pub fn flag(&mut self, name: impl Into<String>, ok: bool, note: impl Into<String>) {
        self.lines.push(Line { name: name.into(), ratio: None, min: None, ok, note: note.into() });
    }
    /// A contrast rule: `fg` on `bg` must reach `min`.
    pub fn contrast(&mut self, name: impl Into<String>, fg: &str, bg: &str, min: f64) {
        let name = name.into();
        match contrast_hex(fg, bg) {
            Some(r) => self.lines.push(Line { name, ratio: Some(r), min: Some(min), ok: r >= min, note: format!("{fg} on {bg}") }),
            None => self.lines.push(Line { name, ratio: None, min: Some(min), ok: false, note: format!("malformed colour: {fg} / {bg}") }),
        }
    }
    /// Human-readable listing; failures are marked `FAIL`.
    pub fn render(&self) -> String {
        let mut s = String::new();
        for l in &self.lines {
            let status = if l.ok { "ok  " } else { "FAIL" };
            match (l.ratio, l.min) {
                (Some(r), Some(m)) => s.push_str(&format!("{status} {:<46} {r:>6.2}:1 (min {m:.1})  {}\n", l.name, l.note)),
                _ => s.push_str(&format!("{status} {:<46} {}\n", l.name, l.note)),
            }
        }
        s
    }
}

fn pages(tokens: &Tokens) -> Result<(String, String), String> {
    let bg = tokens.colour("bg")?;
    Ok((bg.light.clone(), bg.dark.clone()))
}

/// Palette rules in both modes (data-model.md Palette; research R2).
pub fn check_palette(p: &Palette, tokens: &Tokens) -> Result<Report, String> {
    let mut r = Report::default();
    let res = resolve(p, tokens)?;
    for m in Mode::BOTH {
        let c = p.mode(m);
        let page = tokens.colour("bg")?.get(m).to_string();
        let on_main = tokens.colour("on_main")?.get(m).to_string();
        let tag = format!("{} {}", p.id, m.name());
        r.contrast(format!("{tag}: on_main on main"), &on_main, &c.main, TEXT_MIN);
        if m == Mode::Dark {
            r.contrast(format!("{tag}: main on page"), &c.main, &page, UI_MIN);
            r.contrast(format!("{tag}: second on page"), &c.second, &page, UI_MIN);
        }
        r.contrast(format!("{tag}: second_ui on page"), &c.second_ui, &page, UI_MIN);
        let roles = if m == Mode::Light { &res.light } else { &res.dark };
        r.contrast(format!("{tag}: main_text on page"), &roles.main_text, &page, TEXT_MIN);
        for s in ["surface", "raised"] {
            let bg = tokens.colour(s)?.get(m).to_string();
            r.contrast(format!("{tag}: main_text on {s}"), &roles.main_text, &bg, TEXT_MIN);
        }
    }
    Ok(r)
}

/// For offered palettes the stored derived values must equal what `derive` computes.
pub fn check_derived_current(p: &Palette, tokens: &Tokens) -> Result<Report, String> {
    let mut r = Report::default();
    if p.status != PaletteStatus::Offered {
        return Ok(r);
    }
    let (pl, pd) = pages(tokens)?;
    let page_l = parse_hex(&pl).ok_or("colour.bg light malformed")?;
    let page_d = parse_hex(&pd).ok_or("colour.bg dark malformed")?;
    let [su, dm, ds, dsu] = derive::derived_values(&p.light.main, &p.light.second, page_l, page_d)?;
    let stale: Vec<&str> = [
        (p.light.second_ui != su, "light.second_ui"),
        (p.dark.main != dm, "dark.main"),
        (p.dark.second != ds, "dark.second"),
        (p.dark.second_ui != dsu, "dark.second_ui"),
    ]
    .iter()
    .filter(|(stale, _)| *stale)
    .map(|(_, n)| *n)
    .collect();
    r.flag(
        format!("{}: derived values current", p.id),
        stale.is_empty(),
        if stale.is_empty() { "matches `tokens derive`".to_string() } else { format!("stale: {} (run `tokens derive`)", stale.join(", ")) },
    );
    Ok(r)
}

/// Ids are unique and the default typeface exists.
pub fn check_catalog_shape(cat: &Catalog) -> Report {
    let mut r = Report::default();
    let mut seen = std::collections::BTreeSet::new();
    let dups: Vec<&str> = cat.palettes.iter().filter(|p| !seen.insert(p.id.as_str())).map(|p| p.id.as_str()).collect();
    r.flag("palette ids unique", dups.is_empty(), if dups.is_empty() { "ok".to_string() } else { format!("duplicate: {}", dups.join(", ")) });
    r.flag(
        "default typeface exists",
        cat.typefaces.iter().any(|t| t.id == cat.default_typeface),
        format!("default_typeface = {}", cat.default_typeface),
    );
    r.flag("at least one palette is offered", cat.palettes.iter().any(|p| p.status == PaletteStatus::Offered), "");
    r
}

/// Catalog stability against the previous catalog (data-model.md `Palette.id`, `Palette.status`):
/// an id once published never disappears, and a retired palette keeps its colour values.
pub fn check_stability(prev: &Catalog, cur: &Catalog) -> Report {
    let mut r = Report::default();
    for old in &prev.palettes {
        match cur.palette(&old.id) {
            None => r.flag(format!("{}: still in the catalog", old.id), false, "removed; retire it instead (status: retired)"),
            Some(new) => {
                r.flag(format!("{}: still in the catalog", old.id), true, "present");
                if new.status == PaletteStatus::Retired {
                    let same = new.light == old.light && new.dark == old.dark;
                    r.flag(
                        format!("{}: retired keeps its colours", old.id),
                        same,
                        if same { "unchanged".to_string() } else { "colour values changed while retired".to_string() },
                    );
                }
            }
        }
    }
    for old in &prev.typefaces {
        r.flag(format!("typeface {}: still in the catalog", old.id), cur.typefaces.iter().any(|t| t.id == old.id), "");
    }
    r
}

/// Neutral and status contrast figures (data-model.md).
pub fn check_neutrals_and_status(tokens: &Tokens) -> Result<Report, String> {
    let mut r = Report::default();
    for m in Mode::BOTH {
        let c = |n: &str| -> Result<String, String> { Ok(tokens.colour(n)?.get(m).to_string()) };
        let (bg, surface, raised) = (c("bg")?, c("surface")?, c("raised")?);
        let t = m.name();
        for (panel, name) in [(&bg, "page"), (&surface, "surface"), (&raised, "raised")] {
            r.contrast(format!("{t}: fg on {name}"), &c("fg")?, panel, TEXT_MIN);
            r.contrast(format!("{t}: fg2 on {name}"), &c("fg2")?, panel, TEXT_MIN);
        }
        r.contrast(format!("{t}: stone on page"), &c("stone")?, &bg, UI_MIN);
        r.contrast(format!("{t}: focus on page"), &c("focus")?, &bg, UI_MIN);
        r.contrast(format!("{t}: ink on page"), &c("ink")?, &bg, TEXT_MIN);
        // Ink palette (outside a school): on_main is the page colour, on top of the ink fill.
        r.contrast(format!("{t}: ink palette, on_main on main"), &bg, &c("ink")?, TEXT_MIN);
        for name in ["present", "absent", "late", "excused"] {
            let fill = tokens.status_colour(name)?.get(m).to_string();
            r.contrast(format!("{t}: on_status on {name}"), &c("on_status")?, &fill, TEXT_MIN);
            r.contrast(format!("{t}: {name} on page"), &fill, &bg, TEXT_MIN);
        }
        let unmarked = tokens.status_colour("unmarked")?.get(m).to_string();
        r.contrast(format!("{t}: unmarked boundary on page"), &unmarked, &bg, UI_MIN);
    }
    // The ink palette resolves through the same roles as a school palette.
    let ink = resolve_ink(tokens)?;
    for (m, roles) in [(Mode::Light, &ink.light), (Mode::Dark, &ink.dark)] {
        let page = tokens.colour("bg")?.get(m).to_string();
        r.contrast(format!("{}: ink main_text on page", m.name()), &roles.main_text, &page, TEXT_MIN);
        for s in ["surface", "raised"] {
            let bg = tokens.colour(s)?.get(m).to_string();
            r.contrast(format!("{}: ink main_text on {s}", m.name()), &roles.main_text, &bg, TEXT_MIN);
        }
        r.contrast(format!("{}: ink second_ui on page", m.name()), &roles.second_ui, &page, UI_MIN);
    }
    Ok(r)
}

/// Typeface coverage: parses each present Android `.ttf` and checks the sample string set.
/// Missing font files and the `.woff2` subsets are reported as skipped (not failures); fonts are
/// built by `tools/fonts/subset.sh` (T021).
pub fn check_typefaces(cat: &Catalog, root: &Path) -> Report {
    let mut r = Report::default();
    for t in &cat.typefaces {
        let path = root.join(&t.android_file);
        match std::fs::read(&path) {
            Err(_) => r.flag(format!("typeface {}: coverage", t.id), true, format!("skipped, {} not built yet", t.android_file)),
            Ok(bytes) => match crate::font::missing_chars(&bytes) {
                Err(e) => r.flag(format!("typeface {}: coverage", t.id), false, format!("{}: {e}", t.android_file)),
                Ok(missing) if missing.is_empty() => r.flag(format!("typeface {}: coverage", t.id), true, "all sample characters mapped"),
                Ok(missing) => {
                    let list: String = missing.iter().take(20).map(|c| format!("U+{:04X}", *c as u32)).collect::<Vec<_>>().join(" ");
                    r.flag(format!("typeface {}: coverage", t.id), false, format!("missing {} characters: {list}", missing.len()))
                }
            },
        }
    }
    r
}

/// Every listed icon has a parseable `design/icons/<name>.svg`, and no stray SVG sits unlisted.
pub fn check_icons(tokens: &Tokens, root: &Path) -> Report {
    let mut r = Report::default();
    let dir = root.join("design/icons");
    let mut bad = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for i in &tokens.icons {
        if !seen.insert(i.name.as_str()) {
            bad.push(format!("{} listed twice", i.name));
            continue;
        }
        match std::fs::read_to_string(dir.join(format!("{}.svg", i.name))) {
            Err(_) => bad.push(format!("{}: design/icons/{}.svg missing", i.name, i.name)),
            Ok(text) => {
                if let Err(e) = crate::gen_icons::parse_svg(&text) {
                    bad.push(format!("{}: {e}", i.name));
                }
            }
        }
    }
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if let Some(stem) = name.strip_suffix(".svg")
                && !seen.contains(stem)
            {
                bad.push(format!("{name}: not listed in tokens.json icons[]"));
            }
        }
    }
    r.flag(format!("icons ({}) present and parseable", tokens.icons.len()), bad.is_empty(), bad.join("; "));
    r
}

/// Everything `tokens check` runs.
pub fn check_all(cat: &Catalog, tokens: &Tokens, previous: Option<&Catalog>, root: &Path) -> Result<Report, String> {
    let mut r = check_catalog_shape(cat);
    for p in &cat.palettes {
        r.extend(check_palette(p, tokens)?);
        r.extend(check_derived_current(p, tokens)?);
    }
    r.extend(check_neutrals_and_status(tokens)?);
    r.extend(check_typefaces(cat, root));
    r.extend(check_icons(tokens, root));
    if let Some(prev) = previous {
        r.extend(check_stability(prev, cat));
    }
    Ok(r)
}
