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

/// One block of the week grid (`ui::week_grid`): a slot or a session in its place. `classes` are the
/// `wg-h…`, `wg-m…`, `wg-lh…` and `wg-lm…` classes that place it (no inline style is allowed), made by
/// [`WeekGrid::place`].
#[derive(Clone, Debug, Default)]
pub struct GridSlot {
    pub id: String,
    /// Where choosing the block goes (the slot's form), empty for a read-only block.
    pub href: String,
    /// «إلغاء الحصة» in the block's corner (038 FR-052), empty when there is none.
    pub cancel_href: String,
    /// 052: the live-audio marker's target, empty when there is none.
    pub audio_href: String,
    pub audio_label: String,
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
    pub session_marks: Vec<SessionMark>,
    pub notes: Vec<String>,
    pub cancelled: bool,
    /// On a subject week (feature 019): the group, teacher and room names under the time, in that
    /// order, each a link when the viewer may open it. Empty elsewhere: `title` and `sub` show instead.
    pub subjects: Vec<SlotSubject>,
}

/// A subject name on a cell; `href` is empty when it is plain text.
#[derive(Clone, Debug, Default)]
pub struct SlotSubject {
    pub label: String,
    pub href: String,
}

/// The isolate and the marks `SchoolFormat::time_range` writes.
const MARKS: [char; 3] = ['\u{2066}', '\u{200e}', '\u{2069}'];

impl GridSlot {
    pub fn range_start(&self) -> &str {
        self.parts().0
    }
    pub fn range_end(&self) -> &str {
        self.parts().1
    }
    /// The two times without the direction marks of the range: the grid isolates each.
    fn parts(&self) -> (&str, &str) {
        let (start, end) = self.time.split_once('–').unwrap_or((&self.time, ""));
        (start.trim_matches(MARKS), end.trim_matches(MARKS))
    }
    /// 039: the block is an extra session (`data-extra`).
    pub fn is_extra(&self) -> bool {
        self.session_marks.contains(&SessionMark::Extra)
    }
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

#[derive(Clone, Debug, Default)]
pub struct GridOverflow {
    pub classes: String,
    pub slots: Vec<GridSlot>,
    /// 0 when the cluster cannot be drawn side by side (too many, too short or too much text): the
    /// count-and-select cell is then always what shows. Otherwise the number of lanes the cluster is
    /// also drawn in: this cell stands in for those lanes wherever the table's container is too
    /// narrow to read them (static/css/components/schedule.css decides by the container's width,
    /// 015 FR-005), and its blocks are copies that carry no identity of their own.
    pub lanes: usize,
}

impl GridOverflow {
    pub fn label(&self, tr: &i18n::Translator) -> String {
        tr.t_args("wg-overflow", &i18n::Args::new().num("count", self.slots.len() as i64))
    }
}

/// A display day, including days on which no teaching takes place.
#[derive(Clone, Debug, Default)]
pub struct GridDay {
    pub weekday: i16,
    pub name: String,
    pub slots: Vec<GridSlot>,
    pub date: String,
    pub date_iso: String,
    pub date_day: String,
    pub is_today: bool,
    pub shade: Option<DayShade>,
    pub reason: String,
    pub href: String,
    pub overflow: Vec<GridOverflow>,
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
    pub selected_day: i16,
    pub week: Option<WeekNav>,
}

#[derive(Clone, Debug, Default)]
pub struct WeekNav {
    pub label: String,
    pub previous: String,
    pub next: String,
    pub current: String,
}

/// Bound the axis to the visible sessions; retain 06:00–18:00 for an empty week.
pub fn grid_hours(first: Option<u32>, last: Option<u32>) -> (u32, u32) {
    let from = first.map_or(6, |m| (m / 60).min(23));
    let to = last.map_or(18, |m| m.div_ceil(60)).min(24).max(from + 1);
    (from, (to - from).clamp(1, 24))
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

    /// Assigns non-overlapping horizontal lane classes (`wg-c{lanes}-{lane}`, `lanes` in `2..=4`)
    /// to concurrent slots on each day so parallel classes sit side by side without inline styles.
    pub fn assign_lanes(&mut self) {
        for day in &mut self.days {
            // A count-and-select cell that stands in for lanes holds copies of blocks still in `slots`.
            for overflow in day.overflow.drain(..).filter(|o| o.lanes == 0) { day.slots.extend(overflow.slots); }
            day.overflow = assign_day_lanes(&mut day.slots);
        }
    }
}

fn parse_hhmm(s: &str) -> Option<u32> {
    let (h, m) = s.trim().split_once(':')?;
    let h: u32 = h.parse().ok()?;
    let m: u32 = m.parse().ok()?;
    (h <= 24 && m < 60).then_some(h * 60 + m)
}

fn assign_day_lanes(slots: &mut Vec<GridSlot>) -> Vec<GridOverflow> {
    let mut overflow = Vec::new();
    let mut hidden = std::collections::BTreeSet::new();
    let mut items: Vec<(usize, u32, u32)> = slots
        .iter()
        .enumerate()
        .map(|(idx, s)| {
            let start = parse_hhmm(&s.start).unwrap_or(0);
            let end = parse_hhmm(&s.end).unwrap_or(start + 60).max(start + 60);
            (idx, start, end)
        })
        .collect();
    items.sort_by_key(|&(idx, start, end)| (start, end, idx));

    let mut cluster: Vec<(usize, u32, u32)> = Vec::new();
    let mut cluster_end = 0u32;
    let mut flush = |cluster: &[(usize, u32, u32)], slots: &mut [GridSlot]| {
        let mut lane_ends: Vec<u32> = Vec::new();
        let mut assigned: Vec<(usize, usize)> = Vec::with_capacity(cluster.len());
        for &(idx, start, end) in cluster {
            let lane = match lane_ends.iter().position(|&le| le <= start) {
                Some(l) => {
                    lane_ends[l] = end;
                    l
                }
                None => {
                    let l = lane_ends.len();
                    lane_ends.push(end);
                    l
                }
            };
            assigned.push((idx, lane));
        }
        let lanes = lane_ends.len();
        let too_short = cluster.iter().any(|&(idx, _, _)| parse_hhmm(&slots[idx].end).unwrap_or(0).saturating_sub(parse_hhmm(&slots[idx].start).unwrap_or(0)) < 60);
        // Narrow lanes retain the words and time, not only the coloured rectangle: a cluster whose text or
        // marks would not fit a lane's block is a count to open instead (015 FR-005).
        // A lesson with the whole column has the room for its words and every mark.
        let dense = lanes > 1 && cluster.iter().any(|&(idx, _, _)| {
            let s = &slots[idx];
            let text = s.title.chars().count() + s.sub.chars().count() + s.subjects.iter().map(|n| n.label.chars().count()).sum::<usize>();
            (lanes == 4 && text > 8) || (lanes == 3 && text > 24) || (lanes == 2 && text > 48) || s.session_marks.len() + s.marks.len() > 1
        });
        if lanes > 4 || too_short || dense {
            if let Some(&(_, start, _)) = cluster.first() {
                overflow.push(GridOverflow {
                    classes: WeekGrid::place(start, cluster.iter().map(|i| i.2).max().unwrap_or(start + 60)),
                    slots: cluster
                        .iter()
                        .map(|&(i, _, _)| {
                            hidden.insert(i);
                            slots[i].clone()
                        })
                        .collect(),
                    lanes: 0,
                });
            }
            return;
        }
        if lanes >= 2 {
            // Also a count-and-select cell, from copies made before the lanes are written on the blocks: the
            // table's own width decides which of the two is shown (015 FR-005).
            if let Some(&(_, start, _)) = cluster.first() {
                overflow.push(GridOverflow {
                    classes: WeekGrid::place(start, cluster.iter().map(|i| i.2).max().unwrap_or(start + 60)),
                    slots: cluster.iter().map(|&(i, _, _)| slots[i].clone()).collect(),
                    lanes,
                });
            }
            for (idx, lane) in assigned {
                let c = &mut slots[idx].classes;
                let cleaned: Vec<&str> = c.split_whitespace().filter(|t| !t.starts_with("wg-c")).collect();
                *c = format!("{} wg-c{lanes}-{lane}", cleaned.join(" ")).trim().to_string();
            }
        }
    };

    for item in items {
        if !cluster.is_empty() && item.1 >= cluster_end {
            flush(&cluster, slots);
            cluster.clear();
            cluster_end = 0;
        }
        cluster_end = cluster_end.max(item.2);
        cluster.push(item);
    }
    flush(&cluster, slots);
    let mut index = 0;
    slots.retain(|_| {
        let keep = !hidden.contains(&index);
        index += 1;
        keep
    });
    overflow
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
    use super::{GridDay, GridSlot, WeekGrid, badge_text};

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
    }

    #[test]
    fn hours_follow_the_sessions_and_empty_weeks_have_a_default() {
        assert_eq!(super::grid_hours(Some(8 * 60), Some(11 * 60 + 15)), (8, 4));
        assert_eq!(super::grid_hours(Some(3 * 60), Some(23 * 60 + 30)), (3, 21));
        assert_eq!(super::grid_hours(None, None), (6, 12));
        assert!(WeekGrid::place(0, 23 * 60).contains("wg-lh23"));
    }

    #[test]
    fn excessive_or_short_clusters_have_selectable_overflow_not_reused_lanes() {
        for (count, end) in [(5, "09:00"), (1, "08:05")] {
            let slots = (0..count).map(|i| GridSlot { id: i.to_string(), href: format!("/session/{i}"), start: "08:00".into(), end: end.into(), classes: WeekGrid::place(480, 540), ..GridSlot::default() }).collect();
            let mut g = WeekGrid { days: vec![GridDay { slots, ..GridDay::default() }], ..WeekGrid::default() };
            g.assign_lanes();
            assert_eq!(g.days[0].overflow.len(), 1);
            assert_eq!(g.days[0].overflow[0].slots.len(), count);
            assert!(g.days[0].slots.is_empty());
        }
    }

    #[test]
    fn three_and_four_concurrent_sessions_have_distinct_lanes() {
        for count in [3, 4] {
            let slots = (0..count).map(|i| GridSlot { id: i.to_string(), start: "08:00".into(), end: "09:00".into(), classes: WeekGrid::place(480, 540), ..GridSlot::default() }).collect();
            let mut g = WeekGrid { days: vec![GridDay { slots, ..GridDay::default() }], ..WeekGrid::default() };
            g.assign_lanes();
            for (i, s) in g.days[0].slots.iter().enumerate() {
                assert!(s.classes.contains(&format!("wg-c{count}-{i}")));
            }
            // The lanes are also offered as one count-and-select cell of copies without lane classes (015 FR-005).
            assert_eq!(g.days[0].overflow.len(), 1);
            assert_eq!(g.days[0].overflow[0].lanes, count);
            assert_eq!(g.days[0].overflow[0].slots.len(), count);
            assert!(g.days[0].overflow[0].slots.iter().all(|s| !s.classes.contains("wg-c")));
        }
    }

    #[test]
    fn assigning_lanes_twice_keeps_each_session_once() {
        let slots = (0..2).map(|i| GridSlot { id: i.to_string(), start: "08:00".into(), end: "09:00".into(), classes: WeekGrid::place(480, 540), ..GridSlot::default() }).collect();
        let mut g = WeekGrid { days: vec![GridDay { slots, ..GridDay::default() }], ..WeekGrid::default() };
        g.assign_lanes();
        g.assign_lanes();
        assert_eq!(g.days[0].slots.len(), 2, "the copies in the count-and-select cell are not blocks of the day");
        assert_eq!(g.days[0].overflow.len(), 1);
        assert_eq!(g.days[0].overflow[0].slots.len(), 2);
    }

    #[test]
    fn assign_lanes_splits_overlapping_slots_and_leaves_sequential_slots_full_width() {
        let slot = |id: &str, start: &str, end: &str| GridSlot { id: id.into(), start: start.into(), end: end.into(), classes: "wg-h8 wg-m0 wg-lh1 wg-lm0".into(), ..GridSlot::default() };
        let mut grid =
            WeekGrid { days: vec![GridDay { weekday: 0, name: "الأحد".into(), slots: vec![slot("a", "08:00", "09:00"), slot("b", "08:00", "09:00"), slot("c", "09:00", "10:00")], ..GridDay::default() }], ..WeekGrid::default() };
        grid.assign_lanes();
        assert!(grid.days[0].slots[0].classes.contains("wg-c2-0"));
        assert!(grid.days[0].slots[1].classes.contains("wg-c2-1"));
        assert!(!grid.days[0].slots[2].classes.contains("wg-c"), "back-to-back 09:00 is not overlapping");
    }

    /// 015 FR-005: a covered lesson has two marks and the whole column: its group, time and room stay readable.
    #[test]
    fn a_lesson_alone_keeps_its_words_whatever_its_marks() {
        let slot = GridSlot { id: "a".into(), start: "08:00".into(), end: "09:00".into(), classes: "wg-h8 wg-m0 wg-lh1 wg-lm0".into(), marks: vec!["substitute".into(), "cover".into()], ..GridSlot::default() };
        let mut grid = WeekGrid { days: vec![GridDay { slots: vec![slot], ..GridDay::default() }], ..WeekGrid::default() };
        grid.assign_lanes();
        assert_eq!(grid.days[0].slots.len(), 1);
        assert!(grid.days[0].overflow.is_empty());
    }
}
