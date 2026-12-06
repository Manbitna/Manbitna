//! Shared preparation for the generators: palettes resolved to concrete colours, neutral and
//! status values per mode, and the list of every generated file.

use crate::colour::{Rgb, parse_hex, to_hex};
use crate::derive::{Resolved, resolve, resolve_ink};
use crate::model::{Catalog, Mode, NEUTRAL_ORDER, Palette, SCRIM_ALPHA_DARK, SCRIM_ALPHA_LIGHT, STATUS_ORDER, STYLE_EXTRA_NEUTRALS, Style, Tokens};
use std::path::Path;

/// Everything a generator needs, computed once.
pub struct Context<'a> {
    pub cat: &'a Catalog,
    pub tokens: &'a Tokens,
    pub palettes: Vec<(&'a Palette, Resolved)>,
    pub ink: Resolved,
    /// Metrics of each typeface's first file, for the metric-matched fallback faces (012 R2);
    /// empty unless [`Context::load_font_metrics`] ran, so fixtures and goldens get none.
    pub font_metrics: std::collections::BTreeMap<String, crate::font::Metrics>,
    /// PostScript name of each font file by its `android_file` path, for `Tokens.swift`; filled
    /// by [`Context::load_font_metrics`] like `font_metrics`.
    pub postscript_names: std::collections::BTreeMap<String, String>,
}

/// Arabic and English names of the uncoloured "outside a school" palette.
pub const INK_ID: &str = "ink";
pub const INK_NAME_AR: &str = "حبر";
pub const INK_NAME_EN: &str = "Ink";

impl<'a> Context<'a> {
    pub fn new(cat: &'a Catalog, tokens: &'a Tokens) -> Result<Self, String> {
        let mut palettes = Vec::new();
        for p in &cat.palettes {
            palettes.push((p, resolve(p, cat, tokens)?));
        }
        Ok(Context { cat, tokens, palettes, ink: resolve_ink(cat, tokens)?, font_metrics: Default::default(), postscript_names: Default::default() })
    }

    /// Reads each typeface's first file (the subset TrueType the Android app ships, the same
    /// outlines and metrics as the web file) and every file's PostScript name. A missing file is
    /// skipped; a broken one is an error.
    pub fn load_font_metrics(&mut self, root: &Path) -> Result<(), String> {
        for t in &self.cat.typefaces {
            for (i, f) in t.files.iter().enumerate() {
                let Ok(bytes) = std::fs::read(root.join(&f.android_file)) else { continue };
                if i == 0 {
                    let m = crate::font::metrics(&bytes).map_err(|e| format!("{}: {e}", f.android_file))?;
                    self.font_metrics.insert(t.id.clone(), m);
                }
                let name = crate::gen_swift::postscript_name(&bytes).map_err(|e| format!("{}: {e}", f.android_file))?;
                self.postscript_names.insert(f.android_file.clone(), name);
            }
        }
        Ok(())
    }

    /// Neutral token values of the default style for one mode (see [`Context::style_neutrals`]).
    pub fn neutrals(&self, m: Mode) -> Result<Vec<(&'static str, String)>, String> {
        self.style_neutrals(self.cat.default_style()?, m)
    }

    /// Neutral token values of `style` for one mode: [`NEUTRAL_ORDER`] (the style's value where it
    /// sets one, `tokens.json` otherwise), then [`STYLE_EXTRA_NEUTRALS`]. `scrim` includes its
    /// opacity as an 8-digit `#RRGGBBAA`.
    pub fn style_neutrals(&self, style: &Style, m: Mode) -> Result<Vec<(&'static str, String)>, String> {
        NEUTRAL_ORDER
            .iter()
            .chain(STYLE_EXTRA_NEUTRALS.iter())
            .map(|&n| {
                let base = self.cat.neutral(self.tokens, style, n, m)?;
                let v = if n == "scrim" { with_alpha(base, if m == Mode::Light { SCRIM_ALPHA_LIGHT } else { SCRIM_ALPHA_DARK })? } else { base.to_string() };
                Ok((n, v))
            })
            .collect()
    }

    /// Status token values for one mode, in [`STATUS_ORDER`] (`unmarked` follows the default style's
    /// `stone`).
    pub fn status(&self, m: Mode) -> Result<Vec<(&'static str, String)>, String> {
        let style = self.cat.default_style()?;
        STATUS_ORDER.iter().map(|&n| Ok((n, self.cat.status_colour(self.tokens, style, n, m)?.to_string()))).collect()
    }
}

/// `#RRGGBB` plus an opacity as `#RRGGBBAA`.
pub fn with_alpha(hex: &str, alpha: f64) -> Result<String, String> {
    let rgb: Rgb = parse_hex(hex).ok_or_else(|| format!("{hex} is not #RRGGBB"))?;
    Ok(format!("{}{:02X}", to_hex(rgb), (alpha * 255.0).round() as u8))
}

/// `readex_pro` to `ReadexPro`.
pub fn camel(id: &str) -> String {
    id.split('_')
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect()
}

/// `body_strong` to `bodyStrong`.
pub fn lower_camel(id: &str) -> String {
    let c = camel(id);
    let mut ch = c.chars();
    ch.next().map(|f| f.to_lowercase().collect::<String>() + ch.as_str()).unwrap_or_default()
}

/// Repository-relative paths of the generated files that are not icons.
pub const CSS_PATH: &str = "static/css/tokens.css";
pub const RUST_PATH: &str = "crates/design/src/generated.rs";
pub const KOTLIN_PATH: &str = "android/app/src/main/java/com/manbitna/app/ui/theme/Tokens.kt";
pub const SWIFT_PATH: &str = "ios/Manbitna/UI/Theme/Tokens.swift";
/// Where the iOS app bundles the Android TTFs (byte for byte, same file names).
pub const IOS_FONT_DIR: &str = "ios/Manbitna/Resources/Fonts";

/// Every generated file as `(relative path, content)`.
pub fn generate_all(root: &Path, cat: &Catalog, tokens: &Tokens) -> Result<Vec<(String, String)>, String> {
    let mut ctx = Context::new(cat, tokens)?;
    ctx.load_font_metrics(root)?;
    let mut out = vec![
        (CSS_PATH.to_string(), crate::gen_css::generate(&ctx)?),
        (RUST_PATH.to_string(), crate::gen_rust::generate(&ctx)?),
        (KOTLIN_PATH.to_string(), crate::gen_kotlin::generate(&ctx)?),
        (SWIFT_PATH.to_string(), crate::gen_swift::generate(&ctx)?),
    ];
    out.extend(crate::gen_icons::generate(root, tokens)?);
    out.push(crate::gen_components_css::generate(root)?);
    Ok(out)
}

/// The iOS copies of the Android fonts as `(iOS relative path, Android relative path)`.
pub fn ios_fonts(cat: &Catalog) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for t in &cat.typefaces {
        for f in &t.files {
            let name = f.android_file.rsplit('/').next().unwrap_or(&f.android_file);
            out.push((format!("{IOS_FONT_DIR}/{name}"), f.android_file.clone()));
        }
    }
    out
}
