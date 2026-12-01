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
    pub account_label: String,
    pub account_href: String,
    pub signout_label: String,
    pub signout_href: String,
    /// The small Manbitna endorsement.
    pub endorsement: String,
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
}

/// One row of the data table.
#[derive(Clone, Debug, Default)]
pub struct TableRow {
    pub cells: Vec<Cell>,
    pub selected: bool,
    /// Accessible name of the row's selection checkbox; empty means the row has none.
    pub select_label: String,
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

/// One block of the week grid (`ui::week_grid`): a slot or a session in its place. `classes` are the
/// `wg-h…`, `wg-m…`, `wg-lh…` and `wg-lm…` classes that place it (no inline style is allowed), made by
/// [`WeekGrid::place`].
#[derive(Clone, Debug, Default)]
pub struct GridSlot {
    pub id: String,
    /// Where choosing the block goes (the slot's form), empty for a read-only block.
    pub href: String,
    pub weekday: i16,
    /// The group, the main line.
    pub title: String,
    /// Teacher and room, the second line.
    pub sub: String,
    /// `08:00–09:00` in the school's digits, isolated.
    pub time: String,
    /// `HH:MM`, for the island and the form.
    pub start: String,
    pub end: String,
    pub revision: i32,
    pub classes: String,
    /// The slot has a warning: its marks say which, in a word.
    pub flagged: bool,
    pub marks: Vec<String>,
    pub selected: bool,
}

/// One column of the week grid, a teaching day.
#[derive(Clone, Debug, Default)]
pub struct GridDay {
    pub weekday: i16,
    pub name: String,
    pub slots: Vec<GridSlot>,
}

/// One hour label of the time axis.
#[derive(Clone, Debug, Default)]
pub struct GridTick {
    pub label: String,
    pub classes: String,
}

/// The week grid (`ui::week_grid`, feature 003): a column per teaching day in the school's week order, rows by
/// time. The editor adds the island (`island`), which makes the blocks draggable on a wide screen.
#[derive(Clone, Debug, Default)]
pub struct WeekGrid {
    /// Accessible name of the grid.
    pub label: String,
    pub days: Vec<GridDay>,
    pub ticks: Vec<GridTick>,
    /// The first hour shown, and how many hours.
    pub from_hour: u32,
    pub hours: u32,
    /// The editor: the wrapper waits for the island, and the blocks carry what a gesture sends.
    pub island: bool,
    /// Where a gesture posts (`…/office/timetable-slots/`, the slot id is appended); empty when read-only.
    pub post_base: String,
    /// The words the island announces (`{from}` and `{to}` stand for the new time).
    pub moved_text: String,
    pub resized_text: String,
    /// `latn` or `arab`: the school's digit style, for the times the island rewrites.
    pub digits: &'static str,
}

/// The first and last hour a grid shows for slots between `first` and `last` minutes of the day, at least
/// 06:00 to 18:00 and at most the whole day.
pub fn grid_hours(first: Option<u32>, last: Option<u32>) -> (u32, u32) {
    let from = first.map_or(6, |m| (m / 60).min(6));
    let to = last.map_or(18, |m| m.div_ceil(60).max(18)).min(24);
    (from, (to - from).clamp(1, 24))
}

impl WeekGrid {
    /// The classes that place a block from `start` to `end` minutes of the day (5-minute steps).
    pub fn place(start: u32, end: u32) -> String {
        let (len, h, m) = (end.saturating_sub(start), start / 60, (start % 60) / 5);
        format!("wg-h{h} wg-m{m} wg-lh{} wg-lm{}", (len / 60).min(15), (len % 60) / 5)
    }
}

/// The text shown in a count badge: the count, or `99+` above 99. Callers that need another
/// number style format the count themselves and pass the string to the macro.
pub fn badge_text(count: u32) -> String {
    if count > 99 {
        "99+".to_string()
    } else {
        count.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::badge_text;

    #[test]
    fn badge_text_caps_at_99() {
        assert_eq!(badge_text(3), "3");
        assert_eq!(badge_text(99), "99");
        assert_eq!(badge_text(100), "99+");
    }
}
