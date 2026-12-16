//! How sessions are shown (feature 003 US5, US6; FR-018 to FR-020; contracts/web-routes.md "Marking
//! changes"): the rows of the teacher, family and office pages, the days of a week, and the holiday banner.
//!
//! A session whose room, time or teacher differs from the usual timetable shows the neutral chip "معدّلة"
//! and a second line with the usual value ("الغرفة ٣ بدل ٢"); a cancelled one shows "ملغاة" and, for an office
//! cancel, the reason text. The **word is always present**, so colour is never the only signal. A holiday or
//! a closure is a banner on its day, never a row (the rows the database holds for it are cancelled with the
//! reason `holiday` or `closure`). Times and rooms are plain text here; the templates isolate them for
//! right-to-left reading.

use std::collections::BTreeMap;

use chrono::{Datelike, NaiveDate};
use db::timetable::reads::{Mark, SessionView};
use i18n::{Args, Translator};

use crate::render::SchoolFormat;
use crate::ui::{
    DayShade, GridDay, GridSlot, GridTick, SessionMark, SlotSubject, WeekGrid, WeekNav, grid_hours,
};

/// How one subject's name shows on a cell (feature 019 data-model.md "Cell").
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Name {
    /// Not shown: the page is that subject's own week (FR-008).
    Hidden,
    /// Shown as text: the viewer may not open that subject.
    #[default]
    Plain,
    /// Shown as a link to that subject's week.
    Link(String),
}

/// The names of a cell's group, teacher and room, each with what the viewer may open.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubjectLinks {
    pub group: Name,
    pub teacher: Name,
    pub room: Name,
}

/// Where a cell leads: its primary link (the register or the session change; empty for none) and, on
/// the subject weeks only, its subject names. Without `subjects` a cell shows its group and room as before.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CellLinks {
    pub primary: String,
    pub subjects: Option<SubjectLinks>,
    /// The session overlaps another one of the week (a student's week, feature 019 US1 scenario 3).
    pub overlap: bool,
}

impl From<String> for CellLinks {
    fn from(primary: String) -> Self {
        Self {
            primary,
            subjects: None,
            overlap: false,
        }
    }
}

/// The sessions that overlap another of the same day in time; holidays and cancelled sessions do not count.
pub fn overlaps(views: &[SessionView]) -> std::collections::HashSet<uuid::Uuid> {
    let live: Vec<_> = views
        .iter()
        .filter(|v| !v.is_holiday() && v.status != "cancelled")
        .collect();
    let mut out = std::collections::HashSet::new();
    for (i, a) in live.iter().enumerate() {
        for b in &live[i + 1..] {
            if a.date == b.date && a.start < b.end && b.start < a.end {
                out.insert(a.id);
                out.insert(b.id);
            }
        }
    }
    out
}

/// `?` or `&`: a page's own path may already carry a query (019's `?version=` of a draft view).
pub fn query_sep(base: &str) -> char {
    if base.contains('?') { '&' } else { '?' }
}

/// The shared dated table, after the role's guarded session and calendar reads.
#[allow(clippy::too_many_arguments)]
pub fn week_grid(
    views: &[SessionView],
    calendar: &[db::timetable::reads::CalendarDay],
    from: NaiveDate,
    today: NaiveDate,
    selected: Option<&str>,
    base: &str,
    tr: Translator,
    fmt: &SchoolFormat,
    links: impl Fn(&SessionView) -> CellLinks,
) -> WeekGrid {
    week_grid_with_holidays(
        views, calendar, from, today, selected, base, tr, fmt, links, false,
    )
}

/// Office calendars can show the cancelled sessions on holidays as well as the day shading.
#[allow(clippy::too_many_arguments)]
pub fn week_grid_with_holidays(
    views: &[SessionView],
    calendar: &[db::timetable::reads::CalendarDay],
    from: NaiveDate,
    today: NaiveDate,
    selected: Option<&str>,
    base: &str,
    tr: Translator,
    fmt: &SchoolFormat,
    links: impl Fn(&SessionView) -> CellLinks,
    include_holidays: bool,
) -> WeekGrid {
    use chrono::Timelike;
    let mins = |t: chrono::NaiveTime| t.hour() * 60 + t.minute();
    let visible: Vec<_> = views
        .iter()
        .filter(|v| {
            v.date >= from
                && v.date < from + chrono::Duration::days(7)
                && (include_holidays || !v.is_holiday())
        })
        .collect();
    let (from_hour, hours) = grid_hours(
        visible.iter().map(|v| mins(v.start)).min(),
        visible.iter().map(|v| mins(v.end)).max(),
    );
    let mut grid = WeekGrid {
        label: tr.t("timetable-grid-label"),
        from_hour,
        hours,
        selected_day: WeekGrid::selected(selected, today.weekday().number_from_monday() as i16),
        week: Some(WeekNav {
            label: tr.t_args(
                "schedule-week-label",
                &Args::new()
                    .str("from", fmt.date(from))
                    .str("to", fmt.date(from + chrono::Duration::days(6))),
            ),
            previous: format!(
                "{base}{}week={}",
                query_sep(base),
                from - chrono::Duration::days(7)
            ),
            next: format!(
                "{base}{}week={}",
                query_sep(base),
                from + chrono::Duration::days(7)
            ),
            current: base.to_string(),
        }),
        ..WeekGrid::default()
    };
    grid.days = (0..7)
        .map(|offset| {
            let date = from + chrono::Duration::days(offset);
            let weekday = date.weekday().number_from_monday() as i16;
            let date_label = fmt.date(date);
            let date_day = date_label
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .to_string();
            let mut day = GridDay {
                weekday,
                name: tr.t(&format!("weekday-{weekday}")),
                date: date_label,
                date_iso: date.to_string(),
                is_today: date == today,
                date_day,
                href: format!("{base}{}week={from}&day={weekday}", query_sep(base)),
                ..GridDay::default()
            };
            if let Some(meta) = calendar.iter().find(|c| c.date == date) {
                if meta.rest && !meta.teaching && !visible.iter().any(|v| v.date == date) {
                    day.shade = Some(DayShade::RestDay);
                    day.reason = tr.t("wg-rest-day");
                }
                for exception in &meta.exceptions {
                    let label = match &exception.programme {
                        Some(p) => tr.t_args(
                            "wg-partial-closure",
                            &Args::new()
                                .str("name", exception.name.clone())
                                .str("programme", p.clone()),
                        ),
                        None => exception.name.clone(),
                    };
                    if !day.reason.is_empty() {
                        day.reason.push_str(" · ");
                    }
                    day.reason.push_str(&label);
                    day.shade = Some(
                        if exception.kind == "holiday" && exception.programme.is_none() {
                            DayShade::Holiday {
                                name: exception.name.clone(),
                            }
                        } else {
                            DayShade::Closure {
                                name: exception.name.clone(),
                                programmes: exception.programme.clone().into_iter().collect(),
                            }
                        },
                    );
                }
            }
            // Older fixtures may represent a published holiday only by its cancelled session.
            for v in views.iter().filter(|v| v.date == date && v.is_holiday()) {
                if day.reason.is_empty() {
                    let name = v
                        .holiday_label
                        .clone()
                        .unwrap_or_else(|| tr.t("wg-day-empty"));
                    day.reason = name.clone();
                    day.shade = Some(DayShade::Holiday { name });
                }
            }
            day.slots = visible
                .iter()
                .filter(|v| v.date == date)
                .map(|v| {
                    let r = row(v, tr, fmt, "");
                    let mut marks = session_marks(v);
                    let CellLinks {
                        primary,
                        subjects,
                        overlap,
                    } = links(v);
                    if overlap {
                        marks.push(SessionMark::Overlap);
                    }
                    let (title, sub, subjects) = match subjects {
                        None => {
                            let sub = if include_holidays {
                                [v.teacher_name.as_deref().unwrap_or(""), r.room.as_str()]
                                    .into_iter()
                                    .filter(|s| !s.is_empty())
                                    .collect::<Vec<_>>()
                                    .join(" · ")
                            } else {
                                r.room
                            };
                            (r.group, sub, Vec::new())
                        }
                        Some(l) => {
                            let names = [
                                (l.group, Some(r.group)),
                                (l.teacher, v.teacher_name.clone()),
                                (l.room, v.room_name.clone()),
                            ];
                            let shown = names
                                .into_iter()
                                .filter_map(|(name, label)| {
                                    match (name, label.filter(|l| !l.is_empty())) {
                                        (Name::Hidden, _) | (_, None) => None,
                                        (Name::Plain, Some(label)) => Some(SlotSubject {
                                            label,
                                            href: String::new(),
                                        }),
                                        (Name::Link(href), Some(label)) => {
                                            Some(SlotSubject { label, href })
                                        }
                                    }
                                })
                                .collect();
                            (String::new(), String::new(), shown)
                        }
                    };
                    GridSlot {
                        id: v.id.to_string(),
                        href: primary,
                        weekday,
                        title,
                        sub,
                        subjects,
                        time: r.time,
                        start: domain::timetable::format_time(v.start),
                        end: domain::timetable::format_time(v.end),
                        classes: WeekGrid::place(mins(v.start), mins(v.end)),
                        session_marks: marks,
                        notes: r.notes,
                        cancelled: v.status == "cancelled",
                        ..GridSlot::default()
                    }
                })
                .collect();
            day
        })
        .collect();
    grid.ticks = (from_hour..from_hour + hours)
        .map(|h| GridTick {
            label: fmt.digits(&format!("{h:02}:00")),
            classes: format!("wg-h{h} wg-m0"),
        })
        .collect();
    grid.assign_lanes();
    grid
}

/// One session, ready to show.
#[derive(Clone, Debug, Default)]
pub struct Row {
    pub id: String,
    /// `8:00–9:00`, in the school's digits.
    pub time: String,
    pub group: String,
    pub room: String,
    /// The teacher's name; empty when none (and the office page shows the needs-a-teacher word).
    pub teacher: String,
    /// `scheduled`, `changed`, `cancelled` or `taught`.
    pub status: String,
    /// The #24 chip kind; empty when the session needs no chip.
    pub chip_kind: &'static str,
    pub chip_label: String,
    /// The usual values and the cancel reason, one line each.
    pub notes: Vec<String>,
    /// The word for `unassigned` or `teacher_ended`; empty when the session has a teacher.
    pub needs: String,
    /// Where the office changes this session; empty off the office pages.
    pub change_href: String,
    pub editable: bool,
    /// The office pages' own links (027 FR-007): the dated session page and the group's week, each
    /// carrying the page it is on as its return. Empty elsewhere.
    pub open_href: String,
    pub group_href: String,
    /// The register's state chip (kind and word); empty for a cancelled or register-less session.
    pub register_kind: &'static str,
    pub register_label: String,
    /// A second chip when the register is overdue.
    pub register_overdue: String,
}

/// A day of a week view.
#[derive(Clone, Debug, Default)]
pub struct Day {
    pub date: String,
    pub label: String,
    pub banner: Option<String>,
    pub today: bool,
    pub rows: Vec<Row>,
}

/// `8:00–9:00` in the school's digits.
pub fn span(fmt: &SchoolFormat, start: chrono::NaiveTime, end: chrono::NaiveTime) -> String {
    format!(
        "{}–{}",
        fmt.digits(&domain::timetable::format_time(start)),
        fmt.digits(&domain::timetable::format_time(end))
    )
}

/// The banner of a holiday or a closure day.
pub fn holiday_banner(tr: Translator, kind: &str, label: &str) -> String {
    let key = if kind == "closure" {
        "schedule-banner-closure"
    } else {
        "schedule-banner-holiday"
    };
    tr.t_args(key, &Args::new().str("label", label.to_string()))
}

/// The word for what a session needs, empty for `none`.
pub fn needs_word(tr: Translator, needs: &str) -> String {
    match needs {
        "unassigned" => tr.t("schedule-needs-unassigned"),
        "teacher_ended" => tr.t("schedule-needs-teacher-ended"),
        "absent_uncovered" => tr.t("cover-needs-absent-uncovered"),
        _ => String::new(),
    }
}

/// One row. `change_href` is the office's change page for the session (empty for everyone else).
pub fn row(view: &SessionView, tr: Translator, fmt: &SchoolFormat, change_href: &str) -> Row {
    let mut notes = Vec::new();
    let (chip_kind, chip_label) = match view.status.as_str() {
        "cancelled" => {
            match (view.cancel_reason.as_deref(), view.cancel_note.as_deref()) {
                (Some("office"), Some(note)) => notes.push(tr.t_args(
                    "schedule-cancel-note",
                    &Args::new().str("note", note.to_string()),
                )),
                (Some("teacher_absence"), _) => notes.push(tr.t("schedule-cancel-absence")),
                _ => {}
            }
            ("neutral", tr.t("schedule-chip-cancelled"))
        }
        _ => {
            let marks = view.marks();
            for mark in &marks {
                notes.push(match mark {
                    Mark::Room { usual } => match (&view.room_name, usual) {
                        (Some(now), Some(usual)) => tr.t_args(
                            "schedule-mark-room",
                            &Args::new()
                                .str("room", now.clone())
                                .str("usual", usual.clone()),
                        ),
                        (Some(now), None) => tr.t_args(
                            "schedule-mark-room-new",
                            &Args::new().str("room", now.clone()),
                        ),
                        (None, Some(usual)) => tr.t_args(
                            "schedule-mark-room-removed",
                            &Args::new().str("usual", usual.clone()),
                        ),
                        (None, None) => tr.t("schedule-no-room"),
                    },
                    Mark::Time {
                        usual_start,
                        usual_end,
                    } => tr.t_args(
                        "schedule-mark-time",
                        &Args::new()
                            .str("time", span(fmt, view.start, view.end))
                            .str("usual", span(fmt, *usual_start, *usual_end)),
                    ),
                    Mark::Teacher { usual } => match (&view.teacher_name, usual) {
                        (Some(now), Some(usual)) => tr.t_args(
                            "schedule-mark-teacher",
                            &Args::new()
                                .str("name", now.clone())
                                .str("usual", usual.clone()),
                        ),
                        (Some(now), None) => tr.t_args(
                            "schedule-mark-teacher-new",
                            &Args::new().str("name", now.clone()),
                        ),
                        (None, Some(usual)) => tr.t_args(
                            "schedule-mark-teacher-removed",
                            &Args::new().str("usual", usual.clone()),
                        ),
                        (None, None) => tr.t("schedule-no-teacher"),
                    },
                });
            }
            if view.cover {
                ("excused", tr.t("cover-badge"))
            } else if view.extra {
                ("neutral", tr.t("schedule-chip-extra"))
            } else if !marks.is_empty() {
                ("neutral", tr.t("schedule-chip-changed"))
            } else {
                ("", String::new())
            }
        }
    };
    Row {
        id: view.id.to_string(),
        time: span(fmt, view.start, view.end),
        group: view.group_label.clone(),
        room: view.room_name.clone().unwrap_or_default(),
        teacher: view.teacher_name.clone().unwrap_or_default(),
        status: view.status.clone(),
        chip_kind,
        chip_label,
        notes,
        needs: needs_word(tr, &view.needs_teacher),
        change_href: change_href.to_string(),
        editable: view.editable,
        ..Row::default()
    }
}

/// What changed about one session: cancelled, moved, another teacher, cover.
pub(crate) fn session_marks(v: &SessionView) -> Vec<SessionMark> {
    let mut marks = Vec::new();
    if v.status == "cancelled" {
        marks.push(SessionMark::Cancelled);
    }
    for mark in v.marks() {
        marks.push(match mark {
            Mark::Room { .. } => SessionMark::RoomChanged,
            Mark::Time { .. } => SessionMark::TimeChanged,
            Mark::Teacher { .. } => SessionMark::Substitute,
        });
    }
    if v.cover {
        marks.push(SessionMark::Cover);
    }
    marks
}

/// The register of a session as the office rows show it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegisterInfo {
    pub state: domain::attendance::RegisterState,
    pub overdue: bool,
}

/// The registers of a date range, found from a session: by the anchor session of the register, or by
/// group and date for a daily register shared by several lessons (FR-010).
#[derive(Clone, Debug, Default)]
pub struct RegisterIndex {
    by_session: std::collections::HashMap<Uuid, RegisterInfo>,
    by_day: std::collections::HashMap<(Uuid, NaiveDate), RegisterInfo>,
}

impl RegisterIndex {
    pub fn new(states: &[db::registers::DayRegisterState]) -> Self {
        let mut index = Self::default();
        for s in states {
            let info = RegisterInfo {
                state: s.state,
                overdue: s.overdue,
            };
            index.by_session.insert(s.session_id, info);
            if s.scope == domain::attendance::Scope::Day {
                index.by_day.insert((s.group_id, s.date), info);
            }
        }
        index
    }

    pub fn of(&self, view: &SessionView) -> Option<RegisterInfo> {
        self.by_session
            .get(&view.id)
            .or_else(|| self.by_day.get(&(view.group_id, view.date)))
            .copied()
    }
}

/// One session of an office page (Today, the search): the plain row plus its register state and the
/// links to its dated page and its group's week, each with `here` (the page's own address, query
/// included) as the return. `root` is `/s/{slug}/{role}`; `now_local` is the school's clock, which
/// tells a lesson still to come from a register nobody has opened.
pub fn office_row(
    view: &SessionView,
    tr: Translator,
    fmt: &SchoolFormat,
    root: &str,
    here: &str,
    register: Option<RegisterInfo>,
    now_local: chrono::NaiveDateTime,
) -> Row {
    use domain::attendance::RegisterState;
    let mut row = row(
        view,
        tr,
        fmt,
        &format!("{root}/office/sessions/{}/change", view.id),
    );
    row.open_href =
        crate::page::with_return(&format!("{root}/sessions/{}/register", view.id), here);
    row.group_href = crate::page::with_return(
        &format!(
            "{root}/office/groups/{}/timetable?week={}",
            view.group_id, view.date
        ),
        here,
    );
    if view.status == "cancelled" {
        return row;
    }
    let started = view.date.and_time(view.start) <= now_local;
    match register {
        Some(RegisterInfo {
            state: RegisterState::Untouched,
            overdue,
        }) if !started && !overdue => {
            (row.register_kind, row.register_label) = ("neutral", tr.t("office-register-upcoming"));
        }
        Some(RegisterInfo { state, overdue }) => {
            row.register_kind = match state {
                RegisterState::Submitted => "present",
                RegisterState::InProgress => "late",
                RegisterState::Untouched => "unmarked",
            };
            row.register_label = tr.t(state.message_key());
            if overdue {
                row.register_overdue = tr.t("outstanding-overdue");
            }
        }
        None => {}
    }
    row
}

/// The days of `[from, to)` that have something to show (a session or a holiday), in date order, each with
/// its holiday banner and its rows in time order. A day with nothing is left out.
pub fn days(
    views: &[SessionView],
    from: NaiveDate,
    to: NaiveDate,
    today: NaiveDate,
    tr: Translator,
    fmt: &SchoolFormat,
    change_href: impl Fn(&SessionView) -> String,
) -> Vec<Day> {
    let mut by_date: BTreeMap<NaiveDate, Day> = BTreeMap::new();
    for v in views.iter().filter(|v| v.date >= from && v.date < to) {
        let day = by_date.entry(v.date).or_insert_with(|| Day {
            date: v.date.to_string(),
            label: format!(
                "{} {}",
                tr.t(&format!(
                    "weekday-{}",
                    v.date.weekday().number_from_monday()
                )),
                fmt.date(v.date)
            ),
            banner: None,
            today: v.date == today,
            rows: Vec::new(),
        });
        if v.is_holiday() {
            let kind = v.cancel_reason.clone().unwrap_or_default();
            day.banner.get_or_insert_with(|| {
                holiday_banner(tr, &kind, v.holiday_label.as_deref().unwrap_or_default())
            });
        } else {
            day.rows.push(row(v, tr, fmt, &change_href(v)));
        }
    }
    by_date.into_values().collect()
}

/// The week a `?week=` parameter names: any date in it works; the week starts on `week_start` (an ISO
/// weekday, the school's first teaching day). No or a bad value means the week of `today`.
pub fn week_window(
    param: Option<&str>,
    today: NaiveDate,
    week_start: i16,
) -> (NaiveDate, NaiveDate) {
    let date = param
        .and_then(|p| domain::calendar::parse_date(p).ok())
        .unwrap_or(today);
    crate::changes::week_of(date, week_start)
}

/// The first day of the school's week: its first teaching day.
pub fn week_start(weekend_days: &[i16]) -> i16 {
    domain::calendar::week_order(weekend_days, &[])
        .first()
        .copied()
        .unwrap_or(1)
}

/// openapi `SessionView`. No phone number and no pay field is ever in it (FR-005, FR-007).
pub fn session_json(v: &SessionView) -> serde_json::Value {
    use serde_json::json;
    let hhmm = domain::timetable::format_time;
    let changes: Vec<serde_json::Value> = v
        .marks()
        .iter()
        .map(|m| match m {
            Mark::Room { usual } => json!({ "field": "room", "usual_room": usual }),
            Mark::Time { usual_start, usual_end } => json!({ "field": "time", "usual_start_time": hhmm(*usual_start), "usual_end_time": hhmm(*usual_end) }),
            Mark::Teacher { usual } => json!({ "field": "teacher", "usual_teacher": usual }),
        })
        .collect();
    json!({
        "id": v.id,
        "group": { "id": v.group_id, "label": v.group_label },
        "session_date": v.date.to_string(),
        "start_time": hhmm(v.start),
        "end_time": hhmm(v.end),
        "status": v.status,
        "cancel_reason": v.cancel_reason,
        "cancel_note": v.cancel_note,
        "room": v.room_id.map(|id| json!({ "id": id, "name": v.room_name })),
        "teacher": v.teacher_id.map(|id| json!({ "id": id, "name": v.teacher_name })),
        "extra": v.extra,
        "changes": changes,
        "needs_teacher": v.needs_teacher,
        // The teacher of record is the substitute when it comes from cover (004 T073); 019 shows it as cover.
        "cover": v.teacher_id.filter(|_| v.cover).map(|id| json!({ "staff_id": id, "name": v.teacher_name })),
    })
}

/// Overdue registers of the office (027 FR-003): the one count Home, Today and the late registers
/// page agree on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Overdue {
    /// Expected, unsubmitted registers strictly past their deadline in the window.
    pub count: i64,
    /// Of those, the ones whose teacher already got a reminder (FR-004).
    pub reminded: i64,
}

/// The window the office counts overdue registers in: the six days before `date` and `date` itself,
/// as the half-open range the register queries take (research R10).
pub fn overdue_window(date: NaiveDate) -> (NaiveDate, NaiveDate) {
    (
        date - chrono::Duration::days(db::registers::OVERDUE_LOOKBACK_DAYS),
        date + chrono::Duration::days(1),
    )
}

/// `schedule::overdue_registers(date, now)` of 027 T008: reads the count through the same SQL
/// definition (`db::registers::overdue_clause`) the office home's one statement embeds. Grace, daily
/// cutoff and the exclusion of cancelled and withdrawn sessions live in `app.expected_registers`; the
/// access suite `overdue_registers` covers them against a database.
pub async fn overdue_registers(
    tx: &impl db::tokio_postgres::GenericClient,
    date: NaiveDate,
    now: chrono::DateTime<chrono::Utc>,
) -> db::Result<Overdue> {
    let (from, to) = overdue_window(date);
    let page = db::registers::overdue(tx, from, to, None, None, now, 1, 0).await?;
    Ok(Overdue {
        count: page.overdue_total,
        reminded: page.reminded_total,
    })
}

/// What the role homes show of the schedule (T115): one read per role.
#[derive(Clone, Debug, Default)]
pub enum Home {
    #[default]
    Nothing,
    /// The teacher's upcoming sessions (cancelled ones marked), the next first.
    Teacher(Vec<SessionView>),
    /// A student's classes today, and the holiday of the day when there is one.
    Student {
        sessions: Vec<SessionView>,
        holiday: Option<(String, String)>,
    },
    /// The office's today and the drafts waiting to be published.
    Office {
        date: NaiveDate,
        today: Today,
        drafts: i64,
    },
}

/// Reads what the home of the request's role shows of the schedule.
pub async fn home_data(req: &db::context::Request<'_>) -> db::Result<Home> {
    use domain::Role;
    let person = req.actor.person_id;
    match req.actor.role {
        Role::Teacher => Ok(Home::Teacher(
            db::timetable::reads::teacher_upcoming(&req.tx, person, 8).await?,
        )),
        Role::Student => {
            let today = db::timetable::today(req).await?;
            let Some(student) = db::relationships::student_of_person(&req.tx, person).await? else {
                return Ok(Home::Nothing);
            };
            let next = today.succ_opt().unwrap_or(today);
            let week = db::timetable::reads::family_week(
                &req.tx,
                person,
                db::timetable::reads::Reach::Student,
                student,
                today,
                today,
                next,
            )
            .await?;
            Ok(match week {
                Some(w) => Home::Student {
                    sessions: w.sessions,
                    holiday: w.holidays.first().map(|(k, l, _)| (k.clone(), l.clone())),
                },
                None => Home::Nothing,
            })
        }
        Role::Director | Role::Administrator => {
            let date = db::timetable::today(req).await?;
            let views = db::timetable::reads::office_today(&req.tx, date).await?;
            let (a, b) = db::changes::drafts::draft_counts(&req.tx).await?;
            Ok(Home::Office {
                date,
                today: today_of(&views),
                drafts: a + b,
            })
        }
        _ => Ok(Home::Nothing),
    }
}

/// One day of the office's view (FR-020): the groups that meet, the holiday or closure, the sessions that
/// need a teacher, and the counts. Built once for the web page, the API and the home sections.
#[derive(Clone, Debug, Default)]
pub struct Today {
    /// The `(kind, label)` of the holiday or closure of the day, when sessions were cancelled for one.
    pub closure: Option<(String, String)>,
    /// Groups that meet, by their first session's time then their label, each with its sessions in time order.
    pub groups: Vec<(Uuid, String, Vec<SessionView>)>,
    /// Sessions that lack a teacher or whose teacher has left, in time order.
    pub needs_teacher: Vec<SessionView>,
    pub scheduled: i64,
    pub changed: i64,
    pub cancelled: i64,
}

use uuid::Uuid;

/// Builds [`Today`] from the sessions of one date (holiday cancellations included).
pub fn today_of(views: &[SessionView]) -> Today {
    let mut today = Today::default();
    let mut by_group: BTreeMap<(chrono::NaiveTime, String, Uuid), Vec<SessionView>> =
        BTreeMap::new();
    for v in views {
        if v.is_holiday() {
            if today.closure.is_none() {
                today.closure = Some((
                    v.cancel_reason.clone().unwrap_or_default(),
                    v.holiday_label.clone().unwrap_or_default(),
                ));
            }
            continue;
        }
        match v.status.as_str() {
            "cancelled" => today.cancelled += 1,
            "changed" => today.changed += 1,
            _ => today.scheduled += 1,
        }
        if v.needs_teacher != "none" {
            today.needs_teacher.push(v.clone());
        }
        by_group
            .entry((v.start, v.group_label.clone(), v.group_id))
            .or_default()
            .push(v.clone());
    }
    // A group appears once, at its first session; a second session of the group joins it.
    let mut groups: Vec<(Uuid, String, Vec<SessionView>)> = Vec::new();
    for ((_, label, id), sessions) in by_group {
        match groups.iter_mut().find(|(g, _, _)| *g == id) {
            Some((_, _, rows)) => rows.extend(sessions),
            None => groups.push((id, label, sessions)),
        }
    }
    for (_, _, rows) in &mut groups {
        rows.sort_by_key(|v| (v.start, v.id));
    }
    today.groups = groups;
    today
}

#[cfg(test)]
mod tests {
    use super::*;
    use arabic::DigitSystem;
    use chrono::NaiveTime;
    use i18n::Lang;
    use uuid::Uuid;

    fn time(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }

    fn view() -> SessionView {
        SessionView {
            id: Uuid::nil(),
            group_id: Uuid::nil(),
            group_label: "الأولى أ".into(),
            date: NaiveDate::from_ymd_opt(2027, 3, 10).unwrap(),
            start: time(8, 0),
            end: time(9, 0),
            status: "scheduled".into(),
            cancel_reason: None,
            cancel_note: None,
            holiday_label: None,
            room_id: Some(Uuid::from_u128(3)),
            room_name: Some("غرفة ٣".into()),
            teacher_id: None,
            teacher_name: None,
            extra: false,
            has_slot: true,
            usual_start: Some(time(8, 0)),
            usual_end: Some(time(9, 0)),
            usual_room_id: Some(Uuid::from_u128(2)),
            usual_room_name: Some("غرفة ٢".into()),
            usual_teacher_id: None,
            usual_teacher_name: None,
            needs_teacher: "none".into(),
            editable: true,
            cover: false,
        }
    }

    fn setup() -> (Translator, SchoolFormat) {
        let tr = Translator::new(Lang::Ar, DigitSystem::Latn);
        let school = db::context::SchoolContext {
            slug: "x".into(),
            status: "active".into(),
            name_ar: "مدرسة".into(),
            name_latin: None,
            timezone: "Africa/Algiers".into(),
            today: chrono::NaiveDate::from_ymd_opt(2026, 9, 1).unwrap(),
            currency: "DZD".into(),
            currency_minor_units: 2,
            weekend_days: vec![5, 6],
            digit_system: "latn".into(),
            month_names: "maghreb".into(),
            calendar_display: "gregorian".into(),
            default_language: "ar".into(),
            enabled_languages: vec!["ar".into()],
            attendance_mode: "daily".into(),
            phone_region: "DZ".into(),
            palette_id: "sidr".into(),
            typeface: "readex_pro".into(),
            logo_object_key: None,
            contact_phone: None,
            contact_email: None,
            contact_address: None,
        };
        (tr, SchoolFormat::new(&school, tr))
    }

    #[test]
    fn a_room_change_shows_the_word_and_the_usual_room() {
        let (tr, fmt) = setup();
        let r = row(&view(), tr, &fmt, "");
        assert_eq!(r.chip_label, tr.t("schedule-chip-changed"));
        assert_eq!(r.chip_kind, "neutral");
        assert_eq!(r.notes.len(), 1);
        assert!(
            r.notes[0].contains("غرفة ٣") && r.notes[0].contains("غرفة ٢"),
            "{:?}",
            r.notes
        );
    }

    #[test]
    fn a_session_that_matches_the_timetable_has_no_chip() {
        let (tr, fmt) = setup();
        let mut v = view();
        v.room_id = v.usual_room_id;
        v.room_name = v.usual_room_name.clone();
        let r = row(&v, tr, &fmt, "");
        assert!(r.chip_label.is_empty() && r.notes.is_empty());
    }

    #[test]
    fn a_cancel_by_the_office_says_why() {
        let (tr, fmt) = setup();
        let mut v = view();
        v.status = "cancelled".into();
        v.cancel_reason = Some("office".into());
        v.cancel_note = Some("مرض المعلّم".into());
        let r = row(&v, tr, &fmt, "");
        assert_eq!(r.chip_label, tr.t("schedule-chip-cancelled"));
        assert!(r.notes[0].contains("مرض المعلّم"));
    }

    #[test]
    fn a_holiday_is_a_banner_and_never_a_row() {
        let (tr, fmt) = setup();
        let mut v = view();
        v.status = "cancelled".into();
        v.cancel_reason = Some("holiday".into());
        v.holiday_label = Some("عطلة الربيع".into());
        let d = days(
            &[v.clone()],
            v.date,
            v.date.succ_opt().unwrap(),
            v.date,
            tr,
            &fmt,
            |_| String::new(),
        );
        assert_eq!(d.len(), 1);
        assert!(d[0].rows.is_empty());
        assert!(
            d[0].banner
                .as_deref()
                .unwrap_or_default()
                .contains("عطلة الربيع")
        );
    }

    #[test]
    fn the_week_starts_on_the_first_teaching_day() {
        // Friday and Saturday off: the week starts on Sunday (7).
        assert_eq!(week_start(&[5, 6]), 7);
        assert_eq!(week_start(&[6, 7]), 1);
    }

    #[test]
    fn dated_grid_shades_holidays_and_partial_closures_without_losing_other_sessions() {
        use db::timetable::reads::{CalendarDay, CalendarShade};
        let (tr, fmt) = setup();
        let v = view();
        let from = v.date - chrono::Duration::days(3);
        let calendar = vec![
            CalendarDay {
                date: v.date,
                rest: false,
                teaching: true,
                exceptions: vec![CalendarShade {
                    kind: "closure".into(),
                    name: "إغلاق جزئي".into(),
                    programme: Some("حلقة القرآن".into()),
                    programme_id: Some(Uuid::from_u128(99)),
                }],
            },
            CalendarDay {
                date: from + chrono::Duration::days(5),
                rest: true,
                teaching: false,
                exceptions: Vec::new(),
            },
        ];
        let grid = week_grid(
            &[v.clone()],
            &calendar,
            from,
            v.date,
            Some("6"),
            "/week",
            tr,
            &fmt,
            |_| String::from("/session").into(),
        );
        assert_eq!(grid.days.len(), 7);
        let day = grid
            .days
            .iter()
            .find(|d| d.date_iso == v.date.to_string())
            .unwrap();
        assert!(day.is_today && day.shade.is_some());
        assert_eq!(
            day.slots.len(),
            1,
            "a partial closure cannot hide an unaffected session"
        );
        assert!(day.reason.contains("حلقة القرآن"));
        assert_eq!(grid.selected_day, 6);
        assert!(grid.days[5].reason.contains("عطلة أسبوعية"));
        let mut holiday = v;
        holiday.status = "cancelled".into();
        holiday.cancel_reason = Some("holiday".into());
        holiday.holiday_label = Some("عطلة الشتاء".into());
        let grid = week_grid(
            &[holiday.clone()],
            &[],
            from,
            holiday.date,
            None,
            "/week",
            tr,
            &fmt,
            |_| CellLinks::default(),
        );
        assert!(grid.days[3].slots.is_empty());
        assert!(grid.days[3].reason.contains("عطلة الشتاء"));
        let office = week_grid_with_holidays(
            &[holiday.clone()],
            &[],
            from,
            holiday.date,
            None,
            "/week",
            tr,
            &fmt,
            |_| "/session".to_string().into(),
            true,
        );
        let entries = office.days[3]
            .slots
            .iter()
            .chain(office.days[3].overflow.iter().flat_map(|o| &o.slots))
            .collect::<Vec<_>>();
        assert_eq!(
            entries.len(),
            1,
            "the office calendar keeps the cancelled dated session selectable"
        );
        assert_eq!(entries[0].href, "/session");
        assert!(entries[0].cancelled);
    }

    #[test]
    fn an_office_row_opens_its_dated_session_and_returns_to_its_page() {
        let (tr, fmt) = setup();
        let v = view();
        let here = "/s/sidr/director/office/today";
        let now = v.date.and_time(v.start) - chrono::Duration::hours(1);
        let upcoming = office_row(
            &v,
            tr,
            &fmt,
            "/s/sidr/director",
            here,
            Some(RegisterInfo {
                state: domain::attendance::RegisterState::Untouched,
                overdue: false,
            }),
            now,
        );
        assert!(
            upcoming.open_href.starts_with(&format!(
                "/s/sidr/director/sessions/{}/register?ret=%2Fs%2Fsidr%2Fdirector%2Foffice%2Ftoday",
                v.id
            )),
            "{}",
            upcoming.open_href
        );
        assert_eq!(
            upcoming.register_label,
            tr.t("office-register-upcoming"),
            "a lesson to come is not an untouched register"
        );
        let late = office_row(
            &v,
            tr,
            &fmt,
            "/s/sidr/director",
            here,
            Some(RegisterInfo {
                state: domain::attendance::RegisterState::Untouched,
                overdue: true,
            }),
            now,
        );
        assert_eq!(
            (late.register_kind, late.register_overdue.as_str()),
            ("unmarked", tr.t("outstanding-overdue").as_str())
        );
        let mut cancelled = v.clone();
        cancelled.status = "cancelled".into();
        let c = office_row(&cancelled, tr, &fmt, "/s/sidr/director", here, None, now);
        assert!(
            c.register_label.is_empty() && !c.open_href.is_empty(),
            "a cancelled lesson still opens its page, with no register chip"
        );
    }

    #[test]
    fn the_overdue_window_is_the_six_days_before_and_the_day() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        assert_eq!(
            overdue_window(day),
            (
                NaiveDate::from_ymd_opt(2026, 12, 9).unwrap(),
                NaiveDate::from_ymd_opt(2026, 12, 16).unwrap()
            )
        );
        let clause = db::registers::overdue_clause("$2");
        assert!(
            clause.contains("e.due_at < $2") && !clause.contains("<="),
            "strictly past the deadline: {clause}"
        );
        assert!(clause.contains("<> 'submitted'"));
    }

    #[test]
    fn two_sessions_overlap_only_when_their_times_cross_on_one_day() {
        let a = view();
        let mut b = view();
        b.id = Uuid::from_u128(2);
        b.start = time(8, 30);
        b.end = a.end;
        let mut c = view();
        c.id = Uuid::from_u128(3);
        c.start = a.end;
        c.end = time(10, 0);
        let mut d = b.clone();
        d.id = Uuid::from_u128(4);
        d.date = a.date.succ_opt().unwrap();
        let found = overlaps(&[a.clone(), b.clone(), c.clone(), d]);
        assert_eq!(
            found,
            [a.id, b.id].into_iter().collect(),
            "back to back is not a clash, nor another day"
        );
        b.status = "cancelled".into();
        assert!(
            overlaps(&[a, b]).is_empty(),
            "a cancelled session clashes with nothing"
        );
    }

    #[test]
    fn a_subject_cell_hides_its_own_kind_and_links_only_what_the_viewer_may_open() {
        let (tr, fmt) = setup();
        let mut v = view();
        v.teacher_name = Some("أمينة".into());
        v.room_name = Some("الغرفة ٢".into());
        let from = v.date - chrono::Duration::days(3);
        let links = SubjectLinks {
            group: Name::Hidden,
            teacher: Name::Link("/t".into()),
            room: Name::Plain,
        };
        let grid = week_grid(
            &[v.clone()],
            &[],
            from,
            v.date,
            None,
            "/week",
            tr,
            &fmt,
            |_| CellLinks {
                primary: "/change".into(),
                subjects: Some(links.clone()),
                overlap: true,
            },
        );
        let day = grid
            .days
            .iter()
            .find(|d| d.date_iso == v.date.to_string())
            .unwrap();
        // Two marks make the cell a count to open (015 FR-005): look there too.
        let slot = day
            .slots
            .iter()
            .chain(day.overflow.iter().flat_map(|o| &o.slots))
            .next()
            .unwrap();
        assert!(
            slot.title.is_empty() && slot.sub.is_empty(),
            "the group page does not repeat the group"
        );
        let names: Vec<_> = slot
            .subjects
            .iter()
            .map(|s| (s.label.as_str(), s.href.as_str()))
            .collect();
        assert_eq!(names, [("أمينة", "/t"), ("الغرفة ٢", "")]);
        assert_eq!(slot.href, "/change");
        assert!(
            slot.session_marks
                .iter()
                .any(|m| m.key() == "subject-week-overlap")
        );
    }
}
