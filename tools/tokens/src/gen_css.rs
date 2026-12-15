//! CSS generator (feature 009 T016): `static/css/tokens.css`.
//!
//! Cascade design (specificity in brackets):
//! - `:root` (0,1,0) holds light neutrals, status colours, the ink palette and all foundations.
//! - `:root[data-palette="x"]` (0,2,0) overrides the palette roles.
//! - Dark values: `:root:not([data-theme="light"])` (0,2,0) for neutrals and status; palette
//!   roles use `:not([data-palette])` (ink) and `[data-palette="x"]` at (0,3,0), so a palette in
//!   dark mode is never overwritten by the ink roles and always beats the light palette block.
//!   The explicit `:root[data-theme="dark"]` repeats them with the same specificities.
//! - `@media print` comes last with `:root:root` selectors that match the dark ones in
//!   specificity, so light values win by source order.
//! - Styles (012 research R1): `:root` carries the default style's values; `:root[data-style="x"]`
//!   (0,2,0) sets each style's neutrals, radius, shadow, fonts, density and lattice and comes before
//!   the dark blocks. Its dark variants add the attribute to the dark selectors (0,3,0) and print
//!   repeats it as `:root:root[data-style="x"]` (0,3,0) after them, so precedence is kept.
//! - `@font-face` rules (one per typeface file) sit outside the layer block.

use crate::derive::{Resolved, Roles};
use crate::model::{ICON_STROKE, Mode, STYLE_NEUTRAL_ORDER, Style, TYPE_ORDER};
use crate::outputs::Context;
use std::fmt::Write;

pub const MONO_STACK: &str = "ui-monospace, \"SF Mono\", \"Cascadia Mono\", Menlo, Consolas, monospace";
pub const FALLBACK_STACK: &str = "\"Noto Sans Arabic\", system-ui, sans-serif";

fn kebab(s: &str) -> String {
    s.replace('_', "-")
}

fn block(out: &mut String, indent: &str, selector: &str, decls: &[(String, String)]) {
    let _ = writeln!(out, "{indent}{selector} {{");
    for (k, v) in decls {
        let _ = writeln!(out, "{indent}  {k}: {v};");
    }
    let _ = writeln!(out, "{indent}}}");
}

fn d(k: &str, v: impl Into<String>) -> (String, String) {
    (k.to_string(), v.into())
}

fn role_decls(r: &Roles) -> Vec<(String, String)> {
    vec![
        d("--mb-main", &r.main),
        d("--mb-main-pressed", &r.main_pressed),
        d("--mb-main-tint", &r.main_tint),
        d("--mb-main-text", &r.main_text),
        d("--mb-second", &r.second),
        d("--mb-second-ui", &r.second_ui),
        d("--mb-on-main", &r.on_main),
    ]
}

fn neutral_decls(ctx: &Context, m: Mode) -> Result<Vec<(String, String)>, String> {
    let mut v = vec![d("color-scheme", m.name())];
    for (n, val) in ctx.neutrals(m)? {
        // `on_main` is a palette role (the ink palette flips it), so it is emitted with the roles.
        if n == "on_main" {
            continue;
        }
        v.push(d(&format!("--mb-{}", kebab(n)), val));
    }
    for (n, val) in ctx.status(m)? {
        v.push(d(&format!("--mb-{n}"), val));
    }
    // Text on the second colour: it is light in both modes, so this is light-mode ink in both.
    v.push(d("--mb-on-second", &ctx.tokens.colour("ink")?.light));
    v.push(d("--mb-lattice-opacity", num(ctx.cat.default_style()?.lattice_opacity.get(m))));
    Ok(v)
}

/// What a `[data-style]` block sets in one mode: the style's neutrals and lattice strength.
fn style_mode_decls(ctx: &Context, st: &Style, m: Mode) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> =
        STYLE_NEUTRAL_ORDER.iter().map(|n| d(&format!("--mb-{}", kebab(n)), st.neutrals(m).get(n).unwrap_or_default())).collect();
    // `unmarked` falls back to the style's stone (data-model.md Status colours).
    if !ctx.tokens.status.contains_key("unmarked") {
        v.push(d("--mb-unmarked", &st.neutrals(m).stone));
    }
    v.push(d("--mb-lattice-opacity", num(st.lattice_opacity.get(m))));
    v
}

/// What a style sets in every mode: radius, shadow, type families, density.
fn style_decls(ctx: &Context, st: &Style) -> Result<Vec<(String, String)>, String> {
    let mut v = Vec::new();
    for (n, px) in st.radius.all() {
        v.push(d(&format!("--mb-radius-{n}"), format!("{px}px")));
    }
    v.push(d("--mb-shadow-card", &st.shadow.card.css));
    v.push(d("--mb-shadow-raised", &st.shadow.raised.css));
    // A typeface with a metric-matched fallback face lists it right after itself (012 R2).
    let family = |id: &str| -> Result<String, String> {
        let t = ctx.cat.typeface(id).ok_or_else(|| format!("style {}: typeface `{id}` is not in the catalog", st.id))?;
        Ok(if ctx.font_metrics.contains_key(id) {
            format!("{}\", \"{}", t.family, fallback_family(&t.family))
        } else {
            t.family.clone()
        })
    };
    let (heading, ui) = (family(&st.fonts.heading)?, family(&st.fonts.ui)?);
    let heading_stack = if heading == ui { format!("\"{heading}\", {FALLBACK_STACK}") } else { format!("\"{heading}\", \"{ui}\", {FALLBACK_STACK}") };
    v.push(d("--mb-font-heading", heading_stack));
    v.push(d("--mb-font-ui", format!("\"{ui}\", {FALLBACK_STACK}")));
    v.push(d("--mb-font", "var(--mb-font-ui)"));
    v.push(d("--mb-density", num(st.density.factor())));
    Ok(v)
}

/// The print ground: page, surface, raised and sunken are `tokens.json` white (light `bg`), text is
/// light `ink`, whatever the style.
fn print_paper(ctx: &Context) -> Result<Vec<(String, String)>, String> {
    let white = ctx.tokens.colour("bg")?.light.clone();
    let mut v: Vec<(String, String)> = ["bg", "surface", "raised", "sunken"].iter().map(|n| d(&format!("--mb-{n}"), &white)).collect();
    v.push(d("--mb-fg", &ctx.tokens.colour("ink")?.light));
    Ok(v)
}

/// `base` with every key of `over` replaced in place or appended.
fn merge(mut base: Vec<(String, String)>, over: Vec<(String, String)>) -> Vec<(String, String)> {
    for (k, v) in over {
        match base.iter_mut().find(|(bk, _)| *bk == k) {
            Some(slot) => slot.1 = v,
            None => base.push((k, v)),
        }
    }
    base
}

/// A number with no trailing zeros (`0.22`, `1`, `0.75`).
fn num(v: f64) -> String {
    let mut t = format!("{v:.4}");
    while t.ends_with('0') {
        t.pop();
    }
    if t.ends_with('.') {
        t.pop();
    }
    t
}

/// The system face a fallback is matched against (012 research R2): Noto Sans Arabic, Android's
/// Arabic sans and the constitution's reference phone (VII). Measured from NotoSansArabic-Regular.ttf
/// with `font::metrics` (hhea and the mean advance of U+0621–063A, U+0641–064A). Other platforms
/// take the same `local()` list in order; their metrics differ, so the match is closest on Android.
const FALLBACK_REFERENCE: crate::font::Metrics =
    crate::font::Metrics { units_per_em: 1000.0, ascent: 1374.0, descent: 738.0, line_gap: 0.0, avg_advance: 668.0 };
const FALLBACK_LOCAL: &str = "local(\"Noto Sans Arabic\"), local(\"Noto Naskh Arabic\"), local(\"Geeza Pro\"), local(\"Tahoma\")";

/// The name of a typeface's metric-matched fallback face.
fn fallback_family(family: &str) -> String {
    format!("{family} Fallback")
}

fn pct(v: f64) -> String {
    format!("{}%", num(format!("{v:.2}").parse::<f64>().unwrap_or(v)))
}

/// One `@font-face` per typeface file (the web file's URL is its path under `static/`), then, for a
/// typeface whose metrics were read, one fallback face over the system Arabic faces with
/// `size-adjust` and the metric overrides, so text set before the web font arrives takes the same
/// room and nothing shifts when it swaps in (FR-039).
fn font_faces(ctx: &Context, o: &mut String) {
    for t in &ctx.cat.typefaces {
        if let Some(m) = ctx.font_metrics.get(&t.id) {
            let (size, ascent, descent, gap) = crate::font::fallback_adjust(m, &FALLBACK_REFERENCE);
            block(
                o,
                "",
                "@font-face",
                &[
                    d("font-family", format!("\"{}\"", fallback_family(&t.family))),
                    d("src", FALLBACK_LOCAL),
                    d("size-adjust", pct(size)),
                    d("ascent-override", pct(ascent)),
                    d("descent-override", pct(descent)),
                    d("line-gap-override", pct(gap)),
                ],
            );
        }
        for f in &t.files {
            let url = f.web_file.strip_prefix("static").unwrap_or(&f.web_file);
            block(
                o,
                "",
                "@font-face",
                &[
                    d("font-family", format!("\"{}\"", t.family)),
                    d("src", format!("url(\"{url}\") format(\"woff2\")")),
                    d("font-weight", &f.weight),
                    d("font-style", "normal"),
                    d("font-display", "swap"),
                ],
            );
        }
    }
}

fn pick(r: &Resolved, m: Mode) -> &Roles {
    if m == Mode::Light { &r.light } else { &r.dark }
}

fn foundations(ctx: &Context) -> Result<Vec<(String, String)>, String> {
    let t = ctx.tokens;
    let mut v = vec![d("--mb-font-mono", MONO_STACK)];
    for name in TYPE_ORDER {
        let s = t.type_step(name)?;
        let k = kebab(name);
        // rem, so the browser's text-size setting scales type (009 FR-031); 1rem = 16px by default.
        v.push(d(&format!("--mb-{k}-size"), rem(s.size)));
        v.push(d(&format!("--mb-{k}-line"), rem(s.line)));
        v.push(d(&format!("--mb-{k}-weight"), s.weight.to_string()));
    }
    for (n, val) in t.space_steps() {
        v.push(d(&format!("--mb-space-{n}"), format!("{val}px")));
    }
    v.push(d("--mb-control", format!("{}px", t.control("height_web")?)));
    v.push(d("--mb-control-lg", format!("{}px", t.control("height_lg")?)));
    v.push(d("--mb-target", format!("{}px", t.control("target_web")?)));
    for n in ["control", "panel", "pill"] {
        let val = t.radius.get(n).ok_or_else(|| format!("radius.{n} missing"))?;
        v.push(d(&format!("--mb-radius-{n}"), format!("{val}px")));
    }
    v.push(d("--mb-hair", format!("{}px", t.control("hair")?)));
    v.push(d("--mb-focus-width", format!("{}px", t.control("focus_width")?)));
    v.push(d("--mb-tab-indicator", format!("{}px", t.control("tab_indicator")?)));
    for (n, key) in [("sm", "icon_sm"), ("md", "icon_md"), ("lg", "icon_lg")] {
        v.push(d(&format!("--mb-icon-{n}"), format!("{}px", t.control(key)?)));
    }
    v.push(d("--mb-icon-stroke", ICON_STROKE));
    v.push(d("--mb-dur-fast", format!("{}ms", t.motion.fast_ms)));
    v.push(d("--mb-dur-base", format!("{}ms", t.motion.base_ms)));
    v.push(d("--mb-ease", &t.motion.ease));
    v.push(d("--mb-gutter", format!("{}px", t.layout.gutter.get("phone").ok_or("layout.gutter.phone missing")?)));
    v.push(d("--mb-content-max", format!("{}px", t.layout.max_width.get("office").ok_or("layout.max_width.office missing")?)));
    v.push(d("--mb-reading-max", format!("{}px", t.layout.max_width.get("reading").ok_or("layout.max_width.reading missing")?)));
    v.push(d("--mb-sidenav", format!("{}px", t.layout.side_nav)));
    for n in ["header", "sheet", "dialog", "toast"] {
        v.push(d(&format!("--mb-z-{n}"), t.layout.z[n].to_string()));
    }
    Ok(v)
}

pub fn generate(ctx: &Context) -> Result<String, String> {
    let mut o = String::new();
    let _ = writeln!(o, "/* GENERATED by tools/tokens — do not edit. Source: design/tokens.json, design/catalog.json */");
    let _ = writeln!(o, "@layer reset, tokens, base, components, utilities;\n");
    font_faces(ctx, &mut o);
    let _ = writeln!(o);
    let _ = writeln!(o, "@layer tokens {{");
    let i = "  ";
    let default = ctx.cat.default_style()?;

    // Light foundations, the default style and the ink palette.
    let mut root = neutral_decls(ctx, Mode::Light)?;
    root.extend(role_decls(&ctx.ink.light));
    root.extend(foundations(ctx)?);
    let root = merge(root, style_decls(ctx, default)?);
    block(&mut o, i, ":root", &root);

    // Styles, light (before the dark blocks: same specificity as the dark neutrals).
    for st in &ctx.cat.styles {
        let mut decls = style_mode_decls(ctx, st, Mode::Light);
        decls.extend(style_decls(ctx, st)?);
        block(&mut o, i, &format!(":root[data-style=\"{}\"]", st.id), &decls);
    }

    // Palettes, light.
    for (p, r) in &ctx.palettes {
        // `[data-pal]` scopes a palette to one element (the settings previews, 012 T045).
        block(&mut o, i, &format!(":root[data-palette=\"{0}\"], [data-pal=\"{0}\"]", p.id), &role_decls(&r.light));
    }

    // Gutter by breakpoint.
    for (name, bp) in [("tablet", "tablet"), ("desktop", "desktop")] {
        let min = ctx.tokens.layout.breakpoints.get(bp).ok_or_else(|| format!("layout.breakpoints.{bp} missing"))?;
        let g = ctx.tokens.layout.gutter.get(name).ok_or_else(|| format!("layout.gutter.{name} missing"))?;
        let _ = writeln!(o, "{i}@media (min-width: {min}px) {{");
        block(&mut o, "    ", ":root", &[d("--mb-gutter", format!("{g}px"))]);
        let _ = writeln!(o, "{i}}}");
    }

    // Dark: follow the device unless the person chose light.
    let dark_neutrals = neutral_decls(ctx, Mode::Dark)?;
    let sel_auto = ":root:not([data-theme=\"light\"])";
    let _ = writeln!(o, "{i}@media (prefers-color-scheme: dark) {{");
    block(&mut o, "    ", sel_auto, &dark_neutrals);
    for st in &ctx.cat.styles {
        block(&mut o, "    ", &format!("{sel_auto}[data-style=\"{}\"]", st.id), &style_mode_decls(ctx, st, Mode::Dark));
    }
    block(&mut o, "    ", &format!("{sel_auto}:not([data-palette])"), &role_decls(&ctx.ink.dark));
    for (p, r) in &ctx.palettes {
        block(&mut o, "    ", &format!("{sel_auto}[data-palette=\"{0}\"], {sel_auto} [data-pal=\"{0}\"]", p.id), &role_decls(&r.dark));
    }
    let _ = writeln!(o, "{i}}}");

    // Dark: chosen explicitly.
    let sel_dark = ":root[data-theme=\"dark\"]";
    block(&mut o, i, sel_dark, &dark_neutrals);
    for st in &ctx.cat.styles {
        block(&mut o, i, &format!("{sel_dark}[data-style=\"{}\"]", st.id), &style_mode_decls(ctx, st, Mode::Dark));
    }
    block(&mut o, i, &format!("{sel_dark}:not([data-palette])"), &role_decls(&ctx.ink.dark));
    for (p, r) in &ctx.palettes {
        block(&mut o, i, &format!("{sel_dark}[data-palette=\"{0}\"], {sel_dark} [data-pal=\"{0}\"]", p.id), &role_decls(&r.dark));
    }

    // Reduced motion.
    let _ = writeln!(o, "{i}@media (prefers-reduced-motion: reduce) {{");
    block(&mut o, "    ", ":root", &[d("--mb-dur-fast", "0ms"), d("--mb-dur-base", "0ms")]);
    let _ = writeln!(o, "{i}}}");

    // Print: always light (research R7). Last, so it wins ties with the dark blocks above. Every
    // style prints on a white ground with ink text (009 print purpose: receipts, rosters).
    let paper = print_paper(ctx)?;
    let _ = writeln!(o, "{i}@media print {{");
    block(&mut o, "    ", ":root:root", &merge(neutral_decls(ctx, Mode::Light)?, paper.clone()));
    for st in &ctx.cat.styles {
        block(&mut o, "    ", &format!(":root:root[data-style=\"{}\"]", st.id), &merge(style_mode_decls(ctx, st, Mode::Light), paper.clone()));
    }
    block(&mut o, "    ", ":root:root:not([data-palette])", &role_decls(pick(&ctx.ink, Mode::Light)));
    for (p, r) in &ctx.palettes {
        block(&mut o, "    ", &format!(":root:root[data-palette=\"{0}\"], :root:root [data-pal=\"{0}\"]", p.id), &role_decls(pick(r, Mode::Light)));
    }
    let _ = writeln!(o, "{i}}}");

    let _ = writeln!(o, "}}");
    Ok(o)
}

/// Pixels at the default 16px root size, written as rem with no trailing zeros (e.g. 23 -> 1.4375rem).
fn rem(px: impl Into<f64>) -> String {
    let v = px.into() / 16.0;
    let mut t = format!("{v:.4}");
    while t.ends_with('0') { t.pop(); }
    if t.ends_with('.') { t.pop(); }
    format!("{t}rem")
}
