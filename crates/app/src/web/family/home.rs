//! The family homes in the Waha layout (012 US3, FR-023, FR-024; T035, T037): for the selected
//! child (a guardian) or the student's own record, today's mark with the arrival session, the week as
//! one mark per school day, quick actions, the latest notice and the next school day's sessions.
//!
//! Every read keeps its own guard: the child is reached through `crate::family::load_child` (the
//! relationship policy), attendance through the link's `receives_attendance` and released marks
//! only, the week through `family_week`'s folded reach. `?child=` only chooses among the children
//! the guardian is linked to today; any other id falls back to the first linked child.

use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::Response;
use chrono::{Datelike, Duration, NaiveDate};
use db::context::Actor;
use domain::attendance::Mark;
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::render::SchoolFormat;
use crate::ui::Stat;

/// One child of the switcher.
#[derive(Clone, Debug)]
pub struct ChildTab {
    pub name: String,
    /// «غير مسجّل» for a child no longer enrolled; empty otherwise.
    pub note: String,
    pub href: String,
    pub selected: bool,
}

/// One school day of the week strip.
#[derive(Clone, Debug)]
pub struct Day {
    pub label: String,
    /// `present`, `absent`, `late`, `excused` or `unmarked`.
    pub kind: &'static str,
    pub word: String,
    pub today: bool,
}

#[derive(Clone, Debug)]
pub struct NextSession {
    pub time: String,
    pub group: String,
    pub detail: String,
}

/// What a family home shows for one child.
#[derive(Clone, Debug, Default)]
pub struct FamilyView {
    pub name: String,
    pub show_attendance: bool,
    /// «غير مسجّل» for a child no longer enrolled (history only); empty otherwise.
    pub note: String,
    pub meta: String,
    pub profile_href: String,
    /// 029: the pupil's progress; empty hides the link.
    pub progress_href: String,
    pub today_title: String,
    pub today_kind: &'static str,
    pub today_word: String,
    pub today_text: String,
    pub week_title: String,
    pub week_summary: String,
    pub week: Vec<Day>,
    pub next_title: String,
    pub next: Vec<NextSession>,
    pub next_empty: String,
}

fn rank(m: Mark) -> u8 {
    match m {
        Mark::Absent => 0,
        Mark::Late => 1,
        Mark::Excused => 2,
        Mark::Present => 3,
    }
}

pub fn kind(m: Mark) -> &'static str {
    match m {
        Mark::Present => "present",
        Mark::Absent => "absent",
        Mark::Late => "late",
        Mark::Excused => "excused",
    }
}

/// The school days of the week of `today` (from its first teaching day), at most five.
pub fn school_week(today: NaiveDate, weekend: &[i16]) -> Vec<NaiveDate> {
    let is_weekend = |d: NaiveDate| weekend.contains(&(d.weekday().number_from_monday() as i16));
    // The first teaching day on or before today (a weekend day belongs to the week just ended).
    let mut start = today;
    for _ in 0..7 {
        if !is_weekend(start) {
            break;
        }
        start -= Duration::days(1);
    }
    for _ in 0..6 {
        let prev = start - Duration::days(1);
        if is_weekend(prev) || (weekend.is_empty() && start.weekday().number_from_monday() == 1) {
            break;
        }
        start = prev;
    }
    let days: Vec<NaiveDate> = (0..7).map(|i| start + Duration::days(i)).filter(|d| !is_weekend(*d)).collect();
    // Six teaching days (a one-day weekend): keep the five that end on today once today is the sixth.
    let from = days.iter().position(|d| *d == today).map_or(0, |i| i.saturating_sub(4));
    days.into_iter().skip(from).take(5).collect()
}

/// Builds a family view from what the guarded reads returned. `entries` are released marks of the
/// week; `sessions` include today and the next school days.
#[allow(clippy::too_many_arguments)]
pub fn view(
    name: String,
    school_number: &str,
    profile_href: String,
    show_attendance: bool,
    entries: &[db::registers::FamilyEntry],
    sessions: &[db::timetable::reads::SessionView],
    today: NaiveDate,
    weekend: &[i16],
    female: bool,
    fmt: &SchoolFormat,
    tr: Translator,
) -> FamilyView {
    let weekday = |d: NaiveDate| tr.t(&format!("weekday-{}", d.weekday().number_from_monday()));
    let word = |m: Mark| crate::homes::mark_word(tr, kind(m));
    let mut todays: Vec<&db::registers::FamilyEntry> = entries.iter().filter(|e| e.register_date == today).collect();
    todays.sort_by_key(|e| e.start_time);
    let (today_kind, today_word, today_text) = match todays.first() {
        Some(e) => {
            let time = e.start_time.map(|t| fmt.digits(&t.format("%H:%M").to_string())).unwrap_or_default();
            let key = format!("family-today-{}", kind(e.mark));
            // The sentence agrees with the child (FR-019): the recorded sex of the student.
            let gender = if female { i18n::Gender::Female } else { i18n::Gender::Male };
            let text = tr.t_args(&key, &Args::new().str("group", e.group_label.clone()).gender(gender));
            // A daily register has no session time; a session register shows when it started.
            (kind(e.mark), word(e.mark), if time.is_empty() { text } else { format!("{text} · {time}") })
        }
        None => ("neutral", String::new(), tr.t(if sessions.iter().any(|s| s.date == today && s.status != "cancelled") {
            "family-today-not-published"
        } else {
            "family-today-no-class"
        })),
    };
    let mut counts = [0usize; 4];
    let week: Vec<Day> = school_week(today, weekend)
        .into_iter()
        .filter(|d| *d <= today)
        .map(|d| {
            let mark = entries.iter().filter(|e| e.register_date == d).map(|e| e.mark).min_by_key(|m| rank(*m));
            if let Some(m) = mark {
                counts[rank(m) as usize] += 1;
            }
            Day {
                label: if d == today { tr.t("family-today-word") } else { weekday(d) },
                kind: mark.map_or("unmarked", kind),
                word: mark.map_or_else(|| tr.t("mark-unmarked"), word),
                today: d == today,
            }
        })
        .collect();
    let week_summary = [Mark::Present, Mark::Late, Mark::Absent, Mark::Excused]
        .into_iter()
        .filter(|m| counts[rank(*m) as usize] > 0)
        .map(|m| format!("{} {}", word(m), fmt.digits(&counts[rank(m) as usize].to_string())))
        .collect::<Vec<_>>()
        .join(" · ");
    let next_day = sessions.iter().filter(|s| s.date > today && s.status != "cancelled").map(|s| s.date).min();
    let next: Vec<NextSession> = next_day
        .map(|d| {
            sessions
                .iter()
                .filter(|s| s.date == d && s.status != "cancelled")
                .map(|s| NextSession {
                    time: fmt.time_range(s.start, s.end),
                    group: s.group_label.clone(),
                    detail: [s.room_name.clone(), s.teacher_name.clone()].into_iter().flatten().collect::<Vec<_>>().join(" · "),
                })
                .collect()
        })
        .unwrap_or_default();
    FamilyView {
        name,
        show_attendance,
        note: String::new(),
        meta: fmt.digits(school_number),
        profile_href,
        progress_href: String::new(),
        today_title: tr.t_args("family-today-title", &Args::new().str("date", format!("{} {}", weekday(today), fmt.date(today)))),
        today_kind,
        today_word,
        today_text,
        week_title: tr.t("family-week-title"),
        week_summary,
        week,
        next_title: next_day.map(|d| fmt.session_day(d)).unwrap_or_else(|| tr.t("family-next-title")),
        next,
        next_empty: tr.t("family-next-none"),
    }
}

/// The child of a family page: the one asked for, else the last one opened, else the first. Only a child linked
/// today is ever chosen (T061), so an old or forged value changes nothing.
pub fn selected(linked: &[db::relationships::LinkedChild], asked: Option<&str>, last: Option<Uuid>) -> Option<Uuid> {
    let asked = asked.and_then(|a| Uuid::parse_str(a).ok());
    [asked, last]
        .into_iter()
        .flatten()
        .find(|id| linked.iter().any(|c| c.student_id == *id))
        .or_else(|| linked.first().map(|c| c.student_id))
}

/// The one selected child of Home, «الحضور» and «الأسبوع» (012 FR-023), per membership of this device.
fn child_cookie(actor: &Actor) -> String {
    format!("mb_child_{}", actor.membership_id.simple())
}

/// The last child opened on this device; the caller checks it against the linked children.
pub fn last_child(headers: &HeaderMap, actor: &Actor) -> Option<Uuid> {
    let name = child_cookie(actor);
    let value = headers.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).find_map(|v| crate::auth::cookie_value(v, &name))?;
    Uuid::parse_str(value).ok()
}

/// Remembers `child`, which the page has just checked.
pub fn remember_child(mut response: Response, actor: &Actor, child: Uuid) -> Response {
    let cookie = format!("{}={child}; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=31536000", child_cookie(actor));
    if let Ok(value) = HeaderValue::from_str(&cookie) {
        response.headers_mut().append(header::SET_COOKIE, value);
    }
    response
}

/// Quick actions (FR-023): call the school when it has a phone, message it (a new private enquiry).
pub fn actions(contact_phone: Option<&str>, root: &str, enquiry_child: Option<Uuid>, tr: Translator) -> Vec<Stat> {
    let mut list = Vec::new();
    if let Some(phone) = contact_phone.filter(|p| !p.trim().is_empty()) {
        list.push(Stat { kind: "phone".into(), label: tr.t("family-call"), value: format!("tel:{}", phone.replace(' ', "")) });
    }
    if let Some(child) = enquiry_child {
        list.push(Stat { kind: "message-circle".into(), label: tr.t("family-message"), value: format!("{root}/inbox/threads?child={child}#office-enquiry") });
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn the_week_runs_from_the_first_teaching_day() {
        // A Friday-Saturday weekend: Thursday 3 December 2026 belongs to the week from Sunday 29 November.
        let week = school_week(d(2026, 12, 3), &[5, 6]);
        assert_eq!(week, [d(2026, 11, 29), d(2026, 11, 30), d(2026, 12, 1), d(2026, 12, 2), d(2026, 12, 3)]);
        assert_eq!(school_week(d(2026, 11, 29), &[5, 6])[0], d(2026, 11, 29));
        // Saturday and Sunday off: Monday to Friday.
        assert_eq!(school_week(d(2026, 12, 3), &[6, 7])[0], d(2026, 11, 30));
        // One-day weekend (Friday): on Thursday the strip still ends on today.
        let six = school_week(d(2026, 12, 3), &[5]);
        assert_eq!((six.len(), six[4]), (5, d(2026, 12, 3)));
    }

    #[test]
    fn only_a_linked_child_can_be_selected() {
        let child = |n: u128| db::relationships::LinkedChild {
            student_id: Uuid::from_u128(n),
            name_ar: None,
            name_latin: Some(format!("c{n}")),
            status: "enrolled".into(),
            sex: domain::students::Sex::Female,
            relationship: "mother".into(),
            is_payer: true,
        };
        let linked = [child(1), child(2)];
        assert_eq!(selected(&linked, Some(&Uuid::from_u128(2).to_string()), None), Some(Uuid::from_u128(2)));
        assert_eq!(selected(&linked, Some(&Uuid::from_u128(9).to_string()), None), Some(Uuid::from_u128(1)), "not linked: the first");
        assert_eq!(selected(&linked, None, Some(Uuid::from_u128(2))), Some(Uuid::from_u128(2)), "012 FR-023: the last one opened");
        assert_eq!(selected(&linked, Some(&Uuid::from_u128(9).to_string()), Some(Uuid::from_u128(8))), Some(Uuid::from_u128(1)), "neither is linked");
        assert_eq!(selected(&linked, Some("x"), None), Some(Uuid::from_u128(1)));
        assert_eq!(selected(&[], Some(&Uuid::from_u128(2).to_string()), None), None);
    }
}
