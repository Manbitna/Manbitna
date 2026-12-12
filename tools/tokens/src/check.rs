//! `tokens check` (feature 009 T015): contrast rules, catalog stability, typeface coverage,
//! icon files. Thresholds are the WCAG 2.2 gates of research R2 and are never loosened here.

use crate::colour::{contrast_hex, mix_hex};
use crate::derive::{self, resolve, resolve_ink};
use crate::model::{Catalog, Mode, Palette, PaletteStatus, RETIRED_TYPEFACES, StyleStatus, Tokens};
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

/// Palette rules for every style and mode (012 FR-010: palette x style x mode).
pub fn check_palette(p: &Palette, cat: &Catalog, tokens: &Tokens) -> Result<Report, String> {
    let mut r = Report::default();
    let res = resolve(p, cat, tokens)?;
    for m in Mode::BOTH {
        let c = p.mode(m);
        let on_main = tokens.colour("on_main")?.get(m).to_string();
        let tag = format!("{} {}", p.id, m.name());
        r.contrast(format!("{tag}: on_main on main"), &on_main, &c.main, TEXT_MIN);
        // 012 home band: the sand button's text, and the date line (30% second in on_main, home.css).
        r.contrast(format!("{tag}: ink on second"), &tokens.colour("ink")?.light, &c.second, TEXT_MIN);
        let date = mix_hex(&c.second, &on_main, 0.30).ok_or_else(|| format!("{tag}: malformed colour"))?;
        r.contrast(format!("{tag}: band date on main"), &date, &c.main, TEXT_MIN);
        let roles = if m == Mode::Light { &res.light } else { &res.dark };
        for st in &cat.styles {
            let n = st.neutrals(m);
            let tag = format!("{tag} {}", st.id);
            if m == Mode::Dark {
                r.contrast(format!("{tag}: main on page"), &c.main, &n.bg, UI_MIN);
                r.contrast(format!("{tag}: second on page"), &c.second, &n.bg, UI_MIN);
            }
            r.contrast(format!("{tag}: second_ui on page"), &c.second_ui, &n.bg, UI_MIN);
            for s in ["bg", "surface", "raised", "sunken", "rail"] {
                let name = if s == "bg" { "page" } else { s };
                r.contrast(format!("{tag}: main_text on {name}"), &roles.main_text, n.get(s).unwrap_or_default(), TEXT_MIN);
            }
        }
    }
    Ok(r)
}

/// For offered palettes the stored derived values must equal what `derive` computes.
pub fn check_derived_current(p: &Palette, cat: &Catalog) -> Result<Report, String> {
    let mut r = Report::default();
    if p.status != PaletteStatus::Offered {
        return Ok(r);
    }
    let pages_l = derive::pages(cat, Mode::Light)?;
    let pages_d = derive::pages(cat, Mode::Dark)?;
    let [su, dm, ds, dsu] = derive::derived_values(&p.light.main, &p.light.second, &pages_l, &pages_d)?;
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

/// Ids are unique, the default style exists and is offered, styles name catalog typefaces.
pub fn check_catalog_shape(cat: &Catalog) -> Report {
    let mut r = Report::default();
    let mut seen = std::collections::BTreeSet::new();
    let dups: Vec<&str> = cat.palettes.iter().filter(|p| !seen.insert(p.id.as_str())).map(|p| p.id.as_str()).collect();
    r.flag("palette ids unique", dups.is_empty(), if dups.is_empty() { "ok".to_string() } else { format!("duplicate: {}", dups.join(", ")) });
    let mut seen = std::collections::BTreeSet::new();
    let dups: Vec<&str> = cat.styles.iter().filter(|s| !seen.insert(s.id.as_str())).map(|s| s.id.as_str()).collect();
    r.flag("style ids unique", dups.is_empty(), if dups.is_empty() { "ok".to_string() } else { format!("duplicate: {}", dups.join(", ")) });
    let mut seen = std::collections::BTreeSet::new();
    let dups: Vec<&str> = cat.typefaces.iter().filter(|t| !seen.insert(t.id.as_str())).map(|t| t.id.as_str()).collect();
    r.flag("typeface ids unique", dups.is_empty(), if dups.is_empty() { "ok".to_string() } else { format!("duplicate: {}", dups.join(", ")) });
    r.flag(
        "default style exists and is offered",
        cat.style(&cat.default_style).is_some_and(|s| s.status == StyleStatus::Offered),
        format!("default_style = {}", cat.default_style),
    );
    for st in &cat.styles {
        let missing: Vec<&str> = [st.fonts.heading.as_str(), st.fonts.ui.as_str()].into_iter().filter(|id| cat.typeface(id).is_none()).collect();
        r.flag(
            format!("style {}: fonts are catalog typefaces", st.id),
            missing.is_empty(),
            if missing.is_empty() { "ok".to_string() } else { format!("unknown: {}", missing.join(", ")) },
        );
    }
    r.flag("at least one palette is offered", cat.palettes.iter().any(|p| p.status == PaletteStatus::Offered), "");
    r
}

/// Catalog stability against the previous catalog (data-model.md `Palette.id`, `Palette.status`,
/// `Style.id`): an id once published never disappears, and a retired palette keeps its colour
/// values. Typefaces may leave only when listed in [`RETIRED_TYPEFACES`] (012 research R2).
pub fn check_stability(prev: &PreviousCatalog, cur: &Catalog) -> Report {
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
    for old in &prev.styles {
        r.flag(format!("style {}: still in the catalog", old.id), cur.style(&old.id).is_some(), "");
    }
    for old in &prev.typefaces {
        let present = cur.typefaces.iter().any(|t| t.id == old.id);
        let note = if !present && RETIRED_TYPEFACES.contains(&old.id.as_str()) { "removed on purpose (012 research R2)" } else { "" };
        r.flag(format!("typeface {}: still in the catalog", old.id), present || !note.is_empty(), note);
    }
    r
}

/// The parts of a previous catalog the stability check reads. Parsed without the current schema,
/// so a catalog written before a schema change (009's `default_typeface`) still loads.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct PreviousCatalog {
    pub palettes: Vec<Palette>,
    #[serde(default)]
    pub styles: Vec<IdOnly>,
    #[serde(default)]
    pub typefaces: Vec<IdOnly>,
}

#[derive(Clone, Debug, serde::Deserialize)]
pub struct IdOnly {
    pub id: String,
}

impl From<&Catalog> for PreviousCatalog {
    fn from(c: &Catalog) -> Self {
        PreviousCatalog {
            palettes: c.palettes.clone(),
            styles: c.styles.iter().map(|s| IdOnly { id: s.id.clone() }).collect(),
            typefaces: c.typefaces.iter().map(|t| IdOnly { id: t.id.clone() }).collect(),
        }
    }
}

impl PreviousCatalog {
    pub fn parse(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| format!("not a catalog: {e}"))
    }
}

/// Neutral and status contrast figures, for every style and mode (data-model.md).
pub fn check_neutrals_and_status(cat: &Catalog, tokens: &Tokens) -> Result<Report, String> {
    let mut r = Report::default();
    for st in &cat.styles {
        for m in Mode::BOTH {
            let c = |n: &str| -> Result<String, String> { Ok(cat.neutral(tokens, st, n, m)?.to_string()) };
            let bg = c("bg")?;
            let t = format!("{} {}", st.id, m.name());
            for (panel, name) in [("bg", "page"), ("surface", "surface"), ("raised", "raised"), ("sunken", "sunken")] {
                let panel = c(panel)?;
                r.contrast(format!("{t}: fg on {name}"), &c("fg")?, &panel, TEXT_MIN);
                r.contrast(format!("{t}: fg2 on {name}"), &c("fg2")?, &panel, TEXT_MIN);
            }
            r.contrast(format!("{t}: on_rail on rail"), &c("on_rail")?, &c("rail")?, TEXT_MIN);
            r.contrast(format!("{t}: stone on page"), &c("stone")?, &bg, UI_MIN);
            r.contrast(format!("{t}: stone on surface"), &c("stone")?, &c("surface")?, UI_MIN);
            r.contrast(format!("{t}: focus on page"), &c("focus")?, &bg, UI_MIN);
            r.contrast(format!("{t}: ink on page"), &c("ink")?, &bg, TEXT_MIN);
            for name in ["present", "absent", "late", "excused"] {
                let fill = tokens.status_colour(name)?.get(m).to_string();
                r.contrast(format!("{t}: on_status on {name}"), &c("on_status")?, &fill, TEXT_MIN);
                r.contrast(format!("{t}: {name} on page"), &fill, &bg, TEXT_MIN);
                r.contrast(format!("{t}: {name} on surface"), &fill, &c("surface")?, TEXT_MIN);
                // The status colour as text on its own tint (chips: 12% on Android and iPhone, 14% on the web, over any panel).
                for (panel, share) in [("bg", 0.12), ("surface", 0.12), ("raised", 0.12), ("bg", 0.14), ("surface", 0.14), ("raised", 0.14)] {
                    let tint = mix_hex(&fill, &c(panel)?, share).ok_or_else(|| format!("{t}: malformed colour"))?;
                    r.contrast(format!("{t}: {name} on its tint ({share}) over {panel}"), &fill, &tint, TEXT_MIN);
                }
            }
            let unmarked = cat.status_colour(tokens, st, "unmarked", m)?.to_string();
            r.contrast(format!("{t}: unmarked boundary on page"), &unmarked, &bg, UI_MIN);
        }
    }
    // The ink palette (outside a school) resolves through the same roles as a school palette.
    let ink = resolve_ink(cat, tokens)?;
    for (m, roles) in [(Mode::Light, &ink.light), (Mode::Dark, &ink.dark)] {
        r.contrast(format!("ink {}: on_main on main", m.name()), &roles.on_main, &roles.main, TEXT_MIN);
        for st in &cat.styles {
            let n = st.neutrals(m);
            let t = format!("ink {} {}", m.name(), st.id);
            for s in ["bg", "surface", "raised", "sunken", "rail"] {
                let name = if s == "bg" { "page" } else { s };
                r.contrast(format!("{t}: main_text on {name}"), &roles.main_text, n.get(s).unwrap_or_default(), TEXT_MIN);
            }
            r.contrast(format!("{t}: second_ui on page"), &roles.second_ui, &n.bg, UI_MIN);
        }
    }
    Ok(r)
}

/// Typeface coverage: parses each present Android `.ttf` of every typeface file and checks the
/// sample string set. Missing font files are reported as skipped (not failures); fonts are built
/// by `tools/fonts/subset.sh`. The `.woff2` files come from the same subset run.
pub fn check_typefaces(cat: &Catalog, root: &Path) -> Report {
    let mut r = Report::default();
    for t in &cat.typefaces {
        for f in &t.files {
            let name = format!("typeface {} {}: coverage", t.id, f.weight);
            match std::fs::read(root.join(&f.android_file)) {
                Err(_) => r.flag(name, true, format!("skipped, {} not built yet", f.android_file)),
                Ok(bytes) => match crate::font::missing_chars(&bytes) {
                    Err(e) => r.flag(name, false, format!("{}: {e}", f.android_file)),
                    Ok(missing) if missing.is_empty() => r.flag(name, true, "all sample characters mapped"),
                    Ok(missing) => {
                        let list: String = missing.iter().take(20).map(|c| format!("U+{:04X}", *c as u32)).collect::<Vec<_>>().join(" ");
                        r.flag(name, false, format!("missing {} characters: {list}", missing.len()))
                    }
                },
            }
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
pub fn check_all(cat: &Catalog, tokens: &Tokens, previous: Option<&PreviousCatalog>, root: &Path) -> Result<Report, String> {
    let mut r = check_catalog_shape(cat);
    for p in &cat.palettes {
        r.extend(check_palette(p, cat, tokens)?);
        r.extend(check_derived_current(p, cat)?);
    }
    r.extend(check_neutrals_and_status(cat, tokens)?);
    r.extend(check_typefaces(cat, root));
    r.extend(check_icons(tokens, root));
    if let Some(prev) = previous {
        r.extend(check_stability(prev, cat));
    }
    Ok(r)
}
