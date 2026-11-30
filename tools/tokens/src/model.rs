//! Typed view of `design/catalog.json` and `design/tokens.json` (shape: contracts/tokens.schema.json).
//!
//! Structs are deserialised only after the JSON passed schema validation (see `schema.rs`).

use serde::Deserialize;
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
    pub typefaces: Vec<Typeface>,
    pub default_typeface: String,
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

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Typeface {
    pub id: String,
    pub family: String,
    pub weights: Vec<u32>,
    pub web_file: String,
    pub android_file: String,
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
}
