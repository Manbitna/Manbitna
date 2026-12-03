//! Palette derivation (feature 009 T014; research R2, data-model.md Palette).
//!
//! Inputs per palette: `light.main` and `light.second`. `tokens derive` writes into the catalog:
//! `light.second_ui`, `dark.main`, `dark.second`, `dark.second_ui`. The role colours
//! (`main_pressed`, `main_tint`, `main_text`) are computed on the fly by [`roles`], never stored.
//! Retired palettes are never touched: a retired palette keeps every value it had.
//!
//! All shifts keep OKLCH hue and chroma and move lightness only (gamut-mapped, see `colour.rs`).

use crate::colour::{self, Rgb, blend, contrast, parse_hex, rgb_to_oklch, to_hex, with_lightness};
use crate::model::{Catalog, Mode, PaletteStatus, Tokens};
use serde::Serialize;

/// Light `second_ui` is darkened until it reaches this contrast on the page. The gate is 3:1;
/// the 0.05 margin keeps rounding to 8-bit hex from landing exactly on the edge.
pub const SECOND_UI_TARGET: f64 = 3.05;
/// Lightness step (OKLCH L) when darkening `second_ui`.
pub const SECOND_UI_STEP: f64 = 0.005;
/// Dark-mode main is lightened until it reaches this contrast against the dark page.
pub const DARK_MAIN_TARGET: f64 = 3.0;
/// Lightness step (OKLCH L) when lightening dark-mode colours.
pub const DARK_STEP: f64 = 0.004;
/// `main_text` must reach this contrast on every surface it is drawn on (WCAG AA text).
pub const TEXT_TARGET: f64 = 4.5;
/// Lightness step when adjusting `main_text`.
pub const TEXT_STEP: f64 = 0.005;
/// `main_pressed` is the main colour with its OKLCH lightness multiplied by this (8% lower).
pub const PRESSED_FACTOR: f64 = 0.92;
/// `main_tint` is the main colour at this opacity over the page.
pub const TINT_ALPHA: f64 = 0.10;

/// Moves lightness in `dir` (-1 darker, +1 lighter) in `step`s until `ok` holds. The colour
/// itself is returned unchanged when it already satisfies `ok`. Returns the last candidate
/// (white or black) if nothing satisfies it.
fn shift_until(c: Rgb, dir: f64, step: f64, ok: impl Fn(Rgb) -> bool) -> Rgb {
    if ok(c) {
        return c;
    }
    let l0 = rgb_to_oklch(c).l;
    let mut last = c;
    for i in 1..=400 {
        let l = l0 + dir * step * f64::from(i);
        if !(0.0..=1.0).contains(&l) {
            break;
        }
        last = with_lightness(c, l);
        if ok(last) {
            return last;
        }
    }
    last
}

/// Light-mode `second_ui`: the second colour, darkened until it reaches [`SECOND_UI_TARGET`]
/// on every light page (one per style).
pub fn second_ui_light(second: Rgb, pages: &[Rgb]) -> Rgb {
    shift_until(second, -1.0, SECOND_UI_STEP, |c| pages.iter().all(|&p| contrast(c, p) >= SECOND_UI_TARGET))
}

/// Dark-mode main: the light main, lightened until it stands out from every dark page (>= 3:1).
/// The result must still hold white text; `check` verifies that.
pub fn main_dark(main_light: Rgb, pages_dark: &[Rgb]) -> Rgb {
    shift_until(main_light, 1.0, DARK_STEP, |c| pages_dark.iter().all(|&p| contrast(c, p) >= DARK_MAIN_TARGET))
}

/// Dark-mode second colour: used as is when it is >= 3:1 on every dark page, otherwise lightened.
pub fn second_dark(second: Rgb, pages_dark: &[Rgb]) -> Rgb {
    shift_until(second, 1.0, DARK_STEP, |c| pages_dark.iter().all(|&p| contrast(c, p) >= DARK_MAIN_TARGET))
}

/// The colours a palette provides in one mode, as `#RRGGBB` strings (generated outputs).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Roles {
    pub main: String,
    pub main_pressed: String,
    pub main_tint: String,
    pub main_text: String,
    pub second: String,
    pub second_ui: String,
    pub on_main: String,
}

/// Computes `main_pressed`, `main_tint` and `main_text` for one mode, with `main_text` checked on
/// the page only. See [`roles_on`].
pub fn roles(main: Rgb, second: Rgb, second_ui: Rgb, page: Rgb, on_main: Rgb, mode: Mode) -> Roles {
    roles_on(main, second, second_ui, page, on_main, mode, &[page])
}

/// Computes `main_pressed`, `main_tint` and `main_text` for one mode (data-model.md). `main_text` is
/// shifted until it reaches [`TEXT_TARGET`] on every one of `text_on` (page, surface and raised
/// surface: links and quiet buttons appear in panels, dialogs and sheets too).
pub fn roles_on(main: Rgb, second: Rgb, second_ui: Rgb, page: Rgb, on_main: Rgb, mode: Mode, text_on: &[Rgb]) -> Roles {
    let k = rgb_to_oklch(main);
    let pressed = colour::oklch_to_rgb(colour::Oklch { l: k.l * PRESSED_FACTOR, ..k });
    let tint = blend(main, page, TINT_ALPHA);
    let dir = if mode == Mode::Light { -1.0 } else { 1.0 };
    let text = shift_until(main, dir, TEXT_STEP, |c| text_on.iter().all(|&bg| contrast(c, bg) >= TEXT_TARGET));
    Roles {
        main: to_hex(main),
        main_pressed: to_hex(pressed),
        main_tint: to_hex(tint),
        main_text: to_hex(text),
        second: to_hex(second),
        second_ui: to_hex(second_ui),
        on_main: to_hex(on_main),
    }
}

/// One palette resolved for both modes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    pub light: Roles,
    pub dark: Roles,
}

fn rgb(s: &str, what: &str) -> Result<Rgb, String> {
    parse_hex(s).ok_or_else(|| format!("{what}: `{s}` is not #RRGGBB"))
}

/// The surfaces `main_text` must be readable on: page, surface, raised, sunken and rail of every
/// style (012 FR-010: every palette x style x mode).
pub fn text_surfaces(cat: &Catalog, m: Mode) -> Result<Vec<Rgb>, String> {
    let mut out = Vec::new();
    for st in &cat.styles {
        for n in ["bg", "surface", "raised", "sunken", "rail"] {
            let v = st.neutrals(m).get(n).unwrap_or_default();
            out.push(rgb(v, &format!("style {} {}.{n}", st.id, m.name()))?);
        }
    }
    Ok(out)
}

/// The page colour of every style in mode `m`.
pub fn pages(cat: &Catalog, m: Mode) -> Result<Vec<Rgb>, String> {
    cat.styles.iter().map(|st| rgb(&st.neutrals(m).bg, &format!("style {} {}.bg", st.id, m.name()))).collect()
}

/// The default style's page: `main_tint` is blended over it.
// shortcut: main_tint and the ink `on_main` follow the default style's page only; when a second
// style differs (Daftar, M3) emit them per style or as `color-mix()` over `--mb-bg`.
fn default_page(cat: &Catalog, m: Mode) -> Result<Rgb, String> {
    let st = cat.default_style()?;
    rgb(&st.neutrals(m).bg, &format!("style {} {}.bg", st.id, m.name()))
}

/// Resolves a catalog palette (stored values plus computed roles).
pub fn resolve(p: &crate::model::Palette, cat: &Catalog, tokens: &Tokens) -> Result<Resolved, String> {
    let mut out = Vec::new();
    for m in Mode::BOTH {
        let c = p.mode(m);
        let page = default_page(cat, m)?;
        let on_main = rgb(tokens.colour("on_main")?.get(m), "colour.on_main")?;
        let surfaces = text_surfaces(cat, m)?;
        let w = |s: &str, f: &str| rgb(s, &format!("palette {} {}.{f}", p.id, m.name()));
        out.push(roles_on(w(&c.main, "main")?, w(&c.second, "second")?, w(&c.second_ui, "second_ui")?, page, on_main, m, &surfaces));
    }
    let dark = out.pop().unwrap();
    let light = out.pop().unwrap();
    Ok(Resolved { light, dark })
}

/// The ink palette (outside a school): main and text resolve to `ink`; `on_main` is the page
/// colour because dark-mode ink is light (data-model.md `on_main`). The accent is Waha sand
/// (`colour.sand`, 012 research R5), its `second_ui` derived like a school palette's.
pub fn resolve_ink(cat: &Catalog, tokens: &Tokens) -> Result<Resolved, String> {
    let sand = rgb(tokens.colour("sand")?.light.as_str(), "colour.sand")?;
    let mut out = Vec::new();
    for m in Mode::BOTH {
        let ink = rgb(tokens.colour("ink")?.get(m), "colour.ink")?;
        let page = default_page(cat, m)?;
        let surfaces = text_surfaces(cat, m)?;
        let ps = pages(cat, m)?;
        let (second, second_ui) = match m {
            Mode::Light => (sand, second_ui_light(sand, &ps)),
            Mode::Dark => {
                let s = rgb(tokens.colour("sand")?.dark.as_str(), "colour.sand")?;
                let d = second_dark(s, &ps);
                (d, d)
            }
        };
        out.push(roles_on(ink, second, second_ui, page, page, m, &surfaces));
    }
    let dark = out.pop().unwrap();
    let light = out.pop().unwrap();
    Ok(Resolved { light, dark })
}

/// What `derive` computes for one palette: (light.second_ui, dark.main, dark.second, dark.second_ui),
/// against the pages of every style.
pub fn derived_values(light_main: &str, light_second: &str, pages_light: &[Rgb], pages_dark: &[Rgb]) -> Result<[String; 4], String> {
    let main = rgb(light_main, "light.main")?;
    let second = rgb(light_second, "light.second")?;
    let dark_second = second_dark(second, pages_dark);
    Ok([
        to_hex(second_ui_light(second, pages_light)),
        to_hex(main_dark(main, pages_dark)),
        to_hex(dark_second),
        to_hex(dark_second),
    ])
}

/// Rewrites the derived fields of every non-retired palette. Returns one line per changed field.
pub fn derive_catalog(cat: &mut Catalog, _tokens: &Tokens) -> Result<Vec<String>, String> {
    let pages_light = pages(cat, Mode::Light)?;
    let pages_dark = pages(cat, Mode::Dark)?;
    let mut changes = Vec::new();
    for p in cat.palettes.iter_mut().filter(|p| p.status == PaletteStatus::Offered) {
        let [su, dm, ds, dsu] = derived_values(&p.light.main, &p.light.second, &pages_light, &pages_dark)?;
        let mut set = |field: &mut String, new: String, name: &str| {
            if *field != new {
                changes.push(format!("{} {name}: {field} -> {new}", p.id));
                *field = new;
            }
        };
        set(&mut p.light.second_ui, su, "light.second_ui");
        set(&mut p.dark.main, dm, "dark.main");
        set(&mut p.dark.second, ds, "dark.second");
        set(&mut p.dark.second_ui, dsu, "dark.second_ui");
    }
    Ok(changes)
}

/// Canonical text of `catalog.json`: the layout `derive` writes (one palette per block, one line
/// per mode). `derive` always writes this form, so diffs only show changed values.
pub fn catalog_to_json(cat: &Catalog) -> String {
    let q = |s: &str| serde_json::to_string(s).expect("string");
    let mut s = String::new();
    s.push_str("{\n");
    s.push_str(&format!("  \"version\": {},\n  \"palettes\": [\n", cat.version));
    for (i, p) in cat.palettes.iter().enumerate() {
        let status = match p.status {
            PaletteStatus::Offered => "offered",
            PaletteStatus::Retired => "retired",
        };
        s.push_str("    {\n");
        s.push_str(&format!(
            "      \"id\": {}, \"name_ar\": {}, \"name_en\": {}, \"status\": \"{status}\",\n",
            q(&p.id),
            q(&p.name_ar),
            q(&p.name_en)
        ));
        let line = |m: &crate::model::ModeColours| {
            format!("{{ \"main\": {}, \"second\": {}, \"second_ui\": {} }}", q(&m.main), q(&m.second), q(&m.second_ui))
        };
        s.push_str(&format!("      \"light\": {},\n", line(&p.light)));
        s.push_str(&format!("      \"dark\":  {}\n", line(&p.dark)));
        s.push_str(if i + 1 == cat.palettes.len() { "    }\n" } else { "    },\n" });
    }
    s.push_str("  ],\n");
    s.push_str(&format!("  \"styles\": {},\n", pretty(&cat.styles)));
    s.push_str(&format!("  \"default_style\": {},\n", q(&cat.default_style)));
    s.push_str(&format!("  \"typefaces\": {}\n}}\n", pretty(&cat.typefaces)));
    s
}

/// Pretty JSON indented to sit one level inside the catalog object.
fn pretty<T: Serialize>(v: &T) -> String {
    serde_json::to_string_pretty(v).expect("catalog serialises").replace('\n', "\n  ")
}
