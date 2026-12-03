//! The `/design` component pages for the brand, actions, inputs, choices, date and branding
//! groups, and the school-look page (feature 009 T041, T063; routes under `/design`).
//!
//! Same rules as [`crate::design`]: developer reference, never served in production, so the
//! Arabic sample text in the templates is deliberate and outside the translation layer.
//! The query switches `palette`, `style` and `theme` apply to every page; no palette means
//! outside a school (ink).

use std::collections::HashMap;

use askama::Template;
use axum::Router;
use axum::extract::{Query, State};
use axum::response::Response;
use axum::routing::get;
use design::{PALETTES, Palette};

use crate::Config;
use crate::design::{SwitchesView, page, parse, switches_view};
use crate::layout::Layout;
use crate::ui_forms::{BrandingPicker, BrandingText, Choice, DateCfg};

/// The routes of these pages. Merged by [`crate::design::routes`].
pub fn routes() -> Router<Config> {
    Router::new()
        .route("/design/school", get(school))
        .route("/design/components/brand", get(brand))
        .route("/design/components/actions", get(actions))
        .route("/design/components/inputs", get(inputs))
        .route("/design/components/choices", get(choices))
        .route("/design/components/date", get(date))
        .route("/design/components/branding", get(branding))
}

// ---------------------------------------------------------------------------------------------
// Sample data (fictional; Arabic text is deliberate here)

fn grades() -> Vec<Choice> {
    vec![
        Choice::new("", "اختر الصف"),
        Choice::new("g1", "الصف الأول"),
        Choice::new("g2", "الصف الثاني"),
        Choice::new("g3", "الصف الثالث"),
        Choice::new("g4", "الصف الرابع"),
        Choice::new("g5", "الصف الخامس"),
    ]
}

fn payers() -> Vec<Choice> {
    vec![
        Choice::new("father", "الأب").hint("يُرسَل الإيصال إلى بريده"),
        Choice::new("mother", "الأم"),
        Choice::new("guardian", "وليّ آخر"),
        Choice::new("none", "غير متاح").disabled(),
    ]
}

fn views() -> Vec<Choice> {
    vec![
        Choice::new("day", "اليوم"),
        Choice::new("week", "الأسبوع"),
        Choice::new("month", "الشهر"),
    ]
}

fn date_labels(mut cfg: DateCfg) -> DateCfg {
    cfg.open_label = "فتح التقويم".into();
    cfg.prev_label = "الشهر السابق".into();
    cfg.next_label = "الشهر التالي".into();
    cfg.close_label = "إغلاق".into();
    cfg.to_label = "إلى تاريخ".into();
    cfg
}

/// A school in Algeria: weekend Friday and Saturday, the week starts on Sunday, both calendars,
/// Maghreb month names, Western digits.
fn cfg_algeria() -> DateCfg {
    date_labels(DateCfg {
        weekend: "5,6".into(),
        first_day: 0,
        calendar: "both",
        month_locale: "ar-DZ".into(),
        digits: "latn",
        open_label: String::new(),
        prev_label: String::new(),
        next_label: String::new(),
        close_label: String::new(),
        to_label: String::new(),
    })
}

/// A second school: weekend Thursday and Friday, the week starts on Saturday, Hijri only,
/// Mashriqi month names, Arabic-Indic digits.
fn cfg_second() -> DateCfg {
    date_labels(DateCfg {
        weekend: "4,5".into(),
        first_day: 6,
        calendar: "hijri",
        month_locale: "ar-SA".into(),
        digits: "arab",
        open_label: String::new(),
        prev_label: String::new(),
        next_label: String::new(),
        close_label: String::new(),
        to_label: String::new(),
    })
}

fn branding_text() -> BrandingText {
    BrandingText {
        palette_legend: "اللوحة اللونية".into(),
        style_legend: "النمط".into(),
        preview_label: "معاينة".into(),
        school_name: "مدرسة الفجر".into(),
        school_role: "المدير · أمين بن علي".into(),
        button: "تأكيد الاطّلاع".into(),
        chip: "حاضر".into(),
        notice: "إعلان جديد من الإدارة".into(),
        save: "حفظ".into(),
    }
}

// ---------------------------------------------------------------------------------------------
// Pages

#[derive(Template)]
#[template(path = "design/school.html")]
struct SchoolPage {
    layout: Layout,
    sw: SwitchesView,
}

#[derive(Template)]
#[template(path = "design/components/brand.html")]
struct BrandPage {
    layout: Layout,
    sw: SwitchesView,
    palettes: Vec<&'static Palette>,
}

#[derive(Template)]
#[template(path = "design/components/actions.html")]
struct ActionsPage {
    layout: Layout,
    sw: SwitchesView,
}

#[derive(Template)]
#[template(path = "design/components/inputs.html")]
struct InputsPage {
    layout: Layout,
    sw: SwitchesView,
    grades: Vec<Choice>,
}

#[derive(Template)]
#[template(path = "design/components/choices.html")]
struct ChoicesPage {
    layout: Layout,
    sw: SwitchesView,
    payers: Vec<Choice>,
    views: Vec<Choice>,
}

#[derive(Template)]
#[template(path = "design/components/date.html")]
struct DatePage {
    layout: Layout,
    sw: SwitchesView,
    algeria: DateCfg,
    second: DateCfg,
}

#[derive(Template)]
#[template(path = "design/components/branding.html")]
struct BrandingPage {
    layout: Layout,
    sw: SwitchesView,
    current: BrandingPicker,
    fresh: BrandingPicker,
}

type Q = Query<HashMap<String, String>>;

async fn school(State(c): State<Config>, Query(q): Q) -> Response {
    page(
        parse(&q).map(|s| SchoolPage {
            layout: s.layout("هوية المدرسة", (c.nonce)()),
            sw: switches_view("/design/school", &s),
        }),
        |t| t.render(),
    )
}

async fn brand(State(c): State<Config>, Query(q): Q) -> Response {
    page(
        parse(&q).map(|s| BrandPage {
            layout: s.layout("الشعار", (c.nonce)()),
            sw: switches_view("/design/components/brand", &s),
            palettes: PALETTES.iter().collect(),
        }),
        |t| t.render(),
    )
}

async fn actions(State(c): State<Config>, Query(q): Q) -> Response {
    page(
        parse(&q).map(|s| ActionsPage {
            layout: s.layout("الأزرار والروابط", (c.nonce)()),
            sw: switches_view("/design/components/actions", &s),
        }),
        |t| t.render(),
    )
}

async fn inputs(State(c): State<Config>, Query(q): Q) -> Response {
    page(
        parse(&q).map(|s| InputsPage {
            layout: s.layout("حقول الإدخال", (c.nonce)()),
            sw: switches_view("/design/components/inputs", &s),
            grades: grades(),
        }),
        |t| t.render(),
    )
}

async fn choices(State(c): State<Config>, Query(q): Q) -> Response {
    page(
        parse(&q).map(|s| ChoicesPage {
            layout: s.layout("عناصر الاختيار", (c.nonce)()),
            sw: switches_view("/design/components/choices", &s),
            payers: payers(),
            views: views(),
        }),
        |t| t.render(),
    )
}

async fn date(State(c): State<Config>, Query(q): Q) -> Response {
    page(
        parse(&q).map(|s| DatePage {
            layout: s.layout("منتقي التاريخ", (c.nonce)()),
            sw: switches_view("/design/components/date", &s),
            algeria: cfg_algeria(),
            second: cfg_second(),
        }),
        |t| t.render(),
    )
}

async fn branding(State(c): State<Config>, Query(q): Q) -> Response {
    page(
        parse(&q).map(|s| {
            // The picker shows the page's palette as the school's current one; with no palette
            // (outside a school) nothing is selected yet.
            let mut current = BrandingPicker::new(
                "/design/components/branding",
                &PALETTES,
                s.palette,
                s.style,
                branding_text(),
            );
            let mut fresh = BrandingPicker::new(
                "/design/components/branding",
                &PALETTES,
                None,
                design::DEFAULT_STYLE,
                branding_text(),
            );
            // The reference saves through the query switches instead of a POST.
            current.method = "get";
            fresh.method = "get";
            BrandingPage {
                layout: s.layout("اختيار هوية المدرسة", (c.nonce)()),
                sw: switches_view("/design/components/branding", &s),
                current,
                fresh,
            }
        }),
        |t| t.render(),
    )
}
