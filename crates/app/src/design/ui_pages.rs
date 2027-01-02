//! `/design/components/<group>` pages for the attendance, navigation, content, messages and
//! feedback groups (feature 009 T063, web half).
//!
//! Like the rest of `/design`, the Arabic sample text here and in the templates is deliberate: the
//! reference is a developer tool that is never served in production, so it is outside the
//! translation layer. Real screens fill the same structs from the Fluent catalog.

use std::collections::HashMap;

use askama::Template;
use axum::Router;
use axum::extract::{Query, State};
use axum::response::Response;
use axum::routing::get;

use super::{SwitchesView, page, parse, switches_view};
use crate::Config;
use crate::data_view::{Action, Bulk, DataView, DvColumn, Empty, Filter, Row, RowActions, ViewTab};
use crate::layout::Layout;
use arabic::bidi::lrm_after_digit_groups;
use arabic::digits::{DigitSystem, format_grouped, localise_digits};

use crate::ui::{
    AttendanceWords, Cell, Column, Detail, DocTotal, DocumentData, HeaderAction, Membership,
    Message, NavItem, NoticeDetail, NoticeItem, Stat, Switcher, Tab, TableRow, badge_text,
};
use crate::ui_forms::Choice;

/// The routes of this module, merged into the `/design` router.
pub fn routes() -> Router<Config> {
    Router::new()
        .route("/design/components/attendance", get(attendance))
        .route("/design/components/navigation", get(navigation))
        .route("/design/components/content", get(content))
        .route("/design/components/messages", get(messages))
        .route("/design/components/feedback", get(feedback))
        .route("/design/components/document", get(document))
        .route("/design/components/data-view", get(data_view))
        .route("/design/style", get(style))
}

fn s(v: &str) -> String {
    v.to_string()
}

// ---------------------------------------------------------------------------------------------
// Sample data (fictional names only)

fn words() -> AttendanceWords {
    AttendanceWords {
        present: s("حاضر"),
        absent: s("غائب"),
        late: s("متأخر"),
        excused: s("بعذر"),
        unmarked: s("لم يُسجَّل"),
    }
}

/// One pupil row of the register sample.
pub struct Pupil {
    pub id: &'static str,
    pub name: &'static str,
    pub mark: &'static str,
    pub legend: String,
    pub disabled: bool,
}

fn pupil(id: &'static str, name: &'static str, mark: &'static str, disabled: bool) -> Pupil {
    let word = match mark {
        "present" => "حاضر",
        "absent" => "غائب",
        "late" => "متأخر",
        "excused" => "بعذر",
        _ => "لم يُسجَّل",
    };
    Pupil {
        id,
        name,
        mark,
        legend: format!("{name}، الحضور: {word}"),
        disabled,
    }
}

fn nav_items(current: usize) -> Vec<NavItem> {
    let item = |i: usize, label: &str, href: &str, icon: &str, badge: &str, badge_label: &str| {
        NavItem {
            label: s(label),
            href: s(href),
            icon: s(icon),
            badge: s(badge),
            badge_label: s(badge_label),
            badge_src: String::new(),
            slot: String::new(),
            current: i == current,
        }
    };
    vec![
        item(0, "اليوم", "#today", "house", "", ""),
        item(1, "الحضور", "#register", "clipboard-check", "", ""),
        item(2, "الإشعارات", "#notices", "bell", "", ""),
        item(3, "الرسائل", "#messages", "message-circle", &badge_text(3), "الرسائل، 3 غير مقروءة"),
        item(4, "حسابي", "#account", "user", "", ""),
    ]
}

fn switcher() -> Switcher {
    Switcher {
        id: s("switcher"),
        title: s("تبديل الحساب"),
        close_label: s("إغلاق"),
        current_label: s("الحالي"),
        memberships: vec![
            Membership {
                school: s("مدرسة النور الأهلية"),
                role: s("معلّمة"),
                person: s("سلمى بن يوسف"),
                href: s("#teacher"),
                current: true,
            },
            Membership {
                school: s("مدرسة النور الأهلية"),
                role: s("وليّة أمر"),
                person: s("سلمى بن يوسف"),
                href: s("#guardian"),
                current: false,
            },
            Membership {
                school: s("أكاديمية الأفق"),
                role: s("وليّة أمر"),
                person: s("سلمى بن يوسف"),
                href: s("#other-school"),
                current: false,
            },
        ],
        me_label: String::new(),
        me_href: String::new(),
        account_label: s("حسابي"),
        account_href: s("#account"),
        signout_label: s("تسجيل الخروج"),
        signout_href: s("#signout"),
        endorsement: s("منبتنا"),
    }
}

fn tabs() -> Vec<Tab> {
    let t = |label: &str, selected: bool, badge: &str| Tab {
        label: s(label),
        href: s("#tabs"),
        selected,
        badge: s(badge),
    };
    vec![
        t("أمين", true, ""),
        t("ليلى", false, "2"),
        t("يوسف", false, ""),
        t("الحضور", false, ""),
        t("الرسوم", false, ""),
        t("الإشعارات", false, "5"),
        t("الملف الشخصي", false, ""),
        t("الوثائق", false, ""),
    ]
}

fn table_columns(sort: &str) -> Vec<Column> {
    let col = |label: &str, key: &str, numeric: bool| Column {
        label: s(label),
        href: if key.is_empty() {
            String::new()
        } else {
            format!("#sort-{key}")
        },
        sort: if key.is_empty() {
            String::new()
        } else if key == sort {
            s("ascending")
        } else {
            s("none")
        },
        numeric,
    };
    vec![
        col("رقم القيد", "id", false),
        col("الاسم", "name", false),
        col("المجموعة", "group", false),
        col("الرصيد (دج)", "balance", true),
        col("ملاحظات", "", false),
    ]
}

fn table_rows() -> Vec<TableRow> {
    let cell = |t: &str, ltr: bool| Cell { text: s(t), ltr, ..Cell::default() };
    let row = |id: &str, name: &str, group: &str, balance: &str, note: &str, selected: bool| {
        TableRow {
            cells: vec![
                cell(id, true),
                cell(name, false),
                cell(group, false),
                cell(balance, true),
                cell(note, false),
            ],
            selected,
            select_label: format!("تحديد {name}"),
            ..TableRow::default()
        }
    };
    vec![
        row("S-2041", "أمين بن علي", "الصف الأول أ", "12 500", "", false),
        row("S-2042", "ليلى مرابط", "الصف الأول أ", "0", "مدفوع", true),
        row("S-2043", "يوسف حداد", "الصف الثاني ب", "27 000", "قسط متأخر", false),
        row("S-2044", "مريم قاسمي", "الصف الثاني ب", "6 250", "", false),
        row("S-2045", "إبراهيم بوعلام", "الصف الثالث أ", "0", "", false),
        row("S-2046", "نور الهدى سعدي", "الصف الثالث أ", "18 900", "", false),
    ]
}

fn details() -> Vec<Detail> {
    let d = |label: &str, value: &str, ltr: bool| Detail {
        label: s(label),
        value: s(value),
        ltr,
    };
    vec![
        d("الاسم", "أمين بن علي", false),
        d("رقم القيد", "S-2041", true),
        d("المجموعة", "الصف الأول أ", false),
        d("هاتف ولي الأمر", "+213 555 01 02 03", true),
        d("البريد الإلكتروني", "parent@example.com", true),
        d("تاريخ الالتحاق", "15 سبتمبر 2026", false),
    ]
}

fn notice_items() -> Vec<NoticeItem> {
    let base = |sender: &str, title: &str, time: &str| NoticeItem {
        href: s("#notice"),
        sender: s(sender),
        title: s(title),
        time: s(time),
        unread_label: s("غير مقروء"),
        important_label: s("مهم"),
        pinned_label: s("مثبّت"),
        ..NoticeItem::default()
    };
    vec![
        NoticeItem {
            unread: true,
            important: true,
            pinned: true,
            classes: vec![s("الصف الأول أ")],
            ..base("إدارة المدرسة", "تعديل موعد اجتماع أولياء الأمور", "قبل ساعة")
        },
        NoticeItem {
            unread: true,
            classes: vec![s("الصف الأول أ"), s("الصف الأول ب")],
            ..base("الأستاذة سلمى بن يوسف", "رحلة إلى المكتبة الوطنية", "أمس")
        },
        base("الإدارة المالية", "تذكير بموعد القسط الثاني", "الأحد"),
    ]
}

fn notice_detail(state: &str) -> NoticeDetail {
    let mut n = NoticeDetail {
        sender: s("إدارة المدرسة"),
        title: s("تعديل موعد اجتماع أولياء الأمور"),
        time: s("اليوم 09:15"),
        body: vec![
            s("السلام عليكم ورحمة الله وبركاته. نعلمكم أنّ اجتماع أولياء الأمور المقرّر يوم الخميس قد أُجِّل إلى يوم السبت في الساعة العاشرة صباحًا بقاعة المدرسة."),
            s("نرجو من الأولياء تأكيد الاطّلاع على هذا الإشعار."),
        ],
        ack_requested: true,
        ack_label: s("تأكيد الاطّلاع"),
        ack_action: s("#ack"),
        reply_label: s("ردّ خاص"),
        reply_href: s("#reply"),
        ..NoticeDetail::default()
    };
    match state {
        "acknowledged" => n.acknowledged = s("اطّلعت في 14 نوفمبر 08:42"),
        "corrected" => n.correction = s("عُدّل في 14 نوفمبر 07:50"),
        "none" => n.ack_requested = false,
        _ => {}
    }
    n
}

fn thread() -> Vec<Message> {
    vec![
        Message {
            author: s("أم أمين"),
            role: s("وليّة أمر"),
            time: s("08:10"),
            text: s("السلام عليكم، هل يمكن أن يغادر أمين مبكرًا يوم الخميس؟"),
            own: false,
            ..Message::default()
        },
        Message {
            author: s("سلمى بن يوسف"),
            role: s("معلّمة"),
            time: s("08:32"),
            text: s("وعليكم السلام. نعم، يكفي أن تمرّي على مكتب الاستقبال."),
            own: true,
            ..Message::default()
        },
        Message {
            author: s("أم أمين"),
            role: s("وليّة أمر"),
            time: s("08:40"),
            text: s("Merci beaucoup, je passerai à 11h30."),
            own: false,
            ..Message::default()
        },
        Message {
            author: s("سلمى بن يوسف"),
            role: s("معلّمة"),
            time: s("08:41"),
            text: s("في الرحب والسعة."),
            own: true,
            failed: s("لم يُرسَل · إعادة المحاولة"),
            retry_action: s("#retry"),
        },
    ]
}

/// A receipt of a fictional school (#32). `digits` is the school's digit system: the amounts, the
/// number and the phone follow it, and every left-to-right value gets the LRM rule of
/// `crates/arabic` so Arabic-Indic digit groups keep their order inside the isolate.
struct ReceiptFacts {
    digits: DigitSystem,
    size: &'static str,
    school: &'static str,
    number: &'static str,
    reprint: bool,
    pupil: &'static str,
    group: &'static str,
    phone: &'static str,
    email: &'static str,
}

fn receipt(f: &ReceiptFacts) -> DocumentData {
    let digits = f.digits;
    let n = |v: &str| localise_digits(v, digits);
    let ltr = |v: &str| lrm_after_digit_groups(&localise_digits(v, digits));
    let amount = |v: i64| lrm_after_digit_groups(&format_grouped(v, digits));
    let d = |label: &str, value: String, is_ltr: bool| Detail {
        label: s(label),
        value,
        ltr: is_ltr,
    };
    let cell = |t: String, is_ltr: bool| Cell { text: t, ltr: is_ltr, ..Cell::default() };
    let row = |item: &str, period: String, value: i64| TableRow {
        cells: vec![cell(s(item), false), cell(period, false), cell(amount(value), true)],
        ..TableRow::default()
    };
    let col = |label: &str, numeric: bool| Column {
        label: s(label),
        numeric,
        ..Column::default()
    };
    DocumentData {
        size: f.size,
        school_name: s(f.school),
        title: s("إيصال دفع"),
        number_label: s("رقم الإيصال"),
        number: ltr(f.number),
        reprint: if f.reprint { s("نسخة") } else { String::new() },
        details: vec![
            d("التلميذ", s(f.pupil), false),
            d("المجموعة", s(f.group), false),
            d("تاريخ الدفع", n("15 سبتمبر 2026"), false),
            d("طريقة الدفع", s("نقدًا"), false),
        ],
        table_caption: s("بنود الإيصال"),
        columns: vec![col("البند", false), col("الفترة", false), col("المبلغ (دج)", true)],
        rows: vec![
            row("رسوم التمدرس · القسط الأول", n("سبتمبر – نوفمبر 2026"), 12_500),
            row("النقل المدرسي", n("سبتمبر – نوفمبر 2026"), 3_000),
        ],
        totals: vec![
            DocTotal {
                label: s("المجموع"),
                value: amount(15_500),
                grand: false,
            },
            DocTotal {
                label: s("المبلغ المدفوع"),
                value: amount(15_500),
                grand: true,
            },
        ],
        contact: vec![d("الهاتف", ltr(f.phone), true), d("البريد", s(f.email), true)],
        endorsement: s("صدر عن مَنبِتنا"),
        ..DocumentData::default()
    }
}

// ---------------------------------------------------------------------------------------------
// Pages

#[derive(Template)]
#[template(path = "design/components/attendance.html")]
struct AttendancePage {
    layout: Layout,
    sw: SwitchesView,
    words: AttendanceWords,
    pupils: Vec<Pupil>,
}

#[derive(Template)]
#[template(path = "design/components/navigation.html")]
struct NavigationPage {
    layout: Layout,
    sw: SwitchesView,
    items: Vec<NavItem>,
    groups: Vec<crate::nav::NavGroup>,
    switcher: Switcher,
    tabs: Vec<Tab>,
    actions: Vec<HeaderAction>,
    no_actions: Vec<HeaderAction>,
}

#[derive(Template)]
#[template(path = "design/components/content.html")]
struct ContentPage {
    layout: Layout,
    sw: SwitchesView,
    columns: Vec<Column>,
    rows: Vec<TableRow>,
    no_rows: Vec<TableRow>,
    details: Vec<Detail>,
}

#[derive(Template)]
#[template(path = "design/components/messages.html")]
struct MessagesPage {
    layout: Layout,
    sw: SwitchesView,
    items: Vec<NoticeItem>,
    unread: NoticeDetail,
    acknowledged: NoticeDetail,
    corrected: NoticeDetail,
    plain: NoticeDetail,
    messages: Vec<Message>,
}

#[derive(Template)]
#[template(path = "design/components/feedback.html")]
struct FeedbackPage {
    layout: Layout,
    sw: SwitchesView,
}

#[derive(Template)]
#[template(path = "design/components/document.html")]
struct DocumentPage {
    layout: Layout,
    sw: SwitchesView,
    /// Sidr: Western digits, A4, the original.
    sidr: DocumentData,
    /// Nour: Arabic-Indic digits, A5, a reprint.
    nour: DocumentData,
}

/// The style reference (012 T017): the Waha foundation composed as on a screen, for the founder's
/// review: header band, summary numbers, table, form sections, register, buttons and chips.
#[derive(Template)]
#[template(path = "design/components/style.html")]
struct StylePage {
    layout: Layout,
    sw: SwitchesView,
    actions: Vec<HeaderAction>,
    stats: Vec<Stat>,
    columns: Vec<Column>,
    rows: Vec<TableRow>,
    words: AttendanceWords,
    register: Vec<(&'static str, &'static str, &'static str, &'static str)>,
    cells: Vec<&'static str>,
    counts: Vec<Stat>,
    groups: Vec<Choice>,
}

type Q = Query<HashMap<String, String>>;

async fn attendance(State(c): State<Config>, Query(q): Q) -> Response {
    page(
        parse(&q).map(|sw| AttendancePage {
            layout: sw.layout("الحضور", (c.nonce)()),
            sw: switches_view("/design/components/attendance", &sw),
            words: words(),
            pupils: vec![
                pupil("p1", "أمين بن علي", "", false),
                pupil("p2", "ليلى مرابط", "present", false),
                pupil("p3", "يوسف حداد", "absent", false),
                pupil("p4", "مريم قاسمي", "late", false),
                pupil("p5", "إبراهيم بوعلام", "excused", false),
                pupil("p6", "نور الهدى سعدي", "present", true),
                pupil("p7", "عبد الرحمن بلقاسم", "", true),
            ],
        }),
        |t| t.render(),
    )
}

async fn navigation(State(c): State<Config>, Query(q): Q) -> Response {
    page(
        parse(&q).map(|sw| NavigationPage {
            layout: sw.layout("التنقل", (c.nonce)()),
            sw: switches_view("/design/components/navigation", &sw),
            items: nav_items(3),
            groups: vec![
                crate::nav::NavGroup { label: String::new(), items: nav_items(3)[..2].to_vec(), ..Default::default() },
                crate::nav::NavGroup { label: s("اليوم والتخطيط"), items: nav_items(3)[2..].to_vec(), ..Default::default() },
            ],
            switcher: switcher(),
            tabs: tabs(),
            actions: vec![
                HeaderAction {
                    icon: s("search"),
                    label: s("بحث"),
                    href: s("#search"),
                },
                HeaderAction {
                    icon: s("ellipsis"),
                    label: s("المزيد"),
                    href: s("#more"),
                },
            ],
            no_actions: Vec::new(),
        }),
        |t| t.render(),
    )
}

async fn content(State(c): State<Config>, Query(q): Q) -> Response {
    page(
        parse(&q).map(|sw| ContentPage {
            layout: sw.layout("المحتوى", (c.nonce)()),
            sw: switches_view("/design/components/content", &sw),
            columns: table_columns("name"),
            rows: table_rows(),
            no_rows: Vec::new(),
            details: details(),
        }),
        |t| t.render(),
    )
}

async fn messages(State(c): State<Config>, Query(q): Q) -> Response {
    page(
        parse(&q).map(|sw| MessagesPage {
            layout: sw.layout("الإشعارات والرسائل", (c.nonce)()),
            sw: switches_view("/design/components/messages", &sw),
            items: notice_items(),
            unread: notice_detail("unread"),
            acknowledged: notice_detail("acknowledged"),
            corrected: notice_detail("corrected"),
            plain: notice_detail("none"),
            messages: thread(),
        }),
        |t| t.render(),
    )
}

async fn feedback(State(c): State<Config>, Query(q): Q) -> Response {
    page(
        parse(&q).map(|sw| FeedbackPage {
            layout: sw.layout("التغذية الراجعة", (c.nonce)()),
            sw: switches_view("/design/components/feedback", &sw),
        }),
        |t| t.render(),
    )
}

async fn document(State(c): State<Config>, Query(q): Q) -> Response {
    page(
        parse(&q).map(|sw| DocumentPage {
            layout: sw.layout("مستند للطباعة", (c.nonce)()),
            sw: switches_view("/design/components/document", &sw),
            sidr: receipt(&ReceiptFacts {
                digits: DigitSystem::Latn,
                size: "a4",
                school: "مدرسة السدر",
                number: "R-2026-000142",
                reprint: false,
                pupil: "أمين بن علي",
                group: "الصف الأول أ",
                phone: "+213 555 01 02 03",
                email: "contact@sidr-school.example",
            }),
            nour: receipt(&ReceiptFacts {
                digits: DigitSystem::Arab,
                size: "a5",
                school: "مدرسة النور الأهلية",
                number: "R-2026-000207",
                reprint: true,
                pupil: "ليلى مرابط",
                group: "الصف الثاني ب",
                phone: "+213 555 04 05 06",
                email: "contact@nour-school.example",
            }),
        }),
        |t| t.render(),
    )
}

fn stat(value: &str, label: &str, kind: &str) -> Stat {
    Stat {
        value: s(value),
        label: s(label),
        kind: s(kind),
    }
}

fn style_rows() -> Vec<TableRow> {
    let row = |id: &str, name: &str, group: &str, guardian: &str, kind: &str, word: &str| TableRow {
        cells: vec![
            Cell::ltr_text(id),
            Cell {
                text: s(name),
                href: s("#student"),
                ..Cell::default()
            },
            Cell::plain(group),
            Cell::plain(guardian),
            Cell {
                chip_kind: s(kind),
                chip_label: s(word),
                ..Cell::default()
            },
        ],
        ..TableRow::default()
    };
    vec![
        row("S-2041", "أمين بن علي", "الأول أ", "علي بن علي", "present", "حاضر"),
        row("S-2042", "ليلى مرابط", "الأول أ", "سعاد مرابط", "absent", "غائب"),
        row("S-2043", "يوسف حداد", "الثاني ب", "كريم حداد", "late", "متأخر"),
        row("S-2044", "مريم قاسمي", "الثاني ب", "نادية قاسمي", "excused", "بعذر"),
        row("S-2045", "إبراهيم بوعلام", "الثالث أ", "رشيد بوعلام", "unmarked", "لم يُسجَّل"),
    ]
}

async fn style(State(c): State<Config>, Query(q): Q) -> Response {
    let col = |label: &str| Column {
        label: s(label),
        ..Column::default()
    };
    page(
        parse(&q).map(|sw| StylePage {
            layout: sw.layout("النمط", (c.nonce)()),
            sw: switches_view("/design/style", &sw),
            actions: vec![
                HeaderAction {
                    icon: s("search"),
                    label: s("بحث"),
                    href: s("#search"),
                },
                HeaderAction {
                    icon: s("bell"),
                    label: s("الإشعارات"),
                    href: s("#notices"),
                },
            ],
            stats: vec![
                stat("248", "تلميذًا مسجَّلًا", ""),
                stat("231", "حاضرون اليوم", "present"),
                stat("9", "غائبون", "absent"),
                stat("8", "متأخرون", "late"),
            ],
            columns: vec![
                col("رقم القيد"),
                col("الاسم"),
                col("المجموعة"),
                col("وليّ الأمر"),
                col("اليوم"),
            ],
            rows: style_rows(),
            words: words(),
            register: vec![
                ("p1", "أمين بن علي", "", "S-2041"),
                ("p2", "ليلى مرابط", "absent", "S-2042"),
                ("p3", "يوسف حداد", "late", "S-2043"),
                ("p4", "مريم قاسمي", "excused", "S-2044"),
                ("p5", "إبراهيم بوعلام", "present", "S-2045"),
            ],
            cells: vec![
                "present", "present", "absent", "present", "late", "present", "present", "excused",
                "present", "present", "present", "absent", "present", "late", "present", "present",
                "present", "present", "", "", "", "", "", "", "", "",
            ],
            counts: vec![
                stat("13", "حاضر", "present"),
                stat("2", "غائب", "absent"),
                stat("2", "متأخر", "late"),
                stat("1", "بعذر", "excused"),
            ],
            groups: vec![
                Choice::new("", "اختر المجموعة"),
                Choice::new("g1", "الأول أ"),
                Choice::new("g2", "الثاني ب"),
            ],
        }),
        |t| t.render(),
    )
}

// ---------------------------------------------------------------------------------------------
// The data view (046), in every state.

#[derive(Template)]
#[template(path = "design/components/data-view.html")]
struct DataViewPage {
    layout: Layout,
    sw: SwitchesView,
    lists: Vec<(&'static str, DataView)>,
}

fn sample_list(id: &str, label: &str) -> DataView {
    let tr = i18n::Translator::new(i18n::Lang::Ar, DigitSystem::Latn);
    let column = |key: &str, label: &str| DvColumn { key: s(key), column: Column { label: s(label), ..Column::default() }, ..DvColumn::default() };
    let mut name = column("name", "الاسم");
    name.column.href = s("#");
    name.column.sort = s("ascending");
    let rows = [("أمين بن علي", "الأولى أ", "الأب: كريم بن علي", "مسجّل"), ("ليلى سعدي", "الثانية ب", "الأم: نادية سعدي", "مسجّلة")]
        .iter()
        .enumerate()
        .map(|(i, (name, group, guardian, status))| Row {
            testid: String::new(),
            data_state: String::new(),
            id: format!("{i}"),
            anchor: String::new(),
            name: s(name),
            href: s("#"),
            cells: vec![Cell::plain(*name), Cell::link(*group, "#"), Cell::plain(*guardian), Cell::chip("neutral", *status)],
            second: format!("{group} · {guardian}"),
            day: None,
            actions: RowActions { button: None, items: vec![Action::link("phone", s("اتصال"), s("#")), Action { danger: true, ..Action::link("x", s("إلغاء"), s("#")) }] },
            selected: false,
            other: None,
        })
        .collect();
    let view = |label: &str, count: &str, selected: bool| ViewTab { label: s(label), count: s(count), href: s("#"), selected };
    DataView {
        select_only: false,
        tr,
        id: s(id),
        label: s(label),
        action: s("#"),
        href: s("#"),
        state: Vec::new(),
        views: vec![view("مسجّلون", "96", true), view("يحتاجون متابعة", "7", false), view("بانتظار التسجيل", "3", false)],
        search: Some((s("ابحث بالاسم"), String::new())),
        sort: String::new(),
        view: String::new(),
        filters: vec![Filter { name: s("group"), label: s("المجموعة"), choices: vec![(s("a"), s("الأولى أ"))], value: String::new(), any: String::new(), date: false, written: String::new(), remove_href: s("#") }],
        clear_href: s("#"),
        heading: String::new(),
        more: Vec::new(),
        columns: vec![name, column("group", "المجموعة"), column("guardian", "وليّ الأمر"), DvColumn { trail: true, ..column("status", "الحالة") }],
        fields: Vec::new(),
        rows,
        totals: Vec::new(),
        total: 96,
        total_text: s("96"),
        count_text: s("2 من 96"),
        next_href: Some(s("#")),
        print: s("#"),
        bulk: vec![Bulk { icon: s("graduation-cap"), label: s("طباعة البطاقات"), action: s("#"), same_tab: false }],
        empty: Empty::default(),
        failed: false,
    }
}

fn sample_lists() -> Vec<(&'static str, DataView)> {
    let mut filtered = sample_list("filtered", "قائمة مصفّاة");
    filtered.filters[0].value = s("a");
    let mut selected = sample_list("selected", "صفوف محدّدة");
    selected.rows[0].selected = true;
    let mut queue = sample_list("queue", "قائمة انتظار بأيام ومجموع");
    queue.views.clear();
    queue.filters.clear();
    queue.rows[0].day = Some((s("اليوم"), s("23 ديسمبر")));
    queue.rows[1].day = Some((s("غدًا"), String::new()));
    for row in &mut queue.rows {
        row.actions.button = Some(Action::link("send", s("تذكير"), s("#")));
    }
    queue.totals = vec![(s("المتأخر"), s("8 000.00"))];
    let mut empty = sample_list("empty", "لا شيء بعد");
    empty.rows.clear();
    empty.empty = Empty { title: s("لا طلاب بعد."), action_label: s("تسجيل طالب"), action_href: s("#"), ..Empty::default() };
    let mut none = sample_list("none", "لا نتائج بهذه التصفية");
    none.rows.clear();
    none.empty = Empty { title: s("لا نتائج بهذه التصفية"), detail: s("جرّب كلمة أخرى أو امسح التصفية."), action_label: s("مسح التصفية"), action_href: s("#") };
    let mut failed = sample_list("failed", "تعذّر التحميل");
    failed.rows.clear();
    failed.empty = Empty { title: s("لا صفوف"), ..Empty::default() };
    failed.failed = true;
    vec![
        ("قائمة", sample_list("plain", "قائمة التلاميذ")),
        ("بتصفية", filtered),
        ("تحديد", selected),
        ("أيام وزر صف ومجموع", queue),
        ("فارغة", empty),
        ("لا نتائج", none),
        ("تعذّر التحميل", failed),
    ]
}

async fn data_view(State(c): State<Config>, Query(q): Q) -> Response {
    page(
        parse(&q).map(|sw| DataViewPage {
            layout: sw.layout("عرض البيانات", (c.nonce)()),
            sw: switches_view("/design/components/data-view", &sw),
            lists: sample_lists(),
        }),
        |t| t.render(),
    )
}
