//! The `/design` developer reference (feature 009 T027, T028, T030).
//!
//! Mounted only when `Config::design_reference` is true (devserver and staging, never production).
//! Query switches: `palette` (an id from the catalog; absent or empty means outside a school),
//! `style` (an offered style id, default `waha`) and `theme` (`light` | `dark`; absent follows the device).
//! An invalid value answers 400.
//!
//! The Arabic sample text in the templates is deliberate: this is a developer reference that is
//! never served in production, so it is outside the translation layer.

use std::collections::HashMap;

use askama::Template;
use axum::Router;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use design::{
    Colours, INK, NEUTRALS_DARK, NEUTRALS_LIGHT, Neutrals, PALETTES, Palette, STATUS_DARK,
    STATUS_LIGHT, Style,
};

use crate::Config;
use crate::assets::{self, Icon};
use crate::layout::Layout;

mod ui_pages;

/// The routes of the reference. Mounted by [`crate::router`].
pub fn routes() -> Router<Config> {
    Router::new()
        .route("/design", get(index))
        .route("/design/colours", get(colours))
        .route("/design/type", get(type_page))
        .route("/design/space", get(space))
        .route("/design/icons", get(icons))
        .merge(ui_pages::routes())
        .merge(crate::design_forms::routes())
}

// ---------------------------------------------------------------------------------------------
// Switches

/// The validated query switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switches {
    pub palette: Option<&'static str>,
    pub style: Style,
    pub theme: Option<&'static str>,
}

impl Switches {
    /// Parses and validates the query. Empty values count as absent.
    pub fn parse(query: &HashMap<String, String>) -> Result<Switches, String> {
        let get = |k: &str| query.get(k).map(String::as_str).filter(|v| !v.is_empty());
        let palette = match get("palette") {
            None => None,
            Some(id) => Some(
                PALETTES
                    .iter()
                    .find(|p| p.id == id)
                    .map(|p| p.id)
                    .ok_or_else(|| format!("unknown palette `{id}`"))?,
            ),
        };
        let style = match get("style") {
            None => design::DEFAULT_STYLE,
            Some(id) => Style::from_id(id)
                .filter(|s| s.offered())
                .ok_or_else(|| format!("unknown style `{id}`"))?,
        };
        let theme = match get("theme") {
            None => None,
            Some("light") => Some("light"),
            Some("dark") => Some("dark"),
            Some(other) => return Err(format!("unknown theme `{other}`")),
        };
        Ok(Switches {
            palette,
            style,
            theme,
        })
    }

    /// The query string that reproduces these switches (`""` when all are default).
    pub fn query(&self) -> String {
        let mut parts = Vec::new();
        if let Some(p) = self.palette {
            parts.push(format!("palette={p}"));
        }
        if self.style != design::DEFAULT_STYLE {
            parts.push(format!("style={}", self.style.id()));
        }
        if let Some(t) = self.theme {
            parts.push(format!("theme={t}"));
        }
        if parts.is_empty() {
            String::new()
        } else {
            format!("?{}", parts.join("&"))
        }
    }

    pub(crate) fn layout(&self, title: &str, nonce: String) -> Layout {
        let mut l = Layout::arabic(
            format!("{title} · مرجع التصميم"),
            nonce,
            "انتقل إلى المحتوى",
        );
        l.palette = self.palette;
        l.style = self.style.id();
        l.theme = self.theme;
        l
    }
}

/// One `<option>` of a switch.
pub struct Opt {
    pub value: String,
    pub label: String,
    pub selected: bool,
}

/// The switches form shown on every page (a plain GET form, so it works without JavaScript).
pub struct SwitchesView {
    pub action: &'static str,
    pub palettes: Vec<Opt>,
    pub styles: Vec<Opt>,
    pub themes: Vec<Opt>,
    pub query: String,
}

pub(crate) fn switches_view(action: &'static str, s: &Switches) -> SwitchesView {
    let mut palettes = vec![Opt {
        value: String::new(),
        label: "خارج المدارس (حبر)".into(),
        selected: s.palette.is_none(),
    }];
    palettes.extend(PALETTES.iter().map(|p| Opt {
        value: p.id.into(),
        label: format!("{} · {}", p.name_ar, p.name_en),
        selected: s.palette == Some(p.id),
    }));
    let styles = Style::ALL
        .iter()
        .filter(|t| t.offered())
        .map(|t| Opt {
            value: t.id().into(),
            label: format!("{} · {}", t.name_ar(), t.name_en()),
            selected: *t == s.style,
        })
        .collect();
    let themes = vec![
        Opt {
            value: String::new(),
            label: "حسب الجهاز".into(),
            selected: s.theme.is_none(),
        },
        Opt {
            value: "light".into(),
            label: "فاتح".into(),
            selected: s.theme == Some("light"),
        },
        Opt {
            value: "dark".into(),
            label: "داكن".into(),
            selected: s.theme == Some("dark"),
        },
    ];
    SwitchesView {
        action,
        palettes,
        styles,
        themes,
        query: s.query(),
    }
}

// ---------------------------------------------------------------------------------------------
// View models

/// A colour with its role name.
pub struct Swatch {
    pub role: &'static str,
    pub hex: String,
}

/// One contrast measurement.
pub struct ContrastRow {
    pub label: &'static str,
    pub ratio: String,
    pub need: &'static str,
    pub pass: bool,
}

/// One palette in one mode.
pub struct ModeView {
    pub id: &'static str,
    pub label: &'static str,
    pub bg: String,
    pub main: String,
    pub on_main: String,
    pub main_tint: String,
    pub main_text: String,
    pub second_ui: String,
    pub swatches: Vec<Swatch>,
    pub contrasts: Vec<ContrastRow>,
}

pub struct PaletteView {
    pub id: &'static str,
    pub name_ar: &'static str,
    pub name_en: &'static str,
    pub modes: Vec<ModeView>,
}

pub struct NeutralRow {
    pub name: &'static str,
    pub use_ar: &'static str,
    pub light: String,
    pub dark: String,
    pub light_ratio: Option<String>,
    pub dark_ratio: Option<String>,
}

pub struct StatusRow {
    pub id: &'static str,
    pub word: &'static str,
    pub icon: &'static str,
    pub light: String,
    pub dark: String,
    pub light_ratio: String,
    pub dark_ratio: String,
    pub light_bg: String,
    pub dark_bg: String,
    pub light_on: String,
    pub dark_on: String,
}

pub struct ColoursData {
    pub neutrals: Vec<NeutralRow>,
    pub statuses: Vec<StatusRow>,
    pub palettes: Vec<PaletteView>,
}

pub struct TypeRow {
    pub name: String,
    pub class: String,
    pub size: String,
    pub line: String,
    pub weight: String,
    pub use_ar: &'static str,
}

pub struct TypeData {
    pub scale: Vec<TypeRow>,
    pub faces: Vec<(&'static str, &'static str, &'static str)>,
}

/// A token name and value as written in `tokens.css`.
pub struct Kv {
    pub name: String,
    pub value: String,
    /// The value without its unit, for drawing (`16` from `16px`).
    pub number: String,
}

pub struct SpaceData {
    pub space: Vec<Kv>,
    pub radius: Vec<Kv>,
    pub lines: Vec<Kv>,
    pub icon_sizes: Vec<Kv>,
    pub motion: Vec<Kv>,
    pub layout: Vec<Kv>,
    pub layers: Vec<Kv>,
}

pub struct IconsData {
    pub icons: Vec<Icon>,
    pub mirrored: usize,
}

fn ratio(a: &str, b: &str) -> Option<String> {
    design::contrast_ratio(a, b).map(|r| format!("{r:.1}"))
}

fn six(hex: &str) -> String {
    // `scrim` is #RRGGBBAA; contrast is only meaningful on the opaque part.
    hex.chars().take(7).collect()
}

fn neutral_rows(l: &Neutrals, d: &Neutrals) -> Vec<NeutralRow> {
    let row = |name: &'static str,
               use_ar: &'static str,
               pick: fn(&Neutrals) -> &'static str,
               measured: bool| NeutralRow {
        name,
        use_ar,
        light: pick(l).into(),
        dark: pick(d).into(),
        light_ratio: measured.then(|| ratio(&six(pick(l)), l.bg)).flatten(),
        dark_ratio: measured.then(|| ratio(&six(pick(d)), d.bg)).flatten(),
    };
    vec![
        row("bg", "الصفحة", |n| n.bg, false),
        row(
            "surface",
            "أسطح هادئة وشرائط جانبية ورؤوس الجداول",
            |n| n.surface,
            false,
        ),
        row("raised", "الحوارات والأوراق السفلية", |n| n.raised, false),
        row("fg", "النص الأساسي", |n| n.fg, true),
        row("fg2", "النص الثانوي", |n| n.fg2, true),
        row(
            "stone",
            "حدود عناصر التحكم والأيقونات الخاملة",
            |n| n.stone,
            true,
        ),
        row("line", "الفواصل (زخرفية)", |n| n.line, false),
        row(
            "ink",
            "الإجراءات خارج المدرسة والأيقونة غير الملوّنة",
            |n| n.ink,
            true,
        ),
        row("on_main", "النص على اللون الرئيس", |n| n.on_main, false),
        row(
            "on_status",
            "النص والأيقونات على ألوان الحالات",
            |n| n.on_status,
            false,
        ),
        row("scrim", "الستار خلف الحوارات", |n| n.scrim, false),
        row("focus", "حلقة التركيز", |n| n.focus, true),
    ]
}

fn status_rows() -> Vec<StatusRow> {
    let row = |id: &'static str,
               word: &'static str,
               icon: &'static str,
               pick: fn(&design::StatusColours) -> &'static str| {
        let (l, d) = (pick(&STATUS_LIGHT), pick(&STATUS_DARK));
        // Filled statuses are judged by their on-status text; `unmarked` is a boundary on the page.
        let (lr, dr) = if id == "unmarked" {
            (ratio(l, NEUTRALS_LIGHT.bg), ratio(d, NEUTRALS_DARK.bg))
        } else {
            (
                ratio(NEUTRALS_LIGHT.on_status, l),
                ratio(NEUTRALS_DARK.on_status, d),
            )
        };
        StatusRow {
            id,
            word,
            icon,
            light: l.into(),
            dark: d.into(),
            light_ratio: lr.unwrap_or_default(),
            dark_ratio: dr.unwrap_or_default(),
            light_bg: NEUTRALS_LIGHT.bg.into(),
            dark_bg: NEUTRALS_DARK.bg.into(),
            light_on: NEUTRALS_LIGHT.on_status.into(),
            dark_on: NEUTRALS_DARK.on_status.into(),
        }
    };
    vec![
        row("present", "حاضر", "check", |s| s.present),
        row("absent", "غائب", "x", |s| s.absent),
        row("late", "متأخر", "clock", |s| s.late),
        row("excused", "غياب بعذر", "circle-minus", |s| {
            s.excused
        }),
        row("unmarked", "لم يُسجَّل", "circle-dashed", |s| {
            s.unmarked
        }),
    ]
}

fn mode_view(id: &'static str, label: &'static str, c: &Colours, n: &Neutrals) -> ModeView {
    let check = |label: &'static str, fg: &str, bg: &str, need: f64, need_label: &'static str| {
        let r = design::contrast_ratio(fg, bg).unwrap_or(0.0);
        ContrastRow {
            label,
            ratio: format!("{r:.1}"),
            need: need_label,
            pass: r >= need,
        }
    };
    let sw = |role: &'static str, hex: &str| Swatch {
        role,
        hex: hex.into(),
    };
    ModeView {
        id,
        label,
        bg: n.bg.into(),
        main: c.main.into(),
        on_main: c.on_main.into(),
        main_tint: c.main_tint.into(),
        main_text: c.main_text.into(),
        second_ui: c.second_ui.into(),
        swatches: vec![
            sw("main", c.main),
            sw("main_pressed", c.main_pressed),
            sw("main_tint", c.main_tint),
            sw("main_text", c.main_text),
            sw("second", c.second),
            sw("second_ui", c.second_ui),
            sw("on_main", c.on_main),
        ],
        contrasts: vec![
            check("النص على اللون الرئيس", c.on_main, c.main, 4.5, "4.5"),
            check("نص اللون الرئيس على الصفحة", c.main_text, n.bg, 4.5, "4.5"),
            check(
                "اللون الرئيس على الصفحة (حدود وأيقونات)",
                c.main,
                n.bg,
                3.0,
                "3",
            ),
            check(
                "اللون الثانوي على الصفحة (علامات صغيرة)",
                c.second_ui,
                n.bg,
                3.0,
                "3",
            ),
        ],
    }
}

fn palette_view(p: &'static Palette) -> PaletteView {
    PaletteView {
        id: p.id,
        name_ar: p.name_ar,
        name_en: p.name_en,
        modes: vec![
            mode_view("light", "الوضع الفاتح", &p.light, &NEUTRALS_LIGHT),
            mode_view("dark", "الوضع الداكن", &p.dark, &NEUTRALS_DARK),
        ],
    }
}

fn colours_data() -> ColoursData {
    let mut palettes = vec![palette_view(&INK)];
    palettes.extend(PALETTES.iter().map(palette_view));
    ColoursData {
        neutrals: neutral_rows(&NEUTRALS_LIGHT, &NEUTRALS_DARK),
        statuses: status_rows(),
        palettes,
    }
}

fn type_data() -> TypeData {
    let vars = assets::default_vars();
    let uses = [
        ("hero", "الموقع التعريفي فقط"),
        ("display", "عناوين الشاشات مثل «اليوم»"),
        ("title", "عناوين الأقسام والحوارات"),
        ("heading", "عناوين البطاقات والقوائم والإشعارات"),
        ("body", "النص المتصل"),
        ("body-strong", "الأسماء في القوائم وعناوين الأزرار"),
        ("small", "الأسطر الثانوية والبيانات الوصفية"),
        ("caption", "التسميات والأوقات ورؤوس الجداول"),
        ("mono", "الرموز والمعرّفات (لاتينية فقط)"),
    ];
    let scale = uses
        .iter()
        .map(|(name, use_ar)| TypeRow {
            name: (*name).into(),
            class: format!("t-{name}"),
            size: assets::var(&vars, &format!("{name}-size")),
            line: assets::var(&vars, &format!("{name}-line")),
            weight: assets::var(&vars, &format!("{name}-weight")),
            use_ar,
        })
        .collect();
    let faces = vec![
        ("heading", "Noto Kufi Arabic", "face-heading"),
        ("ui", "IBM Plex Sans Arabic", "face-ui"),
    ];
    TypeData { scale, faces }
}

fn kvs(vars: &[(String, String)], prefix: &str) -> Vec<Kv> {
    vars.iter()
        .filter_map(|(n, v)| {
            let rest = n.strip_prefix(prefix)?;
            Some(Kv {
                name: rest.to_string(),
                value: v.clone(),
                number: v
                    .trim_end_matches(|c: char| c.is_ascii_alphabetic())
                    .to_string(),
            })
        })
        .collect()
}

fn space_data() -> SpaceData {
    let v = assets::default_vars();
    let named = |names: &[&str]| -> Vec<Kv> {
        names
            .iter()
            .map(|n| {
                let value = assets::var(&v, n);
                Kv {
                    name: (*n).into(),
                    number: value
                        .trim_end_matches(|c: char| c.is_ascii_alphabetic())
                        .to_string(),
                    value,
                }
            })
            .collect()
    };
    SpaceData {
        space: kvs(&v, "space-"),
        radius: kvs(&v, "radius-"),
        lines: named(&["hair", "focus-width", "tab-indicator"]),
        icon_sizes: kvs(&v, "icon-"),
        motion: named(&["dur-fast", "dur-base", "ease"]),
        layout: named(&[
            "gutter",
            "content-max",
            "reading-max",
            "sidenav",
            "control",
            "control-lg",
            "target",
        ]),
        layers: kvs(&v, "z-"),
    }
}

fn icons_data() -> IconsData {
    let icons = assets::icons();
    let mirrored = icons.iter().filter(|i| i.mirror).count();
    IconsData { icons, mirrored }
}

// ---------------------------------------------------------------------------------------------
// Pages

#[derive(Template)]
#[template(path = "design/index.html")]
struct IndexPage {
    layout: Layout,
    sw: SwitchesView,
}

#[derive(Template)]
#[template(path = "design/colours.html")]
struct ColoursPage {
    layout: Layout,
    sw: SwitchesView,
    colours: ColoursData,
}

#[derive(Template)]
#[template(path = "design/type.html")]
struct TypePage {
    layout: Layout,
    sw: SwitchesView,
    typo: TypeData,
}

#[derive(Template)]
#[template(path = "design/space.html")]
struct SpacePage {
    layout: Layout,
    sw: SwitchesView,
    space: SpaceData,
}

#[derive(Template)]
#[template(path = "design/icons.html")]
struct IconsPage {
    layout: Layout,
    sw: SwitchesView,
    icons: IconsData,
}

pub(crate) fn page<T: Template>(
    t: Result<T, String>,
    render: impl FnOnce(T) -> askama::Result<String>,
) -> Response {
    match t {
        Err(msg) => (StatusCode::BAD_REQUEST, msg).into_response(),
        Ok(t) => match render(t) {
            Ok(html) => Html(html).into_response(),
            Err(e) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("template error: {e}"),
            )
                .into_response(),
        },
    }
}

pub(crate) fn parse(query: &HashMap<String, String>) -> Result<Switches, String> {
    Switches::parse(query)
}

async fn index(State(c): State<Config>, Query(q): Query<HashMap<String, String>>) -> Response {
    page(
        parse(&q).map(|s| IndexPage {
            layout: s.layout("الفهرس", (c.nonce)()),
            sw: switches_view("/design", &s),
        }),
        |t| t.render(),
    )
}

async fn colours(State(c): State<Config>, Query(q): Query<HashMap<String, String>>) -> Response {
    page(
        parse(&q).map(|s| ColoursPage {
            layout: s.layout("الألوان", (c.nonce)()),
            sw: switches_view("/design/colours", &s),
            colours: colours_data(),
        }),
        |t| t.render(),
    )
}

async fn type_page(State(c): State<Config>, Query(q): Query<HashMap<String, String>>) -> Response {
    page(
        parse(&q).map(|s| TypePage {
            layout: s.layout("الخط", (c.nonce)()),
            sw: switches_view("/design/type", &s),
            typo: type_data(),
        }),
        |t| t.render(),
    )
}

async fn space(State(c): State<Config>, Query(q): Query<HashMap<String, String>>) -> Response {
    page(
        parse(&q).map(|s| SpacePage {
            layout: s.layout("المسافات والأشكال", (c.nonce)()),
            sw: switches_view("/design/space", &s),
            space: space_data(),
        }),
        |t| t.render(),
    )
}

async fn icons(State(c): State<Config>, Query(q): Query<HashMap<String, String>>) -> Response {
    page(
        parse(&q).map(|s| IconsPage {
            layout: s.layout("الأيقونات", (c.nonce)()),
            sw: switches_view("/design/icons", &s),
            icons: icons_data(),
        }),
        |t| t.render(),
    )
}

// ---------------------------------------------------------------------------------------------
// Snapshot (T030)

/// Files the snapshot inlines. `devserver snapshot` reads them from `static/`.
pub struct SnapshotAssets {
    pub tokens_css: String,
    pub base_css: String,
    pub design_css: String,
    /// The generated bundle `static/css/components.css`.
    pub components_css: String,
    /// Base64 of `static/fonts/noto-kufi-arabic.woff2`.
    pub kufi_woff2_b64: String,
    /// Base64 of `static/fonts/plex-arabic-400.woff2`.
    pub plex400_woff2_b64: String,
    /// Base64 of `static/fonts/plex-arabic-600.woff2`.
    pub plex600_woff2_b64: String,
}

#[derive(Template)]
#[template(path = "design/snapshot.html")]
struct Snapshot<'a> {
    assets: &'a SnapshotAssets,
    sprite: &'static str,
    palettes: Vec<(&'static str, String)>,
    colours: ColoursData,
    typo: TypeData,
    space: SpaceData,
    icons: IconsData,
}

/// Renders the four foundation pages into one self-contained HTML file: CSS, fonts and icons
/// inline, plus a small inline script that switches palette and light/dark.
pub fn render_snapshot(assets: &SnapshotAssets) -> askama::Result<String> {
    Snapshot {
        assets,
        sprite: assets::SPRITE,
        palettes: PALETTES
            .iter()
            .map(|p| (p.id, format!("{} · {}", p.name_ar, p.name_en)))
            .collect(),
        colours: colours_data(),
        typo: type_data(),
        space: space_data(),
        icons: icons_data(),
    }
    .render()
}
