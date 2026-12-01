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

use crate::derive::{Resolved, Roles};
use crate::model::{ICON_STROKE, Mode, TYPE_ORDER};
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
    Ok(v)
}

fn pick(r: &Resolved, m: Mode) -> &Roles {
    if m == Mode::Light { &r.light } else { &r.dark }
}

fn foundations(ctx: &Context) -> Result<Vec<(String, String)>, String> {
    let t = ctx.tokens;
    let default = ctx
        .cat
        .typefaces
        .iter()
        .find(|f| f.id == ctx.cat.default_typeface)
        .ok_or("default_typeface is not in the catalog")?;
    let mut v = vec![
        d("--mb-font", format!("\"{}\", {FALLBACK_STACK}", default.family)),
        d("--mb-font-mono", MONO_STACK),
    ];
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
    let _ = writeln!(o, "@layer tokens {{");
    let i = "  ";

    // Light foundations and the ink palette.
    let mut root = neutral_decls(ctx, Mode::Light)?;
    root.extend(role_decls(&ctx.ink.light));
    root.extend(foundations(ctx)?);
    block(&mut o, i, ":root", &root);

    // Typefaces.
    for f in &ctx.cat.typefaces {
        block(&mut o, i, &format!(":root[data-typeface=\"{}\"]", f.id), &[d("--mb-font", format!("\"{}\", {FALLBACK_STACK}", f.family))]);
    }

    // Palettes, light.
    for (p, r) in &ctx.palettes {
        block(&mut o, i, &format!(":root[data-palette=\"{}\"]", p.id), &role_decls(&r.light));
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
    block(&mut o, "    ", &format!("{sel_auto}:not([data-palette])"), &role_decls(&ctx.ink.dark));
    for (p, r) in &ctx.palettes {
        block(&mut o, "    ", &format!("{sel_auto}[data-palette=\"{}\"]", p.id), &role_decls(&r.dark));
    }
    let _ = writeln!(o, "{i}}}");

    // Dark: chosen explicitly.
    let sel_dark = ":root[data-theme=\"dark\"]";
    block(&mut o, i, sel_dark, &dark_neutrals);
    block(&mut o, i, &format!("{sel_dark}:not([data-palette])"), &role_decls(&ctx.ink.dark));
    for (p, r) in &ctx.palettes {
        block(&mut o, i, &format!("{sel_dark}[data-palette=\"{}\"]", p.id), &role_decls(&r.dark));
    }

    // Reduced motion.
    let _ = writeln!(o, "{i}@media (prefers-reduced-motion: reduce) {{");
    block(&mut o, "    ", ":root", &[d("--mb-dur-fast", "0ms"), d("--mb-dur-base", "0ms")]);
    let _ = writeln!(o, "{i}}}");

    // Print: always light (research R7). Last, so it wins ties with the dark blocks above.
    let _ = writeln!(o, "{i}@media print {{");
    block(&mut o, "    ", ":root:root", &neutral_decls(ctx, Mode::Light)?);
    block(&mut o, "    ", ":root:root:not([data-palette])", &role_decls(pick(&ctx.ink, Mode::Light)));
    for (p, r) in &ctx.palettes {
        block(&mut o, "    ", &format!(":root:root[data-palette=\"{}\"]", p.id), &role_decls(pick(r, Mode::Light)));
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
