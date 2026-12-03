//! Typed view of `design/catalog.json` and `design/tokens.json` (shape: contracts/tokens.schema.json).
//!
//! Structs are deserialised only after the JSON passed schema validation (see `schema.rs`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Light,
    Dark,
}

impl Mode {
    pub const BOTH: [Mode; 2] = [Mode::Light, Mode::Dark];
    pub fn name(self) -> &'static str {
        match self {
            Mode::Light => "light",
            Mode::Dark => "dark",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Catalog {
    pub version: u32,
    pub palettes: Vec<Palette>,
    pub styles: Vec<Style>,
    pub default_style: String,
    pub typefaces: Vec<Typeface>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PaletteStatus {
    Offered,
    Retired,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Palette {
    pub id: String,
    pub name_ar: String,
    pub name_en: String,
    pub status: PaletteStatus,
    pub light: ModeColours,
    pub dark: ModeColours,
}

impl Palette {
    pub fn mode(&self, m: Mode) -> &ModeColours {
        match m {
            Mode::Light => &self.light,
            Mode::Dark => &self.dark,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ModeColours {
    pub main: String,
    pub second: String,
    pub second_ui: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Typeface {
    pub id: String,
    pub family: String,
    pub files: Vec<FontFile>,
}

/// One font file of a typeface: a variable file covers a weight range (`"400 700"`), a static
/// file one weight (`"600"`) (012 research R2).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct FontFile {
    pub weight: String,
    pub web_file: String,
    pub android_file: String,
}

impl FontFile {
    /// The lowest weight of the file (`"400 700"` gives 400).
    pub fn min_weight(&self) -> u32 {
        self.weight.split(' ').next().and_then(|w| w.parse().ok()).unwrap_or(400)
    }
    /// The highest weight of the file (`"400 700"` gives 700).
    pub fn max_weight(&self) -> u32 {
        self.weight.split(' ').next_back().and_then(|w| w.parse().ok()).unwrap_or(400)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StyleStatus {
    Offered,
    Preview,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Density {
    Comfortable,
    Compact,
}

impl Density {
    /// The factor applied to in-card spacing (`--mb-density`).
    pub fn factor(self) -> f64 {
        match self {
            Density::Comfortable => 1.0,
            Density::Compact => 0.75,
        }
    }
}

/// A school style (feature 012 research R1, data-model.md Style).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Style {
    pub id: String,
    pub name_ar: String,
    pub name_en: String,
    pub status: StyleStatus,
    pub neutrals: StyleNeutralModes,
    pub radius: StyleRadius,
    pub shadow: StyleShadows,
    pub density: Density,
    pub fonts: StyleFonts,
    pub lattice_opacity: ModeNumber,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct StyleNeutralModes {
    pub light: StyleNeutrals,
    pub dark: StyleNeutrals,
}

/// The neutral colours a style sets in one mode, in [`STYLE_NEUTRAL_ORDER`].
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct StyleNeutrals {
    pub bg: String,
    pub surface: String,
    pub raised: String,
    pub sunken: String,
    pub fg: String,
    pub fg2: String,
    pub stone: String,
    pub line: String,
    pub line_strong: String,
    pub rail: String,
    pub on_rail: String,
}

impl StyleNeutrals {
    pub fn get(&self, name: &str) -> Option<&str> {
        Some(match name {
            "bg" => &self.bg,
            "surface" => &self.surface,
            "raised" => &self.raised,
            "sunken" => &self.sunken,
            "fg" => &self.fg,
            "fg2" => &self.fg2,
            "stone" => &self.stone,
            "line" => &self.line,
            "line_strong" => &self.line_strong,
            "rail" => &self.rail,
            "on_rail" => &self.on_rail,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct StyleRadius {
    pub control: u32,
    pub card: u32,
    pub panel: u32,
    pub sheet: u32,
    pub pill: u32,
}

impl StyleRadius {
    /// `(name, px)` in emission order.
    pub fn all(&self) -> [(&'static str, u32); 5] {
        [("control", self.control), ("card", self.card), ("panel", self.panel), ("sheet", self.sheet), ("pill", self.pill)]
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct Shadow {
    pub css: String,
    pub elevation_dp: u32,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct StyleShadows {
    pub card: Shadow,
    pub raised: Shadow,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct StyleFonts {
    pub heading: String,
    pub ui: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct ModeNumber {
    pub light: f64,
    pub dark: f64,
}

impl ModeNumber {
    pub fn get(&self, m: Mode) -> f64 {
        match m {
            Mode::Light => self.light,
            Mode::Dark => self.dark,
        }
    }
}

impl Style {
    pub fn neutrals(&self, m: Mode) -> &StyleNeutrals {
        match m {
            Mode::Light => &self.neutrals.light,
            Mode::Dark => &self.neutrals.dark,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Pair {
    pub light: String,
    pub dark: String,
}

impl Pair {
    pub fn get(&self, m: Mode) -> &str {
        match m {
            Mode::Light => &self.light,
            Mode::Dark => &self.dark,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct TypeStep {
    pub size: u32,
    pub line: u32,
    pub weight: u32,
    #[serde(default)]
    pub web_only: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Motion {
    pub fast_ms: u32,
    pub base_ms: u32,
    pub ease: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Layout {
    pub breakpoints: BTreeMap<String, u32>,
    pub gutter: BTreeMap<String, u32>,
    pub max_width: BTreeMap<String, u32>,
    pub side_nav: u32,
    #[serde(default)]
    pub z: BTreeMap<String, u32>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Icon {
    pub name: String,
    pub mirror: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Tokens {
    pub version: u32,
    pub colour: BTreeMap<String, Pair>,
    pub status: BTreeMap<String, Pair>,
    #[serde(rename = "type")]
    pub type_scale: BTreeMap<String, TypeStep>,
    pub space: BTreeMap<String, u32>,
    pub radius: BTreeMap<String, u32>,
    pub control: BTreeMap<String, i64>,
    pub motion: Motion,
    pub layout: Layout,
    pub icons: Vec<Icon>,
}

/// Type scale tokens in the order generators emit them.
pub const TYPE_ORDER: [&str; 9] =
    ["hero", "display", "title", "heading", "body", "body_strong", "small", "caption", "mono"];

/// Status tokens in the order generators emit them (`unmarked` falls back to `stone`).
pub const STATUS_ORDER: [&str; 5] = ["present", "absent", "late", "excused", "unmarked"];

/// Neutral colour tokens in the order generators emit them.
pub const NEUTRAL_ORDER: [&str; 12] =
    ["bg", "surface", "raised", "fg", "fg2", "stone", "line", "ink", "on_main", "on_status", "scrim", "focus"];

/// Neutral colour tokens a style sets (they override `tokens.json` colours of the same name).
pub const STYLE_NEUTRAL_ORDER: [&str; 11] =
    ["bg", "surface", "raised", "sunken", "fg", "fg2", "stone", "line", "line_strong", "rail", "on_rail"];

/// Neutral tokens a style adds beyond [`NEUTRAL_ORDER`], emitted after them.
pub const STYLE_EXTRA_NEUTRALS: [&str; 4] = ["sunken", "line_strong", "rail", "on_rail"];

/// Typefaces that left the catalog on purpose in feature 012 (research R2): the `--previous`
/// stability check accepts their removal. Stored `schools.typeface` values stay (research R13).
pub const RETIRED_TYPEFACES: [&str; 2] = ["readex_pro", "rubik"];

/// Extra `control` keys the generators need beyond the schema's required ones.
pub const CONTROL_EXTRA: [&str; 6] = ["hair", "focus_width", "tab_indicator", "icon_sm", "icon_md", "icon_lg"];

/// Opacity of the scrim behind dialogs and sheets (data-model.md: 48% light, 60% dark).
pub const SCRIM_ALPHA_LIGHT: f64 = 0.48;
pub const SCRIM_ALPHA_DARK: f64 = 0.60;

/// Icon stroke width (data-model.md, Icon row). The schema has no field for it.
pub const ICON_STROKE: &str = "1.75";

impl Tokens {
    pub fn colour(&self, name: &str) -> Result<&Pair, String> {
        self.colour.get(name).ok_or_else(|| format!("tokens.json: colour.{name} is missing"))
    }

    /// A status colour; `unmarked` defaults to `stone` (data-model.md Status colours).
    pub fn status_colour(&self, name: &str) -> Result<&Pair, String> {
        match self.status.get(name) {
            Some(p) => Ok(p),
            None if name == "unmarked" => self.colour("stone"),
            None => Err(format!("tokens.json: status.{name} is missing")),
        }
    }

    pub fn control(&self, name: &str) -> Result<u32, String> {
        self.control
            .get(name)
            .map(|v| *v as u32)
            .ok_or_else(|| format!("tokens.json: control.{name} is missing"))
    }

    pub fn type_step(&self, name: &str) -> Result<&TypeStep, String> {
        self.type_scale.get(name).ok_or_else(|| format!("tokens.json: type.{name} is missing"))
    }

    /// Space steps sorted numerically (`"2"` before `"10"`).
    pub fn space_steps(&self) -> Vec<(u32, u32)> {
        let mut v: Vec<(u32, u32)> =
            self.space.iter().filter_map(|(k, val)| k.parse::<u32>().ok().map(|n| (n, *val))).collect();
        v.sort_unstable();
        v
    }

    /// Checks that everything the generators read exists. The schema alone does not guarantee
    /// `scrim`, `hero`, `mono`, the extra `control` keys or `layout.z`.
    pub fn check_generator_inputs(&self) -> Result<(), String> {
        let mut missing: Vec<String> = Vec::new();
        for n in NEUTRAL_ORDER {
            if !self.colour.contains_key(n) {
                missing.push(format!("colour.{n}"));
            }
        }
        // The accent of Manbitna's own screens (012 research R5).
        if !self.colour.contains_key("sand") {
            missing.push("colour.sand".to_string());
        }
        for n in TYPE_ORDER {
            if !self.type_scale.contains_key(n) {
                missing.push(format!("type.{n}"));
            }
        }
        for n in CONTROL_EXTRA {
            if !self.control.contains_key(n) {
                missing.push(format!("control.{n}"));
            }
        }
        for n in ["header", "sheet", "dialog", "toast"] {
            if !self.layout.z.contains_key(n) {
                missing.push(format!("layout.z.{n}"));
            }
        }
        if self.space_steps().is_empty() {
            missing.push("space.<n>".to_string());
        }
        if missing.is_empty() { Ok(()) } else { Err(format!("tokens.json lacks values the generators need: {}", missing.join(", "))) }
    }
}

impl Catalog {
    pub fn palette(&self, id: &str) -> Option<&Palette> {
        self.palettes.iter().find(|p| p.id == id)
    }

    pub fn style(&self, id: &str) -> Option<&Style> {
        self.styles.iter().find(|s| s.id == id)
    }

    pub fn typeface(&self, id: &str) -> Option<&Typeface> {
        self.typefaces.iter().find(|t| t.id == id)
    }

    /// The style every school renders until a school can choose (012 research R14).
    pub fn default_style(&self) -> Result<&Style, String> {
        self.style(&self.default_style).ok_or_else(|| format!("default_style `{}` is not in the catalog", self.default_style))
    }

    /// A neutral colour of `style` in mode `m`: the style's value when it sets one, otherwise
    /// `tokens.json` (`ink`, `on_main`, `on_status`, `scrim`, `focus`).
    pub fn neutral<'a>(&'a self, tokens: &'a Tokens, style: &'a Style, name: &str, m: Mode) -> Result<&'a str, String> {
        match style.neutrals(m).get(name) {
            Some(v) => Ok(v),
            None => Ok(tokens.colour(name)?.get(m)),
        }
    }

    /// A status colour of `style` in mode `m`; `unmarked` defaults to the style's `stone`
    /// (data-model.md Status colours).
    pub fn status_colour<'a>(&'a self, tokens: &'a Tokens, style: &'a Style, name: &str, m: Mode) -> Result<&'a str, String> {
        match tokens.status.get(name) {
            Some(p) => Ok(p.get(m)),
            None if name == "unmarked" => self.neutral(tokens, style, "stone", m),
            None => Err(format!("tokens.json: status.{name} is missing")),
        }
    }
}
