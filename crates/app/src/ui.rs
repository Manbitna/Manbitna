//! View types for the web component macros in `templates/components/` (feature 009).
//!
//! The macros take every visible string as a parameter: the call site fills these structs from
//! the Fluent catalog (constitution I), so no word is hard-coded inside a component. Empty
//! strings mean "absent" for optional text. Numbers inside strings (counts, times) are already
//! formatted in the school's number style by the caller (FR-018).

/// The words of the attendance control (`attendance::attendance`). `excused` is the short segment
/// word (بعذر); the status chip uses the long one (غياب بعذر).
#[derive(Clone, Debug, Default)]
pub struct AttendanceWords {
    pub present: String,
    pub absent: String,
    pub late: String,
    pub excused: String,
    pub unmarked: String,
}

/// One destination of the bottom tab bar or the side navigation.
#[derive(Clone, Debug, Default)]
pub struct NavItem {
    pub label: String,
    pub href: String,
    /// Icon name without the `i-` prefix.
    pub icon: String,
    /// Count badge text ("3", "99+"); empty for none.
    pub badge: String,
    /// Full accessible name when a badge is shown, e.g. "الرسائل، 3 غير مقروءة".
    pub badge_label: String,
    pub current: bool,
    /// Where the item fetches its count after the page shows; empty for none.
    pub badge_src: String,
    /// The id of the count filled in after the page (`count-{slot}`, 051); empty for none.
    pub slot: String,
}

/// One school and role a person can switch to.
#[derive(Clone, Debug, Default)]
pub struct Membership {
    pub school: String,
    pub role: String,
    pub person: String,
    pub href: String,
    pub current: bool,
}

/// The context switcher sheet (#17).
#[derive(Clone, Debug, Default)]
pub struct Switcher {
    /// `id` of the `<dialog>`; the school header's trigger points at it.
    pub id: String,
    pub title: String,
    pub close_label: String,
    /// Spoken for the current row, e.g. "الحالي".
    pub current_label: String,
    pub memberships: Vec<Membership>,
    /// «بياناتي», for those who have it (051 FR-006); empty hides it.
    pub me_label: String,
    pub me_href: String,
    pub account_label: String,
    pub account_href: String,
    pub signout_label: String,
    pub signout_href: String,
    /// The small Manbitna endorsement.
    pub endorsement: String,
}

/// The words of the notice that static/js/ui.js shows when an enhanced form's write fails (015
/// FR-002), rendered once per signed-in page as an inert `<template>`: a refused write says it was
/// not saved; a lost one says it could not be confirmed and offers to check, then to send again.
#[derive(Clone, Debug, Default)]
pub struct FormFailure {
    pub rejected: String,
    pub unconfirmed: String,
    pub check: String,
    pub retry: String,
}

/// One tab of the tab list (#18).
#[derive(Clone, Debug, Default)]
pub struct Tab {
    pub label: String,
    pub href: String,
    pub selected: bool,
    /// Optional count badge text.
    pub badge: String,
}

/// An icon button at the end of the page header (#21).
#[derive(Clone, Debug, Default)]
pub struct HeaderAction {
    pub icon: String,
    pub label: String,
    pub href: String,
}

/// One summary number (`content::stat_row`, 012 FR-031) or one count of a register's progress
/// (`attendance::progress`). `kind` is empty or a mark (`present`, `absent`, `late`, `excused`),
/// which colours the figure and adds the mark's chip.
#[derive(Clone, Debug, Default)]
pub struct Stat {
    pub value: String,
    pub label: String,
    pub kind: String,
}

/// A column of the data table (#31).
#[derive(Clone, Debug, Default)]
pub struct Column {
    pub label: String,
    /// Link that sorts by this column; empty when the column is not sortable.
    pub href: String,
    /// `none`, `ascending` or `descending` (the value of `aria-sort`).
    pub sort: String,
    /// Numbers: end-aligned with tabular figures.
    pub numeric: bool,
}

/// One cell of a table row.
#[derive(Clone, Debug, Default)]
pub struct Cell {
    pub text: String,
    /// IDs, phones, emails and amounts with Latin codes: a left-to-right isolate.
    pub ltr: bool,
    /// Optional root-relative link URL (`""` when plain text).
    pub href: String,
    /// Optional secondary line shown beneath `text` in `t-small` (`""` when none).
    pub sub: String,
    /// Optional status chip kind (`present | absent | late | excused | unmarked | neutral`).
    pub chip_kind: String,
    /// Localized status chip label when `chip_kind` is non-empty.
    pub chip_label: String,
}

impl Cell {
    pub fn plain(text: impl Into<String>) -> Self {
        Self { text: text.into(), ..Self::default() }
    }

    pub fn ltr_text(text: impl Into<String>) -> Self {
        Self { text: text.into(), ltr: true, ..Self::default() }
    }

    pub fn link(text: impl Into<String>, href: impl Into<String>) -> Self {
        Self { text: text.into(), href: href.into(), ..Self::default() }
    }

    pub fn link_sub(text: impl Into<String>, sub: impl Into<String>, href: impl Into<String>) -> Self {
        Self { text: text.into(), sub: sub.into(), href: href.into(), ..Self::default() }
    }

    pub fn chip(kind: impl Into<String>, label: impl Into<String>) -> Self {
        Self { chip_kind: kind.into(), chip_label: label.into(), ..Self::default() }
    }
}

/// One row of the data table.
#[derive(Clone, Debug, Default)]
pub struct TableRow {
    pub cells: Vec<Cell>,
    pub selected: bool,
    /// Accessible name of the row's selection checkbox; empty means the row has none.
    pub select_label: String,
    /// `data-testid` and `data-state` of the row, on its table row and its phone row alike.
    pub testid: String,
    pub state: String,
}

/// One fact of the details list (#30).
#[derive(Clone, Debug, Default)]
pub struct Detail {
    pub label: String,
    pub value: String,
    pub ltr: bool,
}

/// A notice in a list (#28).
#[derive(Clone, Debug, Default)]
pub struct NoticeItem {
    pub href: String,
    pub sender: String,
    pub title: String,
    pub time: String,
    pub unread: bool,
    /// Spoken for the unread dot ("غير مقروء").
    pub unread_label: String,
    pub important: bool,
    /// The word of the important flag ("مهم").
    pub important_label: String,
    pub pinned: bool,
    pub pinned_label: String,
    /// Class labels, shown as neutral chips.
    pub classes: Vec<String>,
}

/// The detail view of a notice (#28).
#[derive(Clone, Debug, Default)]
pub struct NoticeDetail {
    pub sender: String,
    pub title: String,
    pub time: String,
    /// Body paragraphs. Direction follows the content.
    pub body: Vec<String>,
    /// "عُدّل في …"; empty when never corrected.
    pub correction: String,
    /// An acknowledgement was requested.
    pub ack_requested: bool,
    /// "اطّلعت في …"; non-empty once acknowledged (the block then has no buttons).
    pub acknowledged: String,
    pub ack_label: String,
    pub ack_action: String,
    pub reply_label: String,
    pub reply_href: String,
}

/// A message of a private thread (#29).
#[derive(Clone, Debug, Default)]
pub struct Message {
    pub author: String,
    pub role: String,
    pub time: String,
    pub text: String,
    /// Written by the viewer: shown on `main_tint`.
    pub own: bool,
    /// "لم يُرسَل · إعادة المحاولة"; non-empty when the send failed.
    pub failed: String,
    pub retry_action: String,
}

/// One totals line under the table of a printable document (#32).
#[derive(Clone, Debug, Default)]
pub struct DocTotal {
    pub label: String,
    /// The amount, already formatted in the school's digit system.
    pub value: String,
    /// The last line (amount paid, balance): bold with a heavier rule above.
    pub grand: bool,
}

/// A printable document (#32): receipts, statements, month-end outputs.
///
/// Every string is formatted by the caller from the Fluent catalog and the school's number style
/// (FR-018). Values that must read left to right (numbers, references, phones, emails) are flagged
/// `ltr` and shown in an isolate; the caller applies
/// `arabic::bidi::lrm_after_digit_groups` to them so Arabic-Indic digit groups keep their order.
#[derive(Clone, Debug, Default)]
pub struct DocumentData {
    /// `a4` or `a5`.
    pub size: &'static str,
    /// The school's name, beside its mark at the top start.
    pub school_name: String,
    /// The uploaded logo; empty shows the school mark in the school's colours.
    pub logo_url: String,
    pub title: String,
    pub number_label: String,
    /// The document number, a left-to-right isolate at the top end.
    pub number: String,
    /// The reprint mark ("نسخة"); empty on the original.
    pub reprint: String,
    pub details: Vec<Detail>,
    /// Accessible name of the table.
    pub table_caption: String,
    pub columns: Vec<Column>,
    pub rows: Vec<TableRow>,
    pub totals: Vec<DocTotal>,
    /// Footer: the school's contact facts.
    pub contact: Vec<Detail>,
    /// The small Manbitna endorsement.
    pub endorsement: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionMark {
    Cancelled,
    RoomChanged,
    TimeChanged,
    Cover,
    Substitute,
    /// The session overlaps another of the same week (a student in two groups, feature 019 US1).
    Overlap,
    /// 039 FR-017: an extra session («حصة إضافية»), in the palette's accent.
    Extra,
    /// 003 FR-027: the teacher has left and the session has nobody.
    TeacherLeft,
}

impl SessionMark {
    pub fn key(&self) -> &'static str {
        match self {
            Self::Cancelled => "wg-cancelled",
            Self::RoomChanged => "wg-room-changed",
            Self::TimeChanged => "wg-time-changed",
            Self::Cover => "wg-cover",
            Self::Substitute => "wg-substitute",
            Self::Overlap => "subject-week-overlap",
            Self::Extra => "extra-mark",
            Self::TeacherLeft => "schedule-needs-teacher-ended",
        }
    }
    pub fn icon(&self) -> &'static str {
        match self {
            Self::Cancelled => "x",
            Self::RoomChanged => "edit",
            Self::TimeChanged => "clock",
            Self::Cover | Self::Substitute => "users",
            Self::Overlap => "clock",
            Self::Extra => "plus",
            Self::TeacherLeft => "user",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DayShade {
    RestDay,
    Holiday { name: String },
    Closure { name: String, programmes: Vec<String> },
}

/// A display day, including days on which no teaching takes place.
#[derive(Clone, Debug, Default)]
pub struct GridDay {
    pub weekday: i16,
    pub name: String,
    pub date: String,
    pub date_iso: String,
    pub date_day: String,
    pub is_today: bool,
    pub shade: Option<DayShade>,
    pub reason: String,
    pub href: String,
}

/// One hour label of the time axis.
#[derive(Clone, Debug, Default)]
pub struct GridTick {
    pub label: String,
    pub classes: String,
}

/// Shared layout helpers for the unified week calendar (`week_axis`).
#[derive(Clone, Debug, Default)]
pub struct WeekGrid;

#[derive(Clone, Debug, Default)]
pub struct WeekNav {
    pub label: String,
    pub previous: String,
    pub next: String,
    pub current: String,
    /// 067 FR-011: true when today falls inside the displayed week (school tint on «هذا الأسبوع»).
    pub is_current: bool,
    /// 067 FR-011: compact month/year tag shown only off the current week.
    pub month_tag: String,
}

/// 067: leading `<select>` inside the unified timetable toolbar (`subject` filter or `version` switcher).
#[derive(Clone, Debug, Default)]
pub struct ToolbarSelect {
    pub name: String,
    pub label: String,
    pub action: String,
    /// Hidden inputs preserving query state on no-JS submit.
    pub keep: Vec<(String, String)>,
    /// Flat options (used by version switcher).
    pub options: Vec<(String, String)>,
    /// Optgroups `(label, Vec<(value, label)>)` (used by subject filter).
    pub groups: Vec<(String, Vec<(String, String)>)>,
    pub selected: String,
    pub test_id: String,
}

impl WeekGrid {
    pub fn weekdays(weekend_days: &[i16]) -> Vec<i16> {
        let start = domain::calendar::week_start(weekend_days);
        (0..7).map(|offset| (start - 1 + offset) % 7 + 1).collect()
    }

    pub fn selected(param: Option<&str>, today: i16) -> i16 {
        param.and_then(|v| v.parse().ok()).filter(|d| (1..=7).contains(d)).unwrap_or(today)
    }
    /// The classes that place a block from `start` to `end` minutes of the day (5-minute steps).
    pub fn place(start: u32, end: u32) -> String {
        let (len, h, m) = (end.saturating_sub(start), start / 60, (start % 60) / 5);
        format!("wg-h{h} wg-m{m} wg-lh{} wg-lm{}", (len / 60).min(24), (len % 60) / 5)
    }
}

/// The text shown in a count badge: the count, or `99+` above 99. Callers that need another
/// number style format the count themselves and pass the string to the macro.
pub fn badge_text(count: u32) -> String {
    if count > 99 { "99+".to_string() } else { count.to_string() }
}

/// Summary numbers of a list (`content::stat_row`, 012 FR-031): label keys and counts already in the
/// school's digits. A count of zero keeps its place so the row does not jump between visits.
pub fn stats(tr: i18n::Translator, items: &[(&str, String, &str)]) -> Vec<Stat> {
    items.iter().map(|(key, value, kind)| Stat { label: tr.t(key), value: value.clone(), kind: (*kind).to_string() }).collect()
}

#[cfg(test)]
mod tests {
    use super::{WeekGrid, badge_text};

    #[test]
    fn badge_text_caps_at_99() {
        assert_eq!(badge_text(3), "3");
        assert_eq!(badge_text(99), "99");
        assert_eq!(badge_text(100), "99+");
    }

    #[test]
    fn display_week_keeps_all_seven_days_in_school_order() {
        assert_eq!(WeekGrid::weekdays(&[5, 6]), vec![7, 1, 2, 3, 4, 5, 6]);
        assert_eq!(WeekGrid::weekdays(&[6, 7]), vec![1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(WeekGrid::selected(None, 6), 6);
        assert_eq!(WeekGrid::selected(Some("7"), 2), 7);
        assert_eq!(WeekGrid::selected(Some("99"), 2), 2);
        assert!(WeekGrid::place(0, 23 * 60).contains("wg-lh23"));
    }
}
