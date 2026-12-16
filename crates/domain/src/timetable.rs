//! Timetable rules (feature 003 T074): slot validation, clash and warning types, student-overlap
//! detection, the governing version of a date, the diff of two versions, the publication windows,
//! and the pure reference of the desired-session rule that `app.desired_sessions` implements in SQL
//! (research R3, R4, R9; FR-011 to FR-013, FR-017). No I/O.
//!
//! Times are school-local `NaiveTime`s and dates school-local `NaiveDate`s, never converted: a
//! daylight-saving change cannot move a session (FR-017, research R1). Ranges are half-open.
//!
//! The budget the database side is tested against is fixed here so it is not left implicit (research
//! R4 and R14, pilot scale of plan.md):
//!
//! | Step | Expected rows | Round trips (including `BEGIN`, `begin_request` or `begin_job`, `COMMIT`) |
//! |---|---|---|
//! | Generation window (14 days), pilot school (about 150 sessions a week) | at most about 300 | 4 for a queue message (`BEGIN`, `begin_job`, one statement that runs the upsert and the withdraw of `app.desired_sessions`, `COMMIT`) |
//! | Generation window, a 100-group school | at most about 1,200 | 4 |
//! | Publish, first window synchronous | at most about 300 | about 9 in all, plus one queue batch send |
//! | Messages queued per publish | at most 8 for a 16-week term (one per further 14-day window) | one batch send |
//! | Daily catch-up | one message per school | one batch send, no reconcile work in the tick |
//!
//! A handler run touches one window and never more.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Days, NaiveDate, NaiveTime, Timelike};
use uuid::Uuid;

use crate::calendar::iso_weekday;

/// The step of every time of a slot, in minutes (the editor, the island and the Android sheet all snap to it).
pub const STEP_MINUTES: u32 = 5;

/// The length of one generation window, in days (research R4).
pub const WINDOW_DAYS: u64 = 14;

/// The longest label of a timetable version, in characters.
pub const LABEL_MAX: usize = 120;

// ---------------------------------------------------------------------------------------------
// Input rules. Each returns the Fluent message id of the refusal, like `calendar` and `groups`.

/// A time of a slot, `HH:MM`, on a 5-minute step.
pub fn slot_time(raw: &str) -> Result<NaiveTime, &'static str> {
    let time = crate::staff::parse_time(raw).map_err(|key| {
        if key == "validation-required" {
            key
        } else {
            "timetable-error-time-invalid"
        }
    })?;
    if time.minute() % STEP_MINUTES != 0 {
        return Err("timetable-error-time-step");
    }
    Ok(time)
}

/// A slot's start and end: both valid and the start before the end. The error says which field.
pub fn slot_times(
    start: &str,
    end: &str,
) -> Result<(NaiveTime, NaiveTime), (&'static str, &'static str)> {
    let start = slot_time(start).map_err(|key| ("start_time", key))?;
    let end = slot_time(end).map_err(|key| ("end_time", key))?;
    if start >= end {
        return Err(("end_time", "timetable-error-time-order"));
    }
    Ok((start, end))
}

/// `HH:MM`, the form the API sends and a `<input type="time">` takes.
pub fn format_time(time: NaiveTime) -> String {
    format!("{:02}:{:02}", time.hour(), time.minute())
}

/// The label of a version: trimmed, not blank, at most [`LABEL_MAX`] characters.
pub fn label(raw: &str) -> Result<String, &'static str> {
    crate::calendar::label(raw)
}

/// The kind of a version.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Regular,
    Special,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Regular => "regular",
            Kind::Special => "special",
        }
    }

    pub fn parse(text: &str) -> Option<Kind> {
        match text {
            "regular" => Some(Kind::Regular),
            "special" => Some(Kind::Special),
            _ => None,
        }
    }
}

/// The dates of a version as a form or the API sends them: the first day and, for a special version,
/// the exclusive end. A regular draft has no end (it is open until a later version supersedes it); a
/// special one needs an end after its start. Never before `today` (research R6).
pub fn check_range(
    kind: Kind,
    effective_from: NaiveDate,
    effective_to: Option<NaiveDate>,
    today: NaiveDate,
) -> Result<(), (&'static str, &'static str)> {
    if effective_from < today {
        return Err(("effective_from", "effective_date_in_past"));
    }
    match (kind, effective_to) {
        (Kind::Regular, Some(_)) => Err(("effective_to", "timetable-error-regular-open")),
        (Kind::Special, None) => Err(("effective_to", "validation-required")),
        (Kind::Special, Some(to)) if to <= effective_from => {
            Err(("effective_to", "calendar-error-range-order"))
        }
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------------------------------------
// Clashes and warnings

/// What a hard clash is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClashResource {
    Group,
    Room,
    Teacher,
}

impl ClashResource {
    pub fn as_str(self) -> &'static str {
        match self {
            ClashResource::Group => "group",
            ClashResource::Room => "room",
            ClashResource::Teacher => "teacher",
        }
    }

    /// The exclusion constraint of `timetable_slots` that raises it.
    pub fn from_constraint(name: &str) -> Option<ClashResource> {
        match name {
            "slots_group_excl" => Some(ClashResource::Group),
            "slots_room_excl" => Some(ClashResource::Room),
            "slots_teacher_excl" => Some(ClashResource::Teacher),
            _ => None,
        }
    }
}

/// A group, a room or a teacher booked twice: the row it is booked on and when (half-open times).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clash {
    pub resource: ClashResource,
    pub resource_id: Option<Uuid>,
    pub resource_name: String,
    /// The slot it clashes with (a draft check) ...
    pub slot_id: Option<Uuid>,
    /// ... or the session (a one-off change, feature 003 US5).
    pub session_id: Option<Uuid>,
    pub group_label: String,
    pub weekday: i16,
    pub date: Option<NaiveDate>,
    pub start: NaiveTime,
    pub end: NaiveTime,
}

/// Why a draft cannot be published, besides a clash.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BlockingCode {
    SlotClash,
    TeacherNotAssigned,
    TeacherInactive,
}

impl BlockingCode {
    pub fn as_str(self) -> &'static str {
        match self {
            BlockingCode::SlotClash => "slot_clash",
            BlockingCode::TeacherNotAssigned => "teacher_not_assigned",
            BlockingCode::TeacherInactive => "teacher_inactive",
        }
    }
}

/// A blocking item of a check or a preview.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blocking {
    pub code: BlockingCode,
    pub slot_id: Uuid,
    /// Set for a clash.
    pub clash: Option<Clash>,
    pub group_label: String,
    pub teacher_name: Option<String>,
    pub weekday: i16,
    pub start: NaiveTime,
    pub end: NaiveTime,
}

/// A warning never blocks (research R3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WarningCode {
    TeacherOutsideAvailability,
    StudentOverlap,
    NoTeacher,
    NoRoom,
    TeacherEndsDuring,
    GroupTermEnds,
    OutsideTeachingDays,
}

impl WarningCode {
    pub const ALL: [WarningCode; 7] = [
        WarningCode::TeacherOutsideAvailability,
        WarningCode::StudentOverlap,
        WarningCode::NoTeacher,
        WarningCode::NoRoom,
        WarningCode::TeacherEndsDuring,
        WarningCode::GroupTermEnds,
        WarningCode::OutsideTeachingDays,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            WarningCode::TeacherOutsideAvailability => "teacher_outside_availability",
            WarningCode::StudentOverlap => "student_overlap",
            WarningCode::NoTeacher => "no_teacher",
            WarningCode::NoRoom => "no_room",
            WarningCode::TeacherEndsDuring => "teacher_ends_during",
            WarningCode::GroupTermEnds => "group_term_ends",
            WarningCode::OutsideTeachingDays => "outside_teaching_days",
        }
    }

    /// The Fluent message of the warning.
    pub fn message_key(self) -> &'static str {
        match self {
            WarningCode::TeacherOutsideAvailability => {
                "timetable-warning-teacher_outside_availability"
            }
            WarningCode::StudentOverlap => "timetable-warning-student_overlap",
            WarningCode::NoTeacher => "timetable-warning-no_teacher",
            WarningCode::NoRoom => "timetable-warning-no_room",
            WarningCode::TeacherEndsDuring => "timetable-warning-teacher_ends_during",
            WarningCode::GroupTermEnds => "timetable-warning-group_term_ends",
            WarningCode::OutsideTeachingDays => "timetable-warning-outside_teaching_days",
        }
    }
}

/// One warning: the slots it is about, and for a student overlap how many students are in both groups.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    pub code: WarningCode,
    pub slot_ids: Vec<Uuid>,
    pub student_count: Option<i64>,
}

/// Whether two half-open time ranges overlap: 08:00-09:00 and 09:00-10:00 do not.
pub fn times_overlap(
    a_start: NaiveTime,
    a_end: NaiveTime,
    b_start: NaiveTime,
    b_end: NaiveTime,
) -> bool {
    a_start < b_end && b_start < a_end
}

/// One slot as the rules see it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotData {
    pub id: Uuid,
    pub slot_key: Uuid,
    pub group_id: Uuid,
    pub weekday: i16,
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub teacher_id: Option<Uuid>,
    pub room_id: Option<Uuid>,
}

/// The students that two overlapping slots of different groups share: one entry per pair of slots
/// with at least one student in both groups. `rosters` maps a group to its students on the day the
/// check looks at. The count is what the warning shows (research R3, FR-012).
pub fn student_overlaps(
    slots: &[SlotData],
    rosters: &BTreeMap<Uuid, BTreeSet<Uuid>>,
) -> Vec<(Uuid, Uuid, i64)> {
    let mut out = Vec::new();
    for (i, a) in slots.iter().enumerate() {
        for b in &slots[i + 1..] {
            if a.group_id == b.group_id
                || a.weekday != b.weekday
                || !times_overlap(a.start, a.end, b.start, b.end)
            {
                continue;
            }
            let (Some(ra), Some(rb)) = (rosters.get(&a.group_id), rosters.get(&b.group_id)) else {
                continue;
            };
            let shared = ra.intersection(rb).count() as i64;
            if shared > 0 {
                out.push((a.id, b.id, shared));
            }
        }
    }
    out
}

/// Whether a slot clashes with another of the same version on a group, a room or a teacher: the
/// resources they have in common. The database refuses these; the check recomputes them.
pub fn clash_resources(a: &SlotData, b: &SlotData) -> Vec<ClashResource> {
    let mut out = Vec::new();
    if a.id == b.id || a.weekday != b.weekday || !times_overlap(a.start, a.end, b.start, b.end) {
        return out;
    }
    if a.group_id == b.group_id {
        out.push(ClashResource::Group);
    }
    if a.room_id.is_some() && a.room_id == b.room_id {
        out.push(ClashResource::Room);
    }
    if a.teacher_id.is_some() && a.teacher_id == b.teacher_id {
        out.push(ClashResource::Teacher);
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Slot diff (the preview, research R9)

/// What changed in a slot between two versions of the same `slot_key`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Removed,
    Changed,
}

impl ChangeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ChangeKind::Added => "added",
            ChangeKind::Removed => "removed",
            ChangeKind::Changed => "changed",
        }
    }
}

/// One entry of the slot diff, matched by `slot_key`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotDiff {
    pub kind: ChangeKind,
    pub slot_key: Uuid,
    pub group_id: Uuid,
    pub before: Option<SlotData>,
    pub after: Option<SlotData>,
}

fn same_placement(a: &SlotData, b: &SlotData) -> bool {
    a.group_id == b.group_id
        && a.weekday == b.weekday
        && a.start == b.start
        && a.end == b.end
        && a.teacher_id == b.teacher_id
        && a.room_id == b.room_id
}

/// The diff of `after` against `before`, by `slot_key`: added, removed, and changed in day, time,
/// room, teacher or group. Unchanged slots are not listed. Ordered by weekday, start time and key.
pub fn diff_slots(before: &[SlotData], after: &[SlotData]) -> Vec<SlotDiff> {
    let old: BTreeMap<Uuid, &SlotData> = before.iter().map(|s| (s.slot_key, s)).collect();
    let new: BTreeMap<Uuid, &SlotData> = after.iter().map(|s| (s.slot_key, s)).collect();
    let mut out = Vec::new();
    for (key, n) in &new {
        match old.get(key) {
            None => out.push(SlotDiff {
                kind: ChangeKind::Added,
                slot_key: *key,
                group_id: n.group_id,
                before: None,
                after: Some((*n).clone()),
            }),
            Some(o) if !same_placement(o, n) => out.push(SlotDiff {
                kind: ChangeKind::Changed,
                slot_key: *key,
                group_id: n.group_id,
                before: Some((*o).clone()),
                after: Some((*n).clone()),
            }),
            Some(_) => {}
        }
    }
    for (key, o) in &old {
        if !new.contains_key(key) {
            out.push(SlotDiff {
                kind: ChangeKind::Removed,
                slot_key: *key,
                group_id: o.group_id,
                before: Some((*o).clone()),
                after: None,
            });
        }
    }
    out.sort_by_key(|d| {
        let s = d.after.as_ref().or(d.before.as_ref());
        (s.map_or(0, |s| s.weekday), s.map(|s| s.start), d.slot_key)
    });
    out
}

// ---------------------------------------------------------------------------------------------
// Windows (research R4)

/// The 14-day windows that cover `[from, to)`, in order. The last may be shorter.
pub fn windows(from: NaiveDate, to: NaiveDate) -> Vec<(NaiveDate, NaiveDate)> {
    let mut out = Vec::new();
    let mut start = from;
    while start < to {
        let end = start
            .checked_add_days(Days::new(WINDOW_DAYS))
            .map_or(to, |e| e.min(to));
        out.push((start, end));
        start = end;
    }
    out
}

/// A date range `[from, to)`.
pub type Range = (NaiveDate, NaiveDate);

/// The first window of a range and what remains after it.
pub fn first_window(from: NaiveDate, to: NaiveDate) -> Option<(Range, Option<Range>)> {
    let first = windows(from, to).into_iter().next()?;
    let rest = (first.1 < to).then_some((first.1, to));
    Some((first, rest))
}

// ---------------------------------------------------------------------------------------------
// The pure reference of the desired-session rule (research R4). `app.desired_sessions` is compared
// with it over generated data (tests/access/tests/desired_sessions_diff.rs).

/// A version as the rule sees it. `governs` is true for a version that is published or superseded
/// (a withdrawn, discarded or draft version governs nothing).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionData {
    pub id: Uuid,
    pub kind: Kind,
    pub governs: bool,
    pub effective_from: NaiveDate,
    /// Exclusive.
    pub effective_to: Option<NaiveDate>,
}

impl VersionData {
    fn covers(&self, day: NaiveDate) -> bool {
        self.governs && self.effective_from <= day && self.effective_to.is_none_or(|to| day < to)
    }
}

/// The version that governs a date: the special one covering it if there is one, otherwise the
/// regular one covering it (research R2, R4). Among several candidates of one kind the latest start wins.
pub fn governing_version(versions: &[VersionData], day: NaiveDate) -> Option<&VersionData> {
    let best = |kind: Kind| {
        versions
            .iter()
            .filter(|v| v.kind == kind && v.covers(day))
            .max_by_key(|v| (v.effective_from, v.id))
    };
    best(Kind::Special).or_else(|| best(Kind::Regular))
}

/// A group as the rule sees it: its programme, its term and whether it is archived.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupData {
    pub id: Uuid,
    pub programme_id: Uuid,
    pub term_starts: NaiveDate,
    /// Exclusive.
    pub term_ends: NaiveDate,
    pub archived: bool,
}

/// A published holiday or closure, covering `[starts_on, ends_on)` for every programme or one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExceptionData {
    pub id: Uuid,
    /// `holiday` or `closure`.
    pub kind: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub programme_id: Option<Uuid>,
}

/// A slot of a version, for the reference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionSlot {
    pub timetable_id: Uuid,
    pub data: SlotData,
}

/// A session that should exist.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DesiredSession {
    pub group_id: Uuid,
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub teacher_id: Option<Uuid>,
    pub room_id: Option<Uuid>,
    pub slot_key: Uuid,
    pub timetable_slot_id: Uuid,
    pub timetable_id: Uuid,
    /// `scheduled`, or `cancelled` for a holiday or closure.
    pub cancelled: bool,
    /// `holiday` or `closure` when `cancelled`.
    pub cancel_reason: Option<String>,
    pub cancel_exception_id: Option<Uuid>,
}

/// The reference of `app.desired_sessions(from, to)`: for each date of `[from, to)` the slots of the
/// governing version on that weekday, for groups that are not archived and whose term contains the
/// date, cancelled when a published exception covers the date and the group's programme (the one
/// that starts first, then the lowest id, when several do). Sorted by date, then slot key.
pub fn desired_sessions(
    versions: &[VersionData],
    slots: &[VersionSlot],
    groups: &[GroupData],
    exceptions: &[ExceptionData],
    from: NaiveDate,
    to: NaiveDate,
) -> Vec<DesiredSession> {
    let group_of: BTreeMap<Uuid, &GroupData> = groups.iter().map(|g| (g.id, g)).collect();
    let mut out = Vec::new();
    let mut day = from;
    while day < to {
        if let Some(version) = governing_version(versions, day) {
            let weekday = iso_weekday(day);
            for slot in slots
                .iter()
                .filter(|s| s.timetable_id == version.id && s.data.weekday == weekday)
            {
                let Some(group) = group_of.get(&slot.data.group_id) else {
                    continue;
                };
                if group.archived || !(group.term_starts <= day && day < group.term_ends) {
                    continue;
                }
                let exception = exceptions
                    .iter()
                    .filter(|e| {
                        e.starts_on <= day
                            && day < e.ends_on
                            && e.programme_id.is_none_or(|p| p == group.programme_id)
                    })
                    .min_by_key(|e| (e.starts_on, e.id));
                out.push(DesiredSession {
                    group_id: slot.data.group_id,
                    date: day,
                    start: slot.data.start,
                    end: slot.data.end,
                    teacher_id: slot.data.teacher_id,
                    room_id: slot.data.room_id,
                    slot_key: slot.data.slot_key,
                    timetable_slot_id: slot.data.id,
                    timetable_id: version.id,
                    cancelled: exception.is_some(),
                    cancel_reason: exception.map(|e| e.kind.clone()),
                    cancel_exception_id: exception.map(|e| e.id),
                });
            }
        }
        day = day.checked_add_days(Days::new(1)).unwrap_or(to);
    }
    out.sort_by_key(|d| (d.date, d.slot_key));
    out
}

/// The exclusive end of the range a publication of a version affects (research R4): a special version
/// ends where it ends; a regular one runs to the end of the furthest term of the groups it schedules
/// (`furthest_term_end`), and at least one day past `from`.
pub fn affected_to(
    kind: Kind,
    from: NaiveDate,
    effective_to: Option<NaiveDate>,
    furthest_term_end: Option<NaiveDate>,
) -> NaiveDate {
    let next_day = from.checked_add_days(Days::new(1)).unwrap_or(from);
    let to = match kind {
        Kind::Special => effective_to.or(furthest_term_end),
        Kind::Regular => furthest_term_end,
    };
    to.filter(|t| *t > from).unwrap_or(next_day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn t(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn slot(
        n: u128,
        key: u128,
        group: u128,
        weekday: i16,
        start: (u32, u32),
        end: (u32, u32),
    ) -> SlotData {
        SlotData {
            id: id(n),
            slot_key: id(key),
            group_id: id(group),
            weekday,
            start: t(start.0, start.1),
            end: t(end.0, end.1),
            teacher_id: None,
            room_id: None,
        }
    }

    #[test]
    fn slot_times_are_on_a_five_minute_step_and_ordered() {
        assert_eq!(slot_times("08:00", "09:05"), Ok((t(8, 0), t(9, 5))));
        assert_eq!(
            slot_times("08:03", "09:00"),
            Err(("start_time", "timetable-error-time-step"))
        );
        assert_eq!(
            slot_times("09:00", "09:00"),
            Err(("end_time", "timetable-error-time-order"))
        );
        assert_eq!(
            slot_times("10:00", "09:00"),
            Err(("end_time", "timetable-error-time-order"))
        );
        assert_eq!(
            slot_times("", "09:00"),
            Err(("start_time", "validation-required"))
        );
        assert_eq!(
            slot_times("8:00", "09:00"),
            Err(("start_time", "timetable-error-time-invalid"))
        );
        assert_eq!(format_time(t(7, 5)), "07:05");
    }

    #[test]
    fn a_version_range_follows_its_kind() {
        let today = d(2026, 12, 1);
        assert_eq!(check_range(Kind::Regular, today, None, today), Ok(()));
        assert_eq!(
            check_range(Kind::Regular, d(2026, 11, 30), None, today),
            Err(("effective_from", "effective_date_in_past"))
        );
        assert!(check_range(Kind::Regular, today, Some(d(2026, 12, 20)), today).is_err());
        assert_eq!(
            check_range(Kind::Special, today, None, today),
            Err(("effective_to", "validation-required"))
        );
        assert_eq!(
            check_range(Kind::Special, today, Some(today), today),
            Err(("effective_to", "calendar-error-range-order"))
        );
        assert_eq!(
            check_range(Kind::Special, today, Some(d(2026, 12, 22)), today),
            Ok(())
        );
    }

    #[test]
    fn nine_after_nine_is_not_an_overlap() {
        assert!(!times_overlap(t(8, 0), t(9, 0), t(9, 0), t(10, 0)));
        assert!(times_overlap(t(8, 0), t(9, 0), t(8, 59), t(10, 0)));
        let a = slot(1, 1, 1, 7, (8, 0), (9, 0));
        let b = slot(2, 2, 1, 7, (9, 0), (10, 0));
        assert!(clash_resources(&a, &b).is_empty());
    }

    #[test]
    fn clashes_name_the_shared_resource() {
        let mut a = slot(1, 1, 1, 7, (8, 0), (9, 0));
        let mut b = slot(2, 2, 2, 7, (8, 30), (9, 30));
        a.teacher_id = Some(id(9));
        b.teacher_id = Some(id(9));
        a.room_id = Some(id(5));
        b.room_id = Some(id(6));
        assert_eq!(clash_resources(&a, &b), vec![ClashResource::Teacher]);
        b.room_id = Some(id(5));
        b.group_id = id(1);
        assert_eq!(
            clash_resources(&a, &b),
            vec![
                ClashResource::Group,
                ClashResource::Room,
                ClashResource::Teacher
            ]
        );
        b.weekday = 1;
        assert!(clash_resources(&a, &b).is_empty());
        assert_eq!(
            ClashResource::from_constraint("slots_room_excl"),
            Some(ClashResource::Room)
        );
        assert_eq!(ClashResource::from_constraint("other"), None);
    }

    #[test]
    fn student_overlaps_count_the_students_in_both_groups() {
        let slots = [
            slot(1, 1, 1, 7, (8, 0), (9, 0)),
            slot(2, 2, 2, 7, (8, 30), (9, 30)),
            slot(3, 3, 3, 7, (9, 0), (10, 0)),
            slot(4, 4, 2, 1, (8, 0), (9, 0)),
        ];
        let mut rosters = BTreeMap::new();
        rosters.insert(id(1), BTreeSet::from([id(100), id(101), id(102)]));
        rosters.insert(id(2), BTreeSet::from([id(101), id(102), id(103)]));
        rosters.insert(id(3), BTreeSet::from([id(101)]));
        let found = student_overlaps(&slots, &rosters);
        // 1 and 2 overlap in time and share two students; 2 and 3 overlap (08:30-09:30 and 09:00-10:00) and share one;
        // 1 and 3 touch only; slot 4 is on another day.
        assert_eq!(found, vec![(id(1), id(2), 2), (id(2), id(3), 1)]);
    }

    #[test]
    fn the_diff_matches_by_slot_key() {
        let a = slot(1, 10, 1, 7, (8, 0), (9, 0));
        let b = slot(2, 20, 1, 1, (10, 0), (11, 0));
        let gone = slot(3, 30, 2, 2, (8, 0), (9, 0));
        // The clone keeps the key and gets a new id; one slot moves, one is added, one is removed.
        let a2 = slot(11, 10, 1, 7, (8, 0), (9, 0));
        let mut b2 = slot(12, 20, 1, 1, (10, 0), (11, 0));
        b2.start = t(10, 30);
        b2.end = t(11, 30);
        let new = slot(13, 40, 3, 3, (9, 0), (10, 0));
        let diff = diff_slots(&[a, b, gone], &[a2, b2, new]);
        let kinds: Vec<_> = diff.iter().map(|d| (d.kind, d.slot_key)).collect();
        assert_eq!(
            kinds,
            vec![
                (ChangeKind::Changed, id(20)),
                (ChangeKind::Removed, id(30)),
                (ChangeKind::Added, id(40))
            ]
        );
        assert_eq!(diff_slots(&[], &[]), vec![]);
    }

    #[test]
    fn windows_cover_the_range_in_fourteen_day_steps() {
        let w = windows(d(2026, 12, 6), d(2027, 3, 28));
        assert_eq!(w.len(), 8, "16 weeks is 8 windows");
        assert_eq!(w[0], (d(2026, 12, 6), d(2026, 12, 20)));
        assert_eq!(w.last().unwrap().1, d(2027, 3, 28));
        assert_eq!(windows(d(2026, 12, 6), d(2026, 12, 6)), vec![]);
        assert_eq!(
            windows(d(2026, 12, 6), d(2026, 12, 9)),
            vec![(d(2026, 12, 6), d(2026, 12, 9))]
        );
        let (first, rest) = first_window(d(2026, 12, 6), d(2027, 3, 28)).unwrap();
        assert_eq!(first, (d(2026, 12, 6), d(2026, 12, 20)));
        assert_eq!(rest, Some((d(2026, 12, 20), d(2027, 3, 28))));
        assert_eq!(
            first_window(d(2026, 12, 6), d(2026, 12, 10)).unwrap().1,
            None
        );
    }

    fn version(
        n: u128,
        kind: Kind,
        governs: bool,
        from: NaiveDate,
        to: Option<NaiveDate>,
    ) -> VersionData {
        VersionData {
            id: id(n),
            kind,
            governs,
            effective_from: from,
            effective_to: to,
        }
    }

    #[test]
    fn a_special_version_governs_its_dates_and_the_regular_one_resumes() {
        let versions = [
            version(1, Kind::Regular, true, d(2026, 9, 1), None),
            version(2, Kind::Special, true, d(2027, 3, 1), Some(d(2027, 3, 29))),
            version(3, Kind::Special, false, d(2027, 5, 1), Some(d(2027, 5, 8))),
        ];
        let on = |day| governing_version(&versions, day).map(|v| v.id);
        assert_eq!(on(d(2026, 8, 31)), None);
        assert_eq!(on(d(2027, 2, 28)), Some(id(1)));
        assert_eq!(on(d(2027, 3, 1)), Some(id(2)));
        assert_eq!(on(d(2027, 3, 28)), Some(id(2)));
        assert_eq!(on(d(2027, 3, 29)), Some(id(1)), "the end is exclusive");
        assert_eq!(
            on(d(2027, 5, 2)),
            Some(id(1)),
            "a withdrawn special governs nothing"
        );
    }

    #[test]
    fn a_superseded_regular_version_governs_until_its_end() {
        let versions = [
            version(1, Kind::Regular, true, d(2026, 9, 1), Some(d(2026, 12, 6))),
            version(2, Kind::Regular, true, d(2026, 12, 6), None),
        ];
        assert_eq!(
            governing_version(&versions, d(2026, 12, 5)).map(|v| v.id),
            Some(id(1))
        );
        assert_eq!(
            governing_version(&versions, d(2026, 12, 6)).map(|v| v.id),
            Some(id(2))
        );
    }

    #[test]
    fn the_reference_skips_archived_groups_other_terms_and_cancels_on_holidays() {
        let versions = [version(1, Kind::Regular, true, d(2026, 12, 1), None)];
        let sunday = d(2026, 12, 6);
        assert_eq!(iso_weekday(sunday), 7);
        let slots = [
            VersionSlot {
                timetable_id: id(1),
                data: slot(1, 10, 1, 7, (8, 0), (9, 0)),
            },
            VersionSlot {
                timetable_id: id(1),
                data: slot(2, 20, 2, 7, (8, 0), (9, 0)),
            },
            VersionSlot {
                timetable_id: id(1),
                data: slot(3, 30, 3, 7, (8, 0), (9, 0)),
            },
            VersionSlot {
                timetable_id: id(9),
                data: slot(4, 40, 1, 7, (8, 0), (9, 0)),
            },
        ];
        let groups = [
            GroupData {
                id: id(1),
                programme_id: id(50),
                term_starts: d(2026, 9, 1),
                term_ends: d(2027, 1, 1),
                archived: false,
            },
            GroupData {
                id: id(2),
                programme_id: id(51),
                term_starts: d(2026, 9, 1),
                term_ends: d(2026, 12, 13),
                archived: true,
            },
            GroupData {
                id: id(3),
                programme_id: id(51),
                term_starts: d(2027, 1, 1),
                term_ends: d(2027, 4, 1),
                archived: false,
            },
        ];
        let holiday = ExceptionData {
            id: id(70),
            kind: "holiday".into(),
            starts_on: d(2026, 12, 13),
            ends_on: d(2026, 12, 20),
            programme_id: Some(id(50)),
        };
        let got = desired_sessions(
            &versions,
            &slots,
            &groups,
            &[holiday],
            d(2026, 12, 1),
            d(2026, 12, 21),
        );
        let summary: Vec<_> = got
            .iter()
            .map(|s| (s.date, s.slot_key, s.cancelled, s.cancel_reason.clone()))
            .collect();
        assert_eq!(
            summary,
            vec![
                (d(2026, 12, 6), id(10), false, None),
                (d(2026, 12, 13), id(10), true, Some("holiday".to_string())),
                (d(2026, 12, 20), id(10), false, None),
            ]
        );
    }

    #[test]
    fn the_affected_range_ends_with_the_special_version_or_the_furthest_term() {
        let from = d(2026, 12, 6);
        assert_eq!(
            affected_to(
                Kind::Special,
                from,
                Some(d(2026, 12, 20)),
                Some(d(2027, 3, 1))
            ),
            d(2026, 12, 20)
        );
        assert_eq!(
            affected_to(Kind::Regular, from, None, Some(d(2027, 3, 1))),
            d(2027, 3, 1)
        );
        assert_eq!(
            affected_to(Kind::Regular, from, None, None),
            d(2026, 12, 7),
            "at least one day"
        );
        assert_eq!(
            affected_to(Kind::Regular, from, None, Some(from)),
            d(2026, 12, 7)
        );
    }

    #[test]
    fn warning_codes_have_a_message_each() {
        for code in WarningCode::ALL {
            assert!(code.message_key().ends_with(code.as_str()));
        }
        assert_eq!(WarningCode::ALL.len(), 7);
    }
}
