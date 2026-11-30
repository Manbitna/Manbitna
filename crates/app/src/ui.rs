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
