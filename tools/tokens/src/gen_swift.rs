//! Swift generator (feature 017 T007): `Tokens.swift` for the iPhone app.
//!
//! Same structure and camelCase names as `Tokens.kt`, inside one `public enum Tokens` namespace
//! (the Kotlin `Mb` prefix is dropped; `MbRadius` becomes `StyleRadius` and `MbElevation` becomes
//! `StyleElevation` because `Tokens.Radius` is the global radius object, and `Tokens.Type`
//! would read as a metatype so the type scale is `Tokens.TypeScale`). Colours are sRGB `Color`s,
//! type and space are points. Control and touch target heights are the Android dp values taken as
//! points, never below the iOS minimum touch target of 44 pt. Fonts are referenced by the
//! PostScript name read from each TTF's `name` table.
//!
//! Everything is a `static let` of a `Sendable` type, so the file compiles under Swift 6 strict
//! concurrency.

use crate::derive::Roles;
use crate::model::{Mode, PaletteStatus, StyleStatus, TYPE_ORDER};
use crate::outputs::{Context, INK_ID, INK_NAME_AR, INK_NAME_EN, lower_camel};
use std::fmt::Write;

/// The smallest tappable size on iOS (Apple Human Interface Guidelines), in points.
pub const IOS_MIN_TOUCH_TARGET: f64 = 44.0;

fn q(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// `#RRGGBB` or `#RRGGBBAA` as `hex(0xRRGGBB)` or `hex(0xRRGGBB, alpha: 0xAA)`.
pub fn color(hex: &str) -> String {
    let h = hex.trim_start_matches('#').to_uppercase();
    match h.len() {
        6 => format!("hex(0x{h})"),
        8 => format!("hex(0x{}, alpha: 0x{})", &h[..6], &h[6..8]),
        _ => format!("hex(0 /* invalid {hex} */)"),
    }
}

/// A number as a Swift floating-point literal (`16` becomes `16`, `0.22` stays `0.22`).
fn num(v: f64) -> String {
    format!("{v}")
}

fn float(s: &str) -> Result<String, String> {
    let v: f64 = s.trim().parse().map_err(|_| format!("`{s}` is not a number"))?;
    Ok(num(v))
}

/// `cubic-bezier(0.2, 0, 0, 1)` as `CubicBezier(0.2, 0, 0, 1)`.
fn easing(css: &str) -> Result<String, String> {
    let inner = css.trim().strip_prefix("cubic-bezier(").and_then(|s| s.strip_suffix(')')).ok_or_else(|| format!("motion.ease `{css}` is not cubic-bezier(...)"))?;
    let parts: Vec<&str> = inner.split(',').collect();
    if parts.len() != 4 {
        return Err(format!("motion.ease `{css}` needs four numbers"));
    }
    let f: Result<Vec<String>, String> = parts.iter().map(|p| float(p)).collect();
    Ok(format!("CubicBezier({})", f?.join(", ")))
}

/// The PostScript name (`name` ID 6) of a TrueType font, the string `Font.custom` takes.
pub fn postscript_name(font: &[u8]) -> Result<String, String> {
    let u16_at = |o: usize| font.get(o..o + 2).map(|b| usize::from(u16::from_be_bytes([b[0], b[1]])));
    let u32_at = |o: usize| font.get(o..o + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let n_tables = u16_at(4).ok_or("font too short")?;
    let table = (0..n_tables)
        .map(|i| 12 + i * 16)
        .find(|rec| font.get(*rec..rec + 4) == Some(b"name"))
        .and_then(|rec| u32_at(rec + 8))
        .ok_or("font has no name table")?;
    let count = u16_at(table + 2).ok_or("bad name table")?;
    let strings = table + u16_at(table + 4).ok_or("bad name table")?;
    for i in 0..count {
        let rec = table + 6 + i * 12;
        let (platform, name_id, len, off) = (u16_at(rec).ok_or("bad name record")?, u16_at(rec + 6).ok_or("bad name record")?, u16_at(rec + 8).ok_or("bad name record")?, u16_at(rec + 10).ok_or("bad name record")?);
        if name_id != 6 {
            continue;
        }
        let raw = font.get(strings + off..strings + off + len).ok_or("bad name string")?;
        return Ok(match platform {
            0 | 3 => String::from_utf16_lossy(&raw.chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect::<Vec<_>>()),
            _ => raw.iter().map(|b| *b as char).collect(),
        });
    }
    Err("font has no PostScript name".to_string())
}

fn palette_colors(r: &Roles, indent: &str) -> String {
    let fields = [
        ("main", &r.main),
        ("mainPressed", &r.main_pressed),
        ("mainTint", &r.main_tint),
        ("mainText", &r.main_text),
        ("second", &r.second),
        ("secondUi", &r.second_ui),
        ("onMain", &r.on_main),
    ];
    let mut s = String::from("PaletteColors(\n");
    for (i, (k, v)) in fields.iter().enumerate() {
        let _ = writeln!(s, "{indent}    {k}: {}{}", color(v), if i + 1 == fields.len() { "" } else { "," });
    }
    let _ = write!(s, "{indent})");
    s
}

fn palette(id: &str, ar: &str, en: &str, offered: bool, light: &Roles, dark: &Roles) -> String {
    let i = "            ";
    format!(
        "Palette(\n{i}id: {},\n{i}nameAr: {},\n{i}nameEn: {},\n{i}offered: {offered},\n{i}light: {},\n{i}dark: {}\n        )",
        q(id),
        q(ar),
        q(en),
        palette_colors(light, i),
        palette_colors(dark, i)
    )
}

/// A struct of `Color` fields with an initialiser Swift would otherwise only synthesise
/// internally (the structs are `public`, so the memberwise `init` is written out).
fn colors_struct(name: &str, doc: &str, fields: &[String]) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "    /// {doc}\n    public struct {name}: Sendable, Equatable {{");
    for f in fields {
        let _ = writeln!(s, "        public let {f}: Color");
    }
    let args: Vec<String> = fields.iter().map(|f| format!("{f}: Color")).collect();
    let _ = writeln!(s, "\n        public init({}) {{", args.join(", "));
    for f in fields {
        let _ = writeln!(s, "            self.{f} = {f}");
    }
    s.push_str("        }\n    }\n\n");
    s
}

const PRELUDE: &str = r#"    /// A text style: size and line height in points, weight 100 to 900.
    public struct TextToken: Sendable, Equatable {
        public let size: CGFloat
        public let lineHeight: CGFloat
        public let weight: Int

        public init(size: CGFloat, lineHeight: CGFloat, weight: Int) {
            self.size = size
            self.lineHeight = lineHeight
            self.weight = weight
        }

        public var fontWeight: Font.Weight {
            switch weight {
            case ..<150: .ultraLight
            case ..<250: .thin
            case ..<350: .light
            case ..<450: .regular
            case ..<550: .medium
            case ..<650: .semibold
            case ..<750: .bold
            case ..<850: .heavy
            default: .black
            }
        }
    }

    /// One bundled font file. `postScriptName` is what `Font.custom` takes; a variable file
    /// covers `minWeight` through `maxWeight`.
    public struct FontFile: Sendable, Equatable {
        public let fileName: String
        public let postScriptName: String
        public let minWeight: Int
        public let maxWeight: Int

        public init(fileName: String, postScriptName: String, minWeight: Int, maxWeight: Int) {
            self.fileName = fileName
            self.postScriptName = postScriptName
            self.minWeight = minWeight
            self.maxWeight = maxWeight
        }
    }

    /// A catalog typeface: its files and the font for a size and weight.
    public struct Typeface: Sendable, Equatable {
        public let id: String
        public let family: String
        public let files: [FontFile]

        public init(id: String, family: String, files: [FontFile]) {
            self.id = id
            self.family = family
            self.files = files
        }

        /// The file whose weight range holds `weight`, else the nearest one.
        public func file(weight: Int) -> FontFile {
            files.min { distance($0, weight) < distance($1, weight) } ?? files[0]
        }

        public func font(size: CGFloat, weight: Int) -> Font {
            let chosen = file(weight: weight)
            let variable = chosen.minWeight != chosen.maxWeight
            let base = Font.custom(chosen.postScriptName, size: size)
            return variable ? base.weight(TextToken(size: size, lineHeight: size, weight: weight).fontWeight) : base
        }

        private func distance(_ f: FontFile, _ weight: Int) -> Int {
            weight < f.minWeight ? f.minWeight - weight : max(0, weight - f.maxWeight)
        }
    }

    /// A cubic Bézier easing curve (the CSS `cubic-bezier` control points).
    public struct CubicBezier: Sendable, Equatable {
        public let x1: Double
        public let y1: Double
        public let x2: Double
        public let y2: Double

        public init(_ x1: Double, _ y1: Double, _ x2: Double, _ y2: Double) {
            self.x1 = x1
            self.y1 = y1
            self.x2 = x2
            self.y2 = y2
        }

        public func animation(duration: Double) -> Animation {
            .timingCurve(x1, y1, x2, y2, duration: duration)
        }
    }

    public struct StyleRadius: Sendable, Equatable {
        public let control: CGFloat
        public let card: CGFloat
        public let panel: CGFloat
        public let sheet: CGFloat
        public let pill: CGFloat

        public init(control: CGFloat, card: CGFloat, panel: CGFloat, sheet: CGFloat, pill: CGFloat) {
            self.control = control
            self.card = card
            self.panel = panel
            self.sheet = sheet
            self.pill = pill
        }
    }

    public struct StyleElevation: Sendable, Equatable {
        public let card: CGFloat
        public let raised: CGFloat

        public init(card: CGFloat, raised: CGFloat) {
            self.card = card
            self.raised = raised
        }
    }

    public struct PaletteColors: Sendable, Equatable {
        public let main: Color
        public let mainPressed: Color
        public let mainTint: Color
        public let mainText: Color
        public let second: Color
        public let secondUi: Color
        public let onMain: Color

        public init(main: Color, mainPressed: Color, mainTint: Color, mainText: Color, second: Color, secondUi: Color, onMain: Color) {
            self.main = main
            self.mainPressed = mainPressed
            self.mainTint = mainTint
            self.mainText = mainText
            self.second = second
            self.secondUi = secondUi
            self.onMain = onMain
        }
    }

    public struct Palette: Sendable, Equatable, Identifiable {
        public let id: String
        public let nameAr: String
        public let nameEn: String
        public let offered: Bool
        public let light: PaletteColors
        public let dark: PaletteColors

        public init(id: String, nameAr: String, nameEn: String, offered: Bool, light: PaletteColors, dark: PaletteColors) {
            self.id = id
            self.nameAr = nameAr
            self.nameEn = nameEn
            self.offered = offered
            self.light = light
            self.dark = dark
        }
    }

"#;

pub fn generate(ctx: &Context) -> Result<String, String> {
    let t = ctx.tokens;
    let mut o = String::new();
    o.push_str("// GENERATED by tools/tokens — do not edit. Source: design/tokens.json, design/catalog.json\n");
    o.push_str("// swiftlint:disable all\n\nimport SwiftUI\n\n");
    o.push_str("/// 0xRRGGBB plus an optional 0xAA opacity, in sRGB.\nprivate func hex(_ rgb: UInt32, alpha: UInt32 = 0xFF) -> Color {\n    Color(\n        red: Double((rgb >> 16) & 0xFF) / 255,\n        green: Double((rgb >> 8) & 0xFF) / 255,\n        blue: Double(rgb & 0xFF) / 255,\n        opacity: Double(alpha) / 255\n    )\n}\n\n");
    o.push_str("/// The design tokens of feature 009, shared with the web and Android clients (same names as `Tokens.kt`).\n");
    o.push_str("public enum Tokens {\n");
    o.push_str(PRELUDE);

    let neutral_names: Vec<String> = ctx.neutrals(Mode::Light)?.iter().map(|(n, _)| lower_camel(n)).collect();
    o.push_str(&colors_struct("Neutrals", "Neutral colours of one mode. `scrim` carries its opacity.", &neutral_names));
    let status_names: Vec<String> = ctx.status(Mode::Light)?.iter().map(|(n, _)| (*n).to_string()).collect();
    o.push_str(&colors_struct("StatusColors", "Attendance status colours of one mode.", &status_names));

    // Typefaces (012 research R2): one Typeface per catalog typeface, from Resources/Fonts.
    o.push_str("    /// Catalog typefaces (generated from `design/catalog.json`); the files are registered in `UIAppFonts`.\n    public enum Fonts {\n");
    for tf in &ctx.cat.typefaces {
        let _ = writeln!(o, "        public static let {} = Typeface(\n            id: {},\n            family: {},\n            files: [", lower_camel(&tf.id), q(&tf.id), q(&tf.family));
        for f in &tf.files {
            let name = ctx.postscript_names.get(&f.android_file).ok_or_else(|| format!("{}: font file not read; the PostScript name is unknown", f.android_file))?;
            let file = f.android_file.rsplit('/').next().unwrap_or(&f.android_file);
            let _ = writeln!(o, "                FontFile(fileName: {}, postScriptName: {}, minWeight: {}, maxWeight: {}),", q(file), q(name), f.min_weight(), f.max_weight());
        }
        o.push_str("            ]\n        )\n");
    }
    o.push_str("    }\n\n");

    // Styles (012 research R1).
    o.push_str("    /// A school style: neutrals, shape, elevation, type families, lattice strength (feature 012).\n");
    o.push_str("    public struct Style: Sendable, Equatable, Identifiable {\n");
    for (f, ty) in [
        ("id", "String"),
        ("nameAr", "String"),
        ("nameEn", "String"),
        ("offered", "Bool"),
        ("neutralsLight", "Neutrals"),
        ("neutralsDark", "Neutrals"),
        ("radius", "StyleRadius"),
        ("elevation", "StyleElevation"),
        ("headingFamily", "Typeface"),
        ("uiFamily", "Typeface"),
        ("latticeAlphaLight", "Double"),
        ("latticeAlphaDark", "Double"),
    ] {
        let _ = writeln!(o, "        public let {f}: {ty}");
    }
    o.push_str("        /// Factor on in-card spacing: 1 comfortable, 0.75 compact.\n        public let density: Double\n\n");
    o.push_str("        public func latticeAlpha(dark: Bool) -> Double { dark ? latticeAlphaDark : latticeAlphaLight }\n\n");
    for st in &ctx.cat.styles {
        let _ = writeln!(o, "        public static let {} = Style(", lower_camel(&st.id));
        let _ = writeln!(o, "            id: {},\n            nameAr: {},\n            nameEn: {},\n            offered: {},", q(&st.id), q(&st.name_ar), q(&st.name_en), st.status == StyleStatus::Offered);
        for (m, name) in [(Mode::Light, "neutralsLight"), (Mode::Dark, "neutralsDark")] {
            let _ = writeln!(o, "            {name}: Neutrals(");
            let vals = ctx.style_neutrals(st, m)?;
            for (i, (k, v)) in vals.iter().enumerate() {
                let _ = writeln!(o, "                {}: {}{}", lower_camel(k), color(v), if i + 1 == vals.len() { "" } else { "," });
            }
            o.push_str("            ),\n");
        }
        let r = &st.radius;
        let _ = writeln!(o, "            radius: StyleRadius(control: {}, card: {}, panel: {}, sheet: {}, pill: {}),", r.control, r.card, r.panel, r.sheet, r.pill);
        let _ = writeln!(o, "            elevation: StyleElevation(card: {}, raised: {}),", st.shadow.card.elevation_dp, st.shadow.raised.elevation_dp);
        for (k, id) in [("headingFamily", &st.fonts.heading), ("uiFamily", &st.fonts.ui)] {
            if ctx.cat.typeface(id).is_none() {
                return Err(format!("style {}: typeface `{id}` is not in the catalog", st.id));
            }
            let _ = writeln!(o, "            {k}: Fonts.{},", lower_camel(id));
        }
        let _ = writeln!(o, "            latticeAlphaLight: {},\n            latticeAlphaDark: {},", num(st.lattice_opacity.light), num(st.lattice_opacity.dark));
        let _ = writeln!(o, "            density: {}\n        )\n", num(st.density.factor()));
    }
    let all: Vec<String> = ctx.cat.styles.iter().map(|s| lower_camel(&s.id)).collect();
    let _ = writeln!(o, "        public static let all: [Style] = [{}]\n", all.join(", "));
    let default = ctx.cat.default_style()?;
    let _ = writeln!(o, "        /// The style every school renders until a school can choose (012 research R14).\n        public static let `default` = {}\n\n        public static func fromId(_ id: String?) -> Style? {{\n            all.first {{ $0.id == id }}\n        }}\n    }}\n", lower_camel(&default.id));

    o.push_str("    public static let palettes: [Palette] = [\n");
    for (p, r) in &ctx.palettes {
        let _ = writeln!(o, "        {},", palette(&p.id, &p.name_ar, &p.name_en, p.status == PaletteStatus::Offered, &r.light, &r.dark));
    }
    o.push_str("    ]\n\n");
    o.push_str("    public static func palette(_ id: String?) -> Palette? {\n        palettes.first { $0.id == id }\n    }\n\n");
    let _ = writeln!(o, "    /// Outside a school every role resolves to ink.\n    public static let inkPalette = {}\n", palette(INK_ID, INK_NAME_AR, INK_NAME_EN, false, &ctx.ink.light, &ctx.ink.dark));

    for (m, name) in [(Mode::Light, "neutralsLight"), (Mode::Dark, "neutralsDark")] {
        let _ = writeln!(o, "    public static let {name} = Neutrals(");
        let vals = ctx.neutrals(m)?;
        for (i, (n, v)) in vals.iter().enumerate() {
            let _ = writeln!(o, "        {}: {}{}", lower_camel(n), color(v), if i + 1 == vals.len() { "" } else { "," });
        }
        o.push_str("    )\n\n");
    }
    for (m, name) in [(Mode::Light, "statusLight"), (Mode::Dark, "statusDark")] {
        let _ = writeln!(o, "    public static let {name} = StatusColors(");
        let vals = ctx.status(m)?;
        for (i, (n, v)) in vals.iter().enumerate() {
            let _ = writeln!(o, "        {n}: {}{}", color(v), if i + 1 == vals.len() { "" } else { "," });
        }
        o.push_str("    )\n\n");
    }

    // Type scale: points, line heights scale with the text.
    o.push_str("    /// The type scale (`Tokens.Type` in Kotlin; `Type` would read as a metatype in Swift).\n    public enum TypeScale {\n");
    for name in TYPE_ORDER {
        let s = t.type_step(name)?;
        let _ = writeln!(o, "        public static let {} = TextToken(size: {}, lineHeight: {}, weight: {})", lower_camel(name), s.size, s.line, s.weight);
    }
    o.push_str("    }\n\n    public enum Space {\n");
    for (n, v) in t.space_steps() {
        let _ = writeln!(o, "        public static let s{n}: CGFloat = {v}");
    }
    o.push_str("    }\n\n    public enum Size {\n");
    let touch = f64::from(t.control("target_android")?).max(IOS_MIN_TOUCH_TARGET);
    for (name, v) in [
        ("control", t.control("height_android")?.to_string()),
        ("controlLg", t.control("height_lg")?.to_string()),
        ("touchTarget", num(touch)),
        ("iconSm", t.control("icon_sm")?.to_string()),
        ("iconMd", t.control("icon_md")?.to_string()),
        ("iconLg", t.control("icon_lg")?.to_string()),
        ("hair", t.control("hair")?.to_string()),
        ("focusRing", t.control("focus_width")?.to_string()),
        ("tabIndicator", t.control("tab_indicator")?.to_string()),
    ] {
        let _ = writeln!(o, "        public static let {name}: CGFloat = {v}");
    }
    o.push_str("    }\n\n    public enum Radius {\n");
    for name in ["control", "panel", "pill"] {
        let v = t.radius.get(name).ok_or_else(|| format!("radius.{name} missing"))?;
        let _ = writeln!(o, "        public static let {name}: CGFloat = {v}");
    }
    o.push_str("    }\n\n    public enum Motion {\n");
    let _ = writeln!(o, "        public static let fastMs = {}", t.motion.fast_ms);
    let _ = writeln!(o, "        public static let baseMs = {}", t.motion.base_ms);
    let _ = writeln!(o, "        public static let ease = {}", easing(&t.motion.ease)?);
    o.push_str("    }\n}\n");
    Ok(o)
}
