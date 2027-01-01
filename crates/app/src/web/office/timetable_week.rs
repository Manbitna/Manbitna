//! The office's week, where the timetable is changed (066 FR-001 to FR-019, FR-034; contracts/screens.md):
//! the week to scale, the window of a lesson, the choice of a new time, the confirmation and the undo. Every
//! rule is `db::timetable_changes`; without JavaScript each lesson is a link to its window.

use std::collections::{BTreeMap, HashMap};

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use chrono::{Days, NaiveDate, NaiveTime, TimeDelta};
use db::context::Request;
use db::timetable_changes::add::{self, AddRequest};
use db::timetable_changes::apply::{self, Confirm};
use db::timetable_changes::facts::{self, Context, Lesson};
use db::timetable_changes::preview::{self, ChangeRequest, Preview, ScopePreview};
use db::timetable_changes::undo::{self, Undo};
use db::timetable_changes::{Action, Refusal, Scope, list, options};
use domain::Action as May;
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::forms::{Form, url_encode};
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::jobs::EventsQueue;
use crate::layout::Layout;
use crate::page::{Shell, may, translator_for_actor, with_return};
use crate::render::SchoolFormat;
use crate::schedule::{AxisInput, AxisMode, WeekAxis, WeekLesson, WeekPlace, compact_week_meta, week_axis};
use crate::school_host::school_path;
use crate::timetable_changes::{self as words, Subject};
use crate::ui::{HeaderAction, WeekNav};
use crate::ui_forms::Choice;
use crate::web::students::common::{allow, chrome};
use crate::web::{no_store, render, see_other};

const RECENT: i64 = 6;

pub fn routes() -> Router<Config> {
    let o = "/s/{slug}/{role}/office";
    Router::new()
        .route(&format!("{o}/timetables"), get(week))
        .route(&format!("{o}/timetable-lessons/new"), get(new_lesson))
        .route(&format!("{o}/timetable-lessons/{{id}}"), get(lesson))
        .route(&format!("{o}/timetable-lessons/{{id}}/blocks"), get(blocks))
        .route(&format!("{o}/timetable-changes/preview"), post(preview_change))
        .route(&format!("{o}/timetable-changes"), post(apply_change))
        .route(&format!("{o}/timetable-changes/{{id}}/undo"), post(undo_change))
}

macro_rules! begin {
    ($auth:ident, $db:ident, $conn:ident, $req:ident, $action:expr) => {
        let mut $conn = $db.lease().await.map_err(|e| $auth.internal(e))?;
        let $req = $auth.begin(&mut $conn).await?;
        allow(&$auth, &$req.actor, $action)?;
    };
}

/// Which week, whose, which day is open, view mode, and validated return target (067).
#[derive(Clone)]
struct At {
    week: Option<NaiveDate>,
    subject: Subject,
    /// `school`, or `group:…`, `teacher:…`, `room:…`.
    pick: String,
    day: Option<String>,
    mode: AxisMode,
    cluster: Option<String>,
    return_to: Option<String>,
    regular: bool,
}

impl At {
    fn of<'a>(get: impl Fn(&str) -> Option<&'a str>) -> At {
        let date = get("week").and_then(|v| v.parse().ok());
        let kind = get("subject").unwrap_or("school");
        let (kind, id) = kind.split_once(':').unwrap_or((kind, get("id").unwrap_or_default()));
        let subject = match (kind, Uuid::parse_str(id)) {
            ("group", Ok(id)) => Subject::Group(id),
            ("teacher", Ok(id)) => Subject::Teacher(id),
            ("room", Ok(id)) => Subject::Room(id),
            _ => Subject::School,
        };
        let pick = if matches!(subject, Subject::School) { "school".into() } else { format!("{kind}:{id}") };
        let mode = if get("view") == Some("focus") { AxisMode::Focus } else { AxisMode::Overview };
        let regular = matches!(get("regular"), Some("1" | "true"));
        At {
            week: date,
            subject,
            pick,
            day: get("day").filter(|d| matches!(*d, "1" | "2" | "3" | "4" | "5" | "6" | "7")).map(String::from),
            mode,
            cluster: get("cluster").filter(|c| !c.is_empty()).map(String::from),
            return_to: get("return_to").filter(|r| !r.is_empty()).map(String::from),
            regular,
        }
    }

    fn query(query: &HashMap<String, String>) -> At {
        At::of(|k| query.get(k).map(String::as_str))
    }

    fn form(form: &Form) -> At {
        At::of(|k| form.get(k))
    }

    /// `week=…&subject=…&day=…&view=focus&regular=1&return_to=…`.
    fn to_query(&self, week: NaiveDate) -> String {
        let mut q = format!("week={week}&subject={}", url_encode(&self.pick));
        if let Some(d) = &self.day {
            q.push_str(&format!("&day={d}"));
        }
        if self.mode == AxisMode::Focus {
            q.push_str("&view=focus");
        }
        if self.regular {
            q.push_str("&regular=1");
        }
        if let Some(rt) = &self.return_to {
            q.push_str(&format!("&return_to={}", url_encode(rt)));
        }
        q
    }
}

/// 067: Allowlist same-school office timetable return paths to prevent open redirects (`TimetableOrigin`).
pub(crate) fn safe_return_to(req: &Request<'_>, raw: Option<&str>) -> Option<String> {
    let raw = raw?.trim();
    if raw.is_empty() || raw.contains('#') || raw.contains('\\') || raw.contains("//") || raw.contains("..") || raw.bytes().any(|b| b < 0x20) {
        return None;
    }
    let o = office_root(req);
    let path = raw.split('?').next().unwrap_or(raw);
    let rest = path.strip_prefix(&o)?;
    let ok = match rest {
        "/timetables" | "/timetables/regular" => true,
        _ => {
            if let Some(id) = rest.strip_prefix("/groups/").and_then(|s| s.strip_suffix("/timetable")) {
                Uuid::parse_str(id).is_ok()
            } else if let Some(id) = rest.strip_prefix("/staff/").and_then(|s| s.strip_suffix("/timetable")) {
                Uuid::parse_str(id).is_ok()
            } else if let Some(id) = rest.strip_prefix("/rooms/") {
                Uuid::parse_str(id).is_ok()
            } else {
                false
            }
        }
    };
    ok.then(|| raw.to_string())
}

fn with_notice_param(base: &str, key: &str, value: &str) -> String {
    let (path, q) = match base.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (base, None),
    };
    let mut kept: Vec<&str> = q
        .into_iter()
        .flat_map(|s| s.split('&'))
        .filter(|pair| {
            let k = pair.split('=').next().unwrap_or("");
            !pair.is_empty() && !matches!(k, "done" | "notice" | "cluster")
        })
        .collect();
    let added = format!("{key}={}", url_encode(value));
    kept.push(&added);
    format!("{path}?{}", kept.join("&"))
}

/// The window open over the week, or the choice of a new time on it.
#[derive(Default)]
struct Ask<'a> {
    lesson: Option<Uuid>,
    view: &'a str,
    confirm: Option<(ChangeRequest, Preview)>,
    problem: Option<String>,
    notice: Option<(&'static str, String)>,
    done: Option<Uuid>,
    /// The window of a new lesson, and what the address already says of it.
    new: Option<&'a HashMap<String, String>>,
}

struct NewForm {
    action: String,
    /// 039's form, for «هذه المرة فقط».
    once_action: String,
    preview_action: String,
    dates: Vec<Choice>,
    date: String,
    start: String,
    end: String,
    groups: Vec<Choice>,
    group: String,
    teachers: Vec<Choice>,
    teacher: String,
    /// The teacher the group brought; another group replaces it.
    auto: String,
    rooms: Vec<Choice>,
    room: String,
    findings: Vec<(&'static str, String)>,
    weekly: bool,
    once: bool,
    regular: bool,
}

struct Recent {
    text: String,
    by: String,
    undo: String,
    client_id: String,
}

struct Moving {
    session: String,
    ask: String,
    now: String,
    type_href: String,
    stop_href: String,
}

struct Person {
    id: String,
    name: String,
    hint: String,
    /// What the search looks in.
    words: String,
    /// The word on a taken one, which cannot be chosen.
    taken: String,
}

struct Section {
    title: String,
    people: Vec<Person>,
}

/// A lesson as a card: its hours, day, teacher and room. The flags say what differs from before.
#[derive(Clone)]
struct Line {
    label: String,
    time: String,
    day: String,
    who: String,
    room: String,
    new: bool,
    time_changed: bool,
    day_changed: bool,
    who_changed: bool,
    room_changed: bool,
}

struct When {
    value: &'static str,
    title: String,
    hint: String,
    allowed: bool,
    checked: bool,
    findings: Vec<(&'static str, String)>,
    notes: Vec<String>,
}

#[derive(Default)]
struct ConfirmView {
    lines: Vec<Line>,
    shared: Vec<(&'static str, String)>,
    moved_room: String,
    whens: Vec<When>,
    /// Single changes already made to later lessons (FR-017).
    singles: Vec<String>,
    hidden: Vec<(String, String)>,
    notify: String,
    told: String,
    delay: String,
    once: bool,
    weekly: bool,
    danger: bool,
    added: bool,
    scope_note: String,
}

enum Body {
    Choices {
        note: String,
        open: bool,
        teacher: String,
        room: String,
        time_href: String,
        teacher_href: String,
        room_href: String,
        /// The 038 window, for a lesson that does not repeat; a weekly one is asked «متى؟» first.
        cancel_href: String,
        lesson_href: String,
        /// The lesson as it is.
        now: Box<Line>,
    },
    People { find: String, field: &'static str, sections: Vec<Section>, absence_href: String },
    Typed { dates: Vec<Choice>, date: String, start: String, end: String },
    New(Box<NewForm>),
    Confirm(Box<ConfirmView>),
}

struct Window {
    title: String,
    sub: String,
    close_href: String,
    back_href: String,
    session: String,
    body: Body,
}

#[derive(Template)]
#[template(path = "office/timetable_week.html")]
#[allow(dead_code)]
struct WeekPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<(&'static str, String)>,
    problem: Option<String>,
    preparing: bool,
    nav: WeekNav,
    root: String,
    week: String,
    pick: String,
    view_mode: &'static str,
    regular: bool,
    return_to: String,
    picks: Vec<(String, Vec<Choice>)>,
    axis: WeekAxis,
    manage: bool,
    moving: Option<Moving>,
    /// Where a drag or a chosen place is sent.
    preview_action: String,
    /// Where a lesson drawn on the week is asked for.
    add_href: String,
    digits: &'static str,
    recent: Vec<Recent>,
    /// The change just made: its undo, empty when it can no longer be undone.
    done: Option<String>,
    window: Option<Window>,
    client_id: String,
}

fn office_root(req: &Request<'_>) -> String {
    school_path(&req.actor.school.slug, format_args!("/{}/office", req.actor.role.as_str()))
}

fn role_root(req: &Request<'_>) -> String {
    school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()))
}

fn hm(t: NaiveTime) -> String {
    domain::timetable::format_time(t)
}

fn t1(tr: Translator, key: &str, name: &'static str, value: impl Into<String>) -> String {
    tr.t_args(key, &Args::new().str(name, value.into()))
}

/// «الثلاثاء 12 يناير · 08:00–09:00».
fn when(fmt: &SchoolFormat, date: NaiveDate, start: NaiveTime, end: NaiveTime) -> String {
    format!("{} · {}", fmt.session_day(date), fmt.time_range(start, end))
}

fn teacher_of(tr: Translator, l: &Lesson) -> String {
    l.teacher.as_ref().map_or_else(|| tr.t("change-nobody"), |t| t.name.clone())
}

fn room_of(tr: Translator, l: &Lesson) -> String {
    l.room.as_ref().map_or_else(|| tr.t("change-no-room"), |r| r.name.clone())
}

fn facts_of(tr: Translator, fmt: &SchoolFormat, l: &Lesson) -> String {
    [when(fmt, l.date, l.start, l.end), teacher_of(tr, l), room_of(tr, l)].join(" · ")
}

fn card(fmt: &SchoolFormat, label: String, date: NaiveDate, start: NaiveTime, end: NaiveTime, who: String, room: String) -> Line {
    Line { label, time: fmt.time_range(start, end), day: fmt.session_day(date), who, room, new: false, time_changed: false, day_changed: false, who_changed: false, room_changed: false }
}

/// The lesson after a change, each value that differs marked on both cards.
fn compare(before: &mut Line, after: &mut Line) {
    after.new = true;
    (before.time_changed, after.time_changed) = (before.time != after.time, before.time != after.time);
    (before.day_changed, after.day_changed) = (before.day != after.day, before.day != after.day);
    (before.who_changed, after.who_changed) = (before.who != after.who, before.who != after.who);
    (before.room_changed, after.room_changed) = (before.room != after.room, before.room != after.room);
}

/// Why a lesson opens for reading only, or for future-only weekly changes (067 FR-033).
fn closed_note(tr: Translator, l: &Lesson) -> String {
    if l.can_change() {
        String::new()
    } else if l.can_change_weekly() {
        tr.t("change-past-weekly-only")
    } else if l.status == "cancelled" {
        tr.t("tt-overview-cancelled")
    } else if l.locked || l.marked {
        tr.t("change-error-register-marked")
    } else if l.started {
        tr.t("change-error-lesson-started")
    } else {
        tr.t("change-error-lesson-changed")
    }
}

/// A refusal as the banner and the status; `Err` for what the page cannot say.
fn refused(auth: &Auth, tr: Translator, e: Refusal) -> Result<(StatusCode, String), Problem> {
    let conflict = |key: &str| Ok((StatusCode::CONFLICT, tr.t(key)));
    match e {
        Refusal::NotFound => Err(auth.problem(ProblemCode::NotFound)),
        Refusal::Db(e) => Err(auth.internal(e)),
        Refusal::Invalid(_, key) => Ok((StatusCode::UNPROCESSABLE_ENTITY, tr.t(key))),
        Refusal::LessonChanged(_) => conflict("change-error-lesson-changed"),
        Refusal::PlaceTaken(_) => conflict("change-error-place-taken"),
        Refusal::LessonStarted => conflict("change-error-lesson-started"),
        Refusal::RegisterMarked => conflict("change-error-register-marked"),
        Refusal::AlreadyUndone => conflict("change-error-already-undone"),
    }
}

async fn page(req: &Request<'_>, auth: &Auth, now_ms: u64, at: At, ask: Ask<'_>) -> Result<WeekPage, Problem> {
    let internal = |e: db::Error| auth.internal(e);
    let actor = &req.actor;
    let title = translator_for_actor(actor).t("timetable-title");
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let manage = may(actor, May::ManageSessionChanges);
    let week_start = domain::calendar::week_start(&actor.school.weekend_days);

    // The lesson asked for decides the week when none is named.
    let open: Option<Lesson> = match ask.lesson {
        Some(id) => {
            let today = actor.school.today;
            let found = facts::lessons(&req.tx, today, today, &[id]).await.map_err(internal)?.into_iter().find(|l| l.id == id);
            Some(found.ok_or_else(|| auth.problem(ProblemCode::NotFound))?)
        }
        None => None,
    };
    let near = at.week.or(open.as_ref().map(|l| l.date)).unwrap_or(actor.school.today);
    let ctx = facts::context(req, facts::week_of(near, week_start), &[]).await.map_err(internal)?;
    let from = ctx.week_of(near);
    let to = from + Days::new(7);
    let root = office_root(req);
    let valid_return = safe_return_to(req, at.return_to.as_deref());
    let at = At { return_to: valid_return.clone(), ..at };
    let week_url = format!("{root}/timetables?{}", at.to_query(from));
    let close_url = valid_return.clone().unwrap_or_else(|| week_url.clone());
    let loaded = facts::lessons(&req.tx, from, to, &[]).await.map_err(internal)?;
    let calendar = db::timetable::reads::week_calendar(req, db::timetable::reads::CalendarViewer::Office, from, to, None).await.map_err(internal)?;

    let done_change = match ask.done {
        Some(id) => list::get(req, id).await.map_err(internal)?,
        None => None,
    };
    let done_sessions: Vec<Uuid> = done_change.iter().flat_map(|c| c.items.iter().filter_map(|i| i.session_id)).collect();
    let mut view = ask.view;
    // The times of the lesson being moved, on the week itself.
    let options = match &open {
        Some(l) if manage && l.can_edit() && matches!(view, "time" | "teacher" | "room") => {
            match options::options(req, l.id, Some(from)).await {
                Ok(found) => Some(found),
                Err(Refusal::Db(e)) => return Err(auth.internal(e)),
                Err(_) => None,
            }
        }
        _ => None,
    };
    if options.is_none() && matches!(view, "time" | "teacher" | "room" | "typed") && !open.as_ref().is_some_and(|l| manage && l.can_edit()) {
        view = "";
    }

    let lesson_href = |id: Uuid| format!("{root}/timetable-lessons/{id}?{}", at.to_query(from));
    let mut lessons: Vec<WeekLesson> = loaded
        .iter()
        .filter(|l| l.date >= from && l.date < to && at.subject.shows(l))
        .map(|l| WeekLesson {
            id: l.id.to_string(),
            date: l.date,
            start: l.start,
            end: l.end,
            group: l.group.name.clone(),
            teacher: l.teacher.as_ref().map(|t| t.name.clone()).unwrap_or_default(),
            room: l.room.as_ref().map(|r| r.name.clone()).unwrap_or_default(),
            mark: match l.status.as_str() {
                "cancelled" => tr.t("tt-overview-cancelled"),
                "changed" => tr.t("change-mark"),
                _ if !l.overridden.is_empty() => tr.t("change-mark"),
                _ => String::new(),
            },
            cancelled: l.status == "cancelled",
            extra: l.slot_key.is_none(),
            highlighted: done_sessions.contains(&l.id) || open.as_ref().is_some_and(|o| o.id == l.id),
            href: lesson_href(l.id),
            movable: if manage && l.can_edit() { format!("{root}/timetable-lessons/{}/blocks?week={from}", l.id) } else { String::new() },
        })
        .collect();
    // The original place shows that the lesson moved (FR-011).
    for l in loaded.iter().filter(|l| at.subject.shows(l)) {
        let Some(planned) = l.moved_from().filter(|d| *d >= from && *d < to) else { continue };
        let slot = ctx.slots.iter().find(|s| Some(s.key) == l.slot_key && s.from.is_none_or(|f| f <= planned) && s.to.is_none_or(|u| planned < u));
        let Some(slot) = slot else { continue };
        lessons.push(WeekLesson {
            id: l.id.to_string(),
            date: planned,
            start: slot.start,
            end: slot.end,
            group: l.group.name.clone(),
            teacher: String::new(),
            room: String::new(),
            mark: t1(tr, "change-moved-to", "when", fmt.session_day(l.date)),
            cancelled: true,
            extra: false,
            highlighted: false,
            href: lesson_href(l.id),
            movable: String::new(),
        });
    }

    let places: Vec<WeekPlace> = match (&options, view) {
        (Some(o), "time") => o
            .times
            .iter()
            .map(|p| {
                let mut note: Vec<String> = p.warnings.iter().map(|f| words::finding_text(tr, f)).collect();
                if let Some(room) = p.room.as_ref().filter(|_| p.room_changed) {
                    note.push(t1(tr, "change-moved-room", "room", room.name.clone()));
                }
                let value = format!("{}|{}|{}", p.date, hm(p.start), hm(p.end));
                WeekPlace { date: p.date, start: p.start, end: p.end, field: "place", value, warn: !p.warnings.is_empty(), note: note.join(" · ") }
            })
            .chain(o.swaps.iter().filter_map(|p| {
                let other = p.swap_with.as_ref()?;
                Some(WeekPlace {
                    date: p.date,
                    start: p.start,
                    end: p.end,
                    field: "swap",
                    value: other.id.to_string(),
                    note: t1(tr, "change-swap-with", "group", other.group.name.clone()),
                    warn: false,
                })
            }))
            .collect(),
        _ => Vec::new(),
    };

    let mut day_base = match (&open, view) {
        (Some(l), "time") => format!("{root}/timetable-lessons/{}?view=time&", l.id),
        _ => format!("{root}/timetables?"),
    };
    day_base.push_str(&format!("subject={}", url_encode(&at.pick)));
    if at.regular {
        day_base.push_str("&regular=1");
    }
    if let Some(rt) = &at.return_to {
        day_base.push_str(&format!("&return_to={}", url_encode(rt)));
    }
    let done_day = done_change.as_ref().and_then(|c| c.items.first()).and_then(|i| i.after.weekday);
    let asked_day = at.day.clone().or_else(|| open.as_ref().map(|l| facts::weekday(l.date).to_string())).or_else(|| done_day.map(|d| d.to_string()));
    let axis = week_axis(
        AxisInput {
            from,
            now: ctx.now,
            open: asked_day.as_deref(),
            mode: at.mode,
            recurring: false,
            cluster: at.cluster.as_deref(),
            unavailable: &[],
            read_only: !manage,
            base: &day_base,
            calendar: &calendar,
            hours: &ctx.hours,
            lessons: &lessons,
            places: &places,
        },
        tr,
        &fmt,
    );

    let mode_q = if at.mode == AxisMode::Focus { "&view=focus" } else { "" };
    let nav_to = |week: NaiveDate| format!("{day_base}&week={week}{mode_q}");
    let (is_current, month_tag) = compact_week_meta(from, actor.school.today, tr, &fmt);
    let nav = WeekNav {
        label: String::new(),
        previous: nav_to(from - Days::new(7)),
        next: nav_to(to),
        current: nav_to(facts::week_of(actor.school.today, week_start)),
        is_current,
        month_tag,
    };

    let recent = if manage { list::recent(req, RECENT, 0).await.map_err(internal)? } else { Vec::new() };
    let undo_action = |id: Uuid| format!("{root}/timetable-changes/{id}/undo");
    let recent = recent
        .iter()
        .map(|c| Recent {
            text: words::sentence(tr, &fmt, c),
            by: format!("{} · {}", c.by_name, fmt.datetime(c.at)),
            undo: if c.can_undo { undo_action(c.id) } else { String::new() },
            client_id: uuid_v7(now_ms).to_string(),
        })
        .collect();

    let window = match (ask.confirm, &open) {
        (Some((change, shown)), _) => Some(confirm_window(req, tr, &fmt, &ctx, &at, &close_url, now_ms, &change, &shown)),
        (None, Some(l)) if view != "time" => {
            let root_role = role_root(req);
            let here = lesson_href(l.id);
            let sub_when = when(&fmt, l.date, l.start, l.end);
            let mut title = t1(tr, "change-lesson-of", "group", l.group.name.clone());
            let mut sub = facts_of(tr, &fmt, l);
            let body = match (&options, view) {
                (Some(o), "teacher" | "room") => {
                    let teacher = view == "teacher";
                    title = tr.t(if teacher { "change-who-teaches" } else { "change-which-room" });
                    sub = format!("{} · {sub_when}", l.group.name);
                    let (choices, sections): (&[options::Choice], &[(&str, &str)]) = if teacher {
                        (&o.teachers, &[("free", "change-section-free"), ("outside_hours", "change-section-outside"), ("busy", "change-section-busy"), ("other_staff", "change-section-other")])
                    } else {
                        (&o.rooms, &[("free", "change-room-free"), ("busy", "change-room-busy")])
                    };
                    let sections = sections
                        .iter()
                        .map(|(section, key)| Section {
                            title: tr.t(key),
                            people: choices
                                .iter()
                                .filter(|c| c.section == *section)
                                .map(|c| {
                                    let subject = c.subject.clone().unwrap_or_default();
                                    let busy = c.busy_with.as_ref().zip(c.busy_until).map(|(who, until)| {
                                        tr.t_args("change-busy-until", &Args::new().str("who", who.clone()).str("time", fmt.digits(&hm(until))))
                                    });
                                    Person {
                                        id: c.id.to_string(),
                                        name: c.name.clone(),
                                        words: format!("{} {subject}", c.name),
                                        taken: if busy.is_some() { tr.t(if teacher { "change-taken" } else { "change-room-busy" }) } else { String::new() },
                                        hint: busy.unwrap_or(subject),
                                    }
                                })
                                .collect(),
                        })
                        .filter(|s: &Section| !s.people.is_empty())
                        .collect();
                    Body::People {
                        find: tr.t(if teacher { "change-find-teacher" } else { "change-find-room" }),
                        field: if teacher { "teacherId" } else { "roomId" },
                        sections,
                        absence_href: match l.teacher_id() {
                            Some(t) if teacher => format!("{root_role}/absences/new?staff={t}&date={}", l.date),
                            _ => String::new(),
                        },
                    }
                }
                _ if view == "typed" => {
                    title = tr.t("change-other-time");
                    sub = format!("{} · {sub_when}", l.group.name);
                    Body::Typed {
                        dates: (0..7).map(|i| from + Days::new(i)).map(|d| Choice::new(d.to_string(), fmt.session_day(d))).collect(),
                        date: l.date.to_string(),
                        start: hm(l.start),
                        end: hm(l.end),
                    }
                }
                _ => {
                    let can = manage && l.can_edit();
                    Body::Choices {
                        note: closed_note(tr, l),
                        open: can,
                        teacher: t1(tr, "change-now", "value", teacher_of(tr, l)),
                        room: t1(tr, "change-now", "value", room_of(tr, l)),
                        time_href: format!("{here}&view=time"),
                        teacher_href: format!("{here}&view=teacher"),
                        room_href: format!("{here}&view=room"),
                        cancel_href: if l.slot_key.is_none() { with_return(&crate::session_cancel::cancel_href(actor, l.id), &close_url) } else { String::new() },
                        lesson_href: with_return(&format!("{root_role}/sessions/{}/register", l.id), &close_url),
                        now: Box::new(card(&fmt, String::new(), l.date, l.start, l.end, teacher_of(tr, l), room_of(tr, l))),
                    }
                }
            };
            // The choices show the lesson as a card instead of the line of facts.
            let choices = matches!(body, Body::Choices { .. });
            let (sub, back_href) = if choices { (String::new(), String::new()) } else { (sub, here) };
            Some(Window { title, sub, close_href: close_url.clone(), back_href, session: l.id.to_string(), body })
        }
        _ => match ask.new {
            Some(asked) if manage => Some(new_window(req, auth, &at, from, &ctx, &close_url, asked).await?),
            _ => None,
        },
    };

    let moving = match &open {
        Some(l) if view == "time" => Some(Moving {
            session: l.id.to_string(),
            ask: t1(tr, "change-move-ask", "group", l.group.name.clone()),
            now: format!("{} · {}", teacher_of(tr, l), t1(tr, "change-now", "value", when(&fmt, l.date, l.start, l.end))),
            type_href: format!("{}&view=typed", lesson_href(l.id)),
            stop_href: close_url.clone(),
        }),
        _ => None,
    };

    let mut groups: Vec<(&String, Uuid)> = ctx.groups.iter().map(|(id, g)| (&g.name, *id)).collect();
    groups.sort();
    let picks = vec![
        (tr.t("groups-title"), groups.into_iter().map(|(n, id)| Choice::new(format!("group:{id}"), n.clone())).collect()),
        (tr.t("teachers-directory-title"), ctx.staff.iter().filter(|s| s.teaching).map(|s| Choice::new(format!("teacher:{}", s.id), s.name.clone())).collect()),
        (tr.t("calendar-tab-rooms"), ctx.rooms.iter().map(|r| Choice::new(format!("room:{}", r.id), r.name.clone())).collect()),
    ];

    let mut actions = Vec::new();
    if manage {
        actions.push(HeaderAction { icon: "plus".into(), label: tr.t("change-add-title"), href: format!("{root}/timetable-lessons/new?{}", at.to_query(from)) });
    }
    if may(actor, May::ManageTimetable) {
        actions.push(HeaderAction { icon: "calendar-clock".into(), label: tr.t("tt-prepare"), href: format!("{root}/timetables/versions?prepare=1") });
    }
    actions.push(HeaderAction { icon: "calendar-days".into(), label: tr.t("change-regular-link"), href: format!("{root}/timetables/regular") });

    Ok(WeekPage {
        title,
        no_actions: actions,
        back_href: String::new(),
        notice: ask.notice,
        problem: ask.problem,
        preparing: ctx.draft.is_some(),
        nav,
        week: from.to_string(),
        pick: at.pick.clone(),
        view_mode: at.mode.as_str(),
        regular: at.regular,
        return_to: at.return_to.clone().unwrap_or_default(),
        picks,
        axis,
        manage,
        moving,
        preview_action: format!("{root}/timetable-changes/preview"),
        add_href: format!("{root}/timetable-lessons/new?{}", at.to_query(from)),
        digits: if actor.school.digit_system == "arab" { "arab" } else { "latn" },
        recent,
        done: done_change.map(|c| if c.can_undo { undo_action(c.id) } else { String::new() }),
        window,
        client_id: uuid_v7(now_ms).to_string(),
        root,
        layout,
        tr,
        shell,
    })
}

/// The window of a new lesson (FR-026, FR-027): what the drawing and the week already say is filled in, and the
/// time is checked at once.
async fn new_window(req: &Request<'_>, auth: &Auth, at: &At, from: NaiveDate, ctx: &Context, week_url: &str, asked: &HashMap<String, String>) -> Result<Window, Problem> {
    let tr = translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let get = |name: &str| asked.get(name).map(String::as_str).unwrap_or_default();
    let id_or = |name: &str, shown: Option<Uuid>| Uuid::parse_str(get(name)).ok().or(shown.filter(|_| !asked.contains_key(name)));
    let group = id_or("group", match at.subject { Subject::Group(id) => Some(id), _ => None });
    let room = id_or("room", match at.subject { Subject::Room(id) => Some(id), _ => None });
    let mut teacher = id_or("teacher", match at.subject { Subject::Teacher(id) => Some(id), _ => None });
    // A group brings its teacher, until another is chosen.
    let brought = group.and_then(|g| ctx.groups.get(&g)).and_then(|g| g.assigned.first().copied());
    let mut auto = get("auto").to_string();
    if teacher.is_none() || teacher.is_some_and(|t| t.to_string() == auto) {
        teacher = brought;
        auto = brought.map(|t| t.to_string()).unwrap_or_default();
    }
    let date: NaiveDate = get("date").parse().ok().unwrap_or_else(|| req.actor.school.today.max(from));
    let time = |name: &str| NaiveTime::parse_from_str(get(name), "%H:%M").ok();
    let hour = time("start").and_then(|s| ctx.hours.iter().find(|(a, b)| *a <= s && s < *b));
    // A single press takes the school's lesson hour there; without one, an hour from the press.
    let (start, end) = match (time("start"), time("end"), hour) {
        (Some(s), Some(e), _) => (Some(s), Some(e)),
        (Some(_), None, Some((a, b))) => (Some(*a), Some(*b)),
        (Some(s), None, None) => (Some(s), Some(s + TimeDelta::hours(1))),
        _ => (None, None),
    };

    let (mut findings, mut weekly, mut once) = (Vec::new(), true, true);
    if let (Some(group_id), Some(start), Some(end)) = (group, start, end) {
        match add::preview(req, &AddRequest { group_id, date, start, end, teacher_id: teacher, room_id: room }).await {
            Ok(p) => {
                findings = p.weekly.findings.iter().map(|f| (if f.code.blocks() { "no" } else { "warn" }, words::finding_text(tr, f))).collect();
                weekly = p.weekly.allowed;
                // Taken on the asked day itself: not once either.
                once = p.weekly.clash_week != Some(date);
            }
            Err(e) => {
                findings = vec![("no", refused(auth, tr, e)?.1)];
                (weekly, once) = (false, false);
            }
        }
    }

    let none = |key: &str| Choice::new("", tr.t(key));
    let mut groups: Vec<Choice> = ctx.groups.iter().map(|(id, g)| Choice::new(id.to_string(), g.name.clone())).collect();
    groups.sort_by(|a, b| a.label.cmp(&b.label));
    groups.insert(0, none("timetable-choose"));
    let mut teachers: Vec<Choice> = ctx.staff.iter().filter(|s| s.teaching || Some(s.id) == teacher).map(|s| Choice::new(s.id.to_string(), s.name.clone())).collect();
    teachers.insert(0, none("timetable-none"));
    let mut rooms: Vec<Choice> = ctx.rooms.iter().map(|r| Choice::new(r.id.to_string(), r.name.clone())).collect();
    rooms.insert(0, none("timetable-none"));
    let text = |v: Option<Uuid>| v.map(|v| v.to_string()).unwrap_or_default();
    let root = office_root(req);
    let form = NewForm {
        action: format!("{root}/timetable-lessons/new"),
        once_action: format!("{root}/sessions/new"),
        preview_action: format!("{root}/timetable-changes/preview"),
        dates: (0..7).map(|i| from + Days::new(i)).map(|d| Choice::new(d.to_string(), fmt.session_day(d))).collect(),
        date: date.to_string(),
        start: start.map(hm).unwrap_or_default(),
        end: end.map(hm).unwrap_or_default(),
        groups,
        group: text(group),
        teachers,
        teacher: text(teacher),
        auto,
        rooms,
        room: text(room),
        findings,
        weekly,
        once,
        regular: at.regular,
    };
    Ok(Window { title: tr.t("change-add-title"), sub: String::new(), close_href: week_url.to_string(), back_href: String::new(), session: String::new(), body: Body::New(Box::new(form)) })
}

#[allow(clippy::too_many_arguments)]
fn confirm_window(_req: &Request<'_>, tr: Translator, fmt: &SchoolFormat, ctx: &Context, at: &At, close_url: &str, now_ms: u64, change: &ChangeRequest, p: &Preview) -> Window {
    let action = change.action;
    let adding = action == Action::Add;
    let regular = at.regular;
    // A new lesson has nothing before it.
    let day = p.before.first().map(|l| l.date).or_else(|| change.date).unwrap_or(ctx.today);
    let weekly_lesson = p.before.iter().all(|l| l.slot_key.is_some());
    let teacher = change.teacher_id.and_then(|t| ctx.member(t)).map(|s| s.name.clone());

    let mut lines = Vec::new();
    let mut moved_room = String::new();
    if let (true, Some(after)) = (adding, p.after.first()) {
        let who = p.teachers.first().map_or_else(|| tr.t("schedule-no-teacher"), |t| t.name.clone());
        let room = after.room.as_ref().map_or_else(|| tr.t("change-no-room"), |r| r.name.clone());
        lines.push(Line { new: true, ..card(fmt, tr.t("change-after"), after.date, after.start, after.end, who, room) });
    }
    for (i, before) in p.before.iter().enumerate() {
        let label = |key: &str| if p.before.len() > 1 { before.group.name.clone() } else { tr.t(key) };
        if action == Action::Cancel {
            lines.push(card(fmt, label("change-before"), before.date, before.start, before.end, teacher_of(tr, before), room_of(tr, before)));
            continue;
        }
        let Some(after) = p.after.get(i) else { continue };
        let mut old = card(fmt, label("change-before"), before.date, before.start, before.end, teacher_of(tr, before), room_of(tr, before));
        let room = after.room.as_ref().map_or_else(|| tr.t("change-no-room"), |r| r.name.clone());
        let who = teacher.clone().unwrap_or_else(|| teacher_of(tr, before));
        let mut new = card(fmt, label("change-after"), after.date, after.start, after.end, who, room);
        compare(&mut old, &mut new);
        lines.extend([old, new]);
        if after.room_changed && change.room_id.is_none() {
            if let Some(room) = &after.room {
                moved_room = t1(tr, "change-moved-room", "room", room.name.clone());
            }
        }
    }

    let findings = |s: &ScopePreview| -> Vec<(&'static str, String)> {
        s.findings.iter().map(|f| (if f.code.blocks() { "no" } else { "warn" }, words::finding_text(tr, f))).collect()
    };
    let mut whens = Vec::new();
    // Cancelling once is 038's window, which checks it (FR-013). Regular timetable and past/locked recurring lessons lock to weekly (067 FR-020, FR-033).
    let past_weekly_only = !adding && !regular && !p.before.iter().all(Lesson::can_change);
    let weekly_only = regular || past_weekly_only;
    let once_allowed = !weekly_only && (action == Action::Cancel || p.once.allowed);
    if !adding && !weekly_only {
        whens.push(When {
            value: "once",
            title: tr.t("change-once"),
            hint: t1(tr, "change-once-date", "date", fmt.session_day(p.after.first().map_or(day, |a| a.date))),
            allowed: once_allowed,
            checked: once_allowed,
            findings: findings(&p.once),
            notes: Vec::new(),
        });
    }
    let mut singles = Vec::new();
    if weekly_lesson {
        let w = &p.weekly;
        let hint = match w.until {
            Some(until) => tr.t_args("change-weekly-until", &Args::new().str("date", fmt.session_day(w.from)).str("to", fmt.session_day(until))),
            None => t1(tr, "change-weekly-from", "date", fmt.session_day(w.from)),
        };
        let mut notes = Vec::new();
        if let Some(week) = w.clash_week {
            notes.push(t1(tr, "change-clash-week", "date", fmt.session_day(week)));
        }
        if w.teacher_joins_group {
            notes.push(t1(tr, "change-teacher-joins", "date", fmt.session_day(w.from)));
        }
        match w.prepared {
            "also_changed" => notes.push(tr.t("change-prepared-also")),
            "kept_its_own" => notes.push(tr.t("change-prepared-kept")),
            _ => {}
        }
        singles = w.single_changes.iter().map(|l| format!("{} · {}", l.group.name, when(fmt, l.date, l.start, l.end))).collect();
        whens.push(When { value: "weekly", title: tr.t("change-weekly"), hint, allowed: w.allowed, checked: w.allowed && (adding || weekly_only || !once_allowed), findings: findings(w), notes });
    }

    // What both answers would say is said once, above them.
    let mut shared = Vec::new();
    if let [a, b] = whens.as_mut_slice() {
        shared = a.findings.iter().filter(|f| b.findings.contains(f)).cloned().collect();
        a.findings.retain(|f| !shared.contains(f));
        b.findings.retain(|f| !shared.contains(f));
    }

    let mut hidden: Vec<(String, String)> = vec![("action".into(), action.as_str().into())];
    let mut put = |name: &str, value: Option<String>| {
        if let Some(v) = value {
            hidden.push((name.into(), v));
        }
    };
    put("sessionId", change.session_id.map(|v| v.to_string()));
    put("withSessionId", change.with_session_id.map(|v| v.to_string()));
    put("date", change.date.map(|v| v.to_string()));
    put("start", change.start.map(hm));
    put("end", change.end.map(hm));
    put("teacherId", change.teacher_id.map(|v| v.to_string()));
    put("roomId", change.room_id.map(|v| v.map_or_else(String::new, |r| r.to_string())));
    put("groupId", p.groups.first().filter(|_| adding).map(|g| g.id.to_string()));
    put("on", Some(day.to_string()));
    put("clientId", Some(uuid_v7(now_ms).to_string()));
    if at.mode == AxisMode::Focus {
        put("view", Some("focus".into()));
    }
    if regular {
        put("regular", Some("1".into()));
    }
    if let Some(rt) = &at.return_to {
        put("return_to", Some(rt.clone()));
    }
    for (id, fingerprint) in &p.fingerprints {
        put(&format!("fp.{id}"), Some(fingerprint.clone()));
    }

    let names = |list: &[db::timetable::preview::Named]| list.iter().map(|n| n.name.clone()).collect::<Vec<_>>().join("، ");
    let view = ConfirmView {
        lines,
        shared,
        moved_room,
        once: whens.iter().any(|w| w.value == "once" && w.allowed),
        weekly: whens.iter().any(|w| w.value == "weekly" && w.allowed),
        whens,
        singles,
        hidden,
        notify: tr.t_args("change-notify-families", &Args::new().str("groups", names(&p.groups)).num("count", p.pupils)),
        told: if p.teachers.is_empty() { String::new() } else { t1(tr, "change-teachers-told", "names", names(&p.teachers)) },
        delay: tr.t(if p.leaves_at_once { "change-notice-now" } else { "change-notice-delay" }),
        danger: action == Action::Cancel,
        added: adding,
        scope_note: if regular {
            tr.t("wg-regular-scope-note")
        } else if past_weekly_only {
            tr.t("change-past-weekly-only")
        } else {
            String::new()
        },
    };
    Window {
        title: tr.t(match action {
            Action::Teacher => "change-teacher",
            Action::Room => "change-room",
            Action::Cancel => "change-cancel",
            Action::Swap => "change-swaps-title",
            Action::Add => "change-add-title",
            _ => "change-time",
        }),
        sub: p.groups.first().map(|g| g.name.clone()).unwrap_or_default(),
        close_href: close_url.to_string(),
        // The close button is enough.
        back_href: String::new(),
        session: p.before.first().map(|l| l.id.to_string()).unwrap_or_default(),
        body: Body::Confirm(Box::new(view)),
    }
}

/// The change a form asks for: the confirmation's own fields, or a chosen place, person or room.
fn change_of(form: &Form) -> Option<ChangeRequest> {
    let id = |name: &str| form.optional(name).and_then(|v| Uuid::parse_str(&v).ok());
    let (mut date, mut start, mut end) = (form.text("date"), form.text("start"), form.text("end"));
    if let Some(place) = form.optional("place") {
        let mut parts = place.splitn(3, '|').map(String::from);
        (date, start, end) = (parts.next()?, parts.next()?, parts.next()?);
    }
    let time = |v: &str| NaiveTime::parse_from_str(v, "%H:%M").ok();
    let action = match form.optional("action") {
        Some(a) => Action::parse(&a).filter(|a| *a != Action::Undo)?,
        None if form.get("swap").is_some() => Action::Swap,
        None if form.get("teacherId").is_some() => Action::Teacher,
        None if form.get("roomId").is_some() => Action::Room,
        None if !date.is_empty() => Action::Move,
        None => return None,
    };
    Some(ChangeRequest {
        action,
        session_id: id("sessionId"),
        with_session_id: id("swap").or_else(|| id("withSessionId")),
        date: date.parse().ok(),
        start: time(&start),
        end: time(&end),
        // The window of a new lesson names them as its address does.
        teacher_id: id("teacherId").or_else(|| id("teacher")),
        room_id: form.get("roomId").or_else(|| form.get("room")).map(|v| Uuid::parse_str(v).ok()),
    })
}

/// `add` has no lesson to start from: the group and the place come with the form.
fn add_of(form: &Form, change: &ChangeRequest) -> Option<AddRequest> {
    Some(AddRequest {
        group_id: form.optional("groupId").or_else(|| form.optional("group")).and_then(|v| Uuid::parse_str(&v).ok())?,
        date: change.date?,
        start: change.start?,
        end: change.end?,
        teacher_id: change.teacher_id,
        room_id: change.room_id.flatten(),
    })
}

async fn preview_of(req: &Request<'_>, change: &ChangeRequest, added: Option<&AddRequest>) -> Result<Preview, Refusal> {
    match added {
        Some(added) => add::preview(req, added).await,
        None => preview::preview(req, change).await,
    }
}

fn html(status: StatusCode, page: &WeekPage) -> Result<Response, Problem> {
    Ok(no_store(render(status, page, &HeaderMap::new())?))
}

async fn week(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, May::ViewDraftTimetable);
    let tr = translator_for_actor(&req.actor);
    let ask = Ask {
        lesson: query.get("lesson").and_then(|v| Uuid::parse_str(v).ok()),
        notice: match query.get("notice").map(String::as_str) {
            Some("undone") => Some(("success", tr.t("change-undone"))),
            _ => crate::web::session_cancel::notice(tr, &query),
        },
        done: query.get("done").and_then(|v| Uuid::parse_str(v).ok()),
        ..Ask::default()
    };
    html(StatusCode::OK, &page(&req, &auth, (config.now_ms)(), At::query(&query), ask).await?)
}

async fn lesson(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let id = crate::web::office::sessions::id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, May::ViewDraftTimetable);
    let ask = Ask { lesson: Some(id), view: query.get("view").map(String::as_str).unwrap_or_default(), ..Ask::default() };
    html(StatusCode::OK, &page(&req, &auth, (config.now_ms)(), At::query(&query), ask).await?)
}

async fn new_lesson(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, May::ManageSessionChanges);
    // «هذه المرة فقط» asked for in the address is 039's form.
    if query.get("once").is_some_and(|v| v == "1") {
        let given: Vec<String> = ["group", "date", "start", "end", "teacher", "room"].iter().filter_map(|k| Some(format!("{k}={}", url_encode(query.get(*k)?)))).collect();
        return Ok(see_other(&format!("{}/sessions/new?{}", office_root(&req), given.join("&"))));
    }
    let ask = Ask { new: Some(&query), ..Ask::default() };
    html(StatusCode::OK, &page(&req, &auth, (config.now_ms)(), At::query(&query), ask).await?)
}

/// Where the lesson cannot go, or goes with a warning: what the island paints while dragging (FR-008).
async fn blocks(auth: Auth, Extension(db): Extension<Db>, Path(params): Path<HashMap<String, String>>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = crate::web::office::sessions::id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, May::ManageSessionChanges);
    let tr = translator_for_actor(&req.actor);
    let week = query.get("week").and_then(|v| v.parse().ok());
    match options::options(&req, id, week).await {
        Ok(found) => Ok(no_store(Json(serde_json::json!({ "blocks": words::options_json(tr, &found)["blocks"] })).into_response())),
        Err(e) => Ok((refused(&auth, tr, e)?.0, "").into_response()),
    }
}

/// The page again, with why a change was refused and, when it still can be shown, what it would do now.
async fn again(req: &Request<'_>, auth: &Auth, now_ms: u64, at: At, change: ChangeRequest, added: Option<AddRequest>, refusal: Refusal) -> Result<Response, Problem> {
    let tr = translator_for_actor(&req.actor);
    let (status, problem) = refused(auth, tr, refusal)?;
    let lesson = change.session_id;
    let confirm = preview_of(req, &change, added.as_ref()).await.ok().map(|p| (change, p));
    let ask = Ask { lesson, confirm, problem: Some(problem), ..Ask::default() };
    html(status, &page(req, auth, now_ms, at, ask).await?)
}

async fn preview_change(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, May::ManageSessionChanges);
    let form = Form::parse(&body);
    let change = change_of(&form).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let (at, now_ms) = (At::form(&form), (config.now_ms)());
    let added = match change.action {
        Action::Add => Some(add_of(&form, &change).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?),
        _ => None,
    };
    match preview_of(&req, &change, added.as_ref()).await {
        Ok(shown) => {
            let ask = Ask { lesson: change.session_id, confirm: Some((change, shown)), ..Ask::default() };
            html(StatusCode::OK, &page(&req, &auth, now_ms, at, ask).await?)
        }
        Err(e) => {
            let (status, problem) = refused(&auth, translator_for_actor(&req.actor), e)?;
            let ask = Ask { lesson: change.session_id, problem: Some(problem), ..Ask::default() };
            html(status, &page(&req, &auth, now_ms, at, ask).await?)
        }
    }
}

/// The day the changed lesson is on, to open that week and day.
fn landing_day(change: &list::Change, week_start: i16, on: Option<NaiveDate>) -> NaiveDate {
    let side = change.items.first().map(|i| &i.after);
    if change.scope == Scope::Once {
        return side.and_then(|s| s.date).unwrap_or(change.effective_from);
    }
    let weekday = side.and_then(|s| s.weekday).unwrap_or_else(|| facts::weekday(change.effective_from));
    let mut day = facts::week_of(change.effective_from, week_start) + Days::new((weekday - week_start).rem_euclid(7) as u64);
    if day < change.effective_from {
        day = day + Days::new(7);
    }
    // The week the person was looking at, when the change already applies there.
    while on.is_some_and(|on| facts::week_of(day, week_start) < facts::week_of(on, week_start)) {
        day = day + Days::new(7);
    }
    day
}

async fn apply_change(
    auth: Auth,
    State(config): State<Config>,
    queue: Option<Extension<EventsQueue>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, May::ManageSessionChanges);
    let form = Form::parse(&body);
    let change = change_of(&form).ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let (mut at, now_ms) = (At::form(&form), (config.now_ms)());
    let root = office_root(&req);
    let invalid = || auth.problem(ProblemCode::ValidationFailed);
    let scope = Scope::parse(&form.text("scope")).ok_or_else(invalid)?;
    if at.regular && scope == Scope::Once {
        let tr = translator_for_actor(&req.actor);
        let ask = Ask { lesson: change.session_id, problem: Some(tr.t("wg-regular-scope-note")), ..Ask::default() };
        return html(StatusCode::UNPROCESSABLE_ENTITY, &page(&req, &auth, now_ms, at, ask).await?);
    }
    if change.action == Action::Cancel && scope == Scope::Once {
        let session = change.session_id.ok_or_else(invalid)?;
        let today = req.actor.school.today;
        let found = facts::lessons(&req.tx, today, today, &[session]).await.map_err(|e| auth.internal(e))?.into_iter().find(|l| l.id == session);
        let Some(found) = found else {
            return Err(auth.problem(ProblemCode::NotFound));
        };
        if !found.can_change() {
            let tr = translator_for_actor(&req.actor);
            let e = if found.locked || found.marked { Refusal::RegisterMarked } else if found.started { Refusal::LessonStarted } else { Refusal::LessonChanged(None) };
            let (status, problem) = refused(&auth, tr, e)?;
            let ask = Ask { lesson: Some(session), problem: Some(problem), ..Ask::default() };
            return html(status, &page(&req, &auth, now_ms, at, ask).await?);
        }
        let week = at.week.unwrap_or(today);
        let back = safe_return_to(&req, at.return_to.as_deref()).unwrap_or_else(|| format!("{root}/timetables?{}", at.to_query(week)));
        return Ok(see_other(&with_return(&crate::session_cancel::cancel_href(&req.actor, session), &back)));
    }
    let fingerprints: BTreeMap<String, String> = form.pairs().filter_map(|(k, v)| Some((k.strip_prefix("fp.")?.to_string(), v.to_string()))).collect();
    let confirm = Confirm {
        client_id: Uuid::parse_str(&form.text("clientId")).map_err(|_| invalid())?,
        scope,
        notify_families: form.get("notify").is_some(),
        replace: form.get("singleChanges") == Some("replace"),
        fingerprints,
        channel: crate::extra_sessions::channel(&auth.path, headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok())).as_str(),
        change_id: uuid_v7(now_ms),
        publication_id: uuid_v7(now_ms),
        assignment_id: uuid_v7(now_ms),
    };
    let added = match change.action {
        Action::Add => Some(add_of(&form, &change).ok_or_else(invalid)?),
        _ => None,
    };
    let applied = match &added {
        Some(added) => add::apply(&req, added, &confirm).await,
        None => apply::apply(&req, &change, &confirm).await,
    };
    match applied {
        Ok(done) => {
            let made = list::get(&req, done.id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
            let week_start = domain::calendar::week_start(&req.actor.school.weekend_days);
            let day = landing_day(&made, week_start, form.get("on").and_then(|v| v.parse().ok()));
            at.day = Some(facts::weekday(day).to_string());
            let to = match safe_return_to(&req, at.return_to.as_deref()) {
                Some(rt) => with_notice_param(&rt, "done", &done.id.to_string()),
                None => format!("{root}/timetables?{}&done={}", at.to_query(facts::week_of(day, week_start)), done.id),
            };
            let school = req.actor.school_id;
            req.commit().await.map_err(|e| auth.internal(e))?;
            crate::timetable_changes::announce(queue.as_ref().map(|q| &q.0), school, done.intents.into_iter().flatten(), done.delay).await;
            Ok(see_other(&to))
        }
        Err(e) => {
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let req = auth.begin(&mut conn).await?;
            again(&req, &auth, now_ms, at, change, added, e).await
        }
    }
}

async fn undo_change(
    auth: Auth,
    State(config): State<Config>,
    queue: Option<Extension<EventsQueue>>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, Problem> {
    let id = crate::web::office::sessions::id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, May::ManageSessionChanges);
    let form = Form::parse(&body);
    let (at, now_ms) = (At::form(&form), (config.now_ms)());
    let tr = translator_for_actor(&req.actor);
    let reason = tr.t("change-undo-reason");
    let input = Undo {
        client_id: Uuid::parse_str(&form.text("clientId")).map_err(|_| auth.problem(ProblemCode::ValidationFailed))?,
        change_id: uuid_v7(now_ms),
        publication_id: uuid_v7(now_ms),
        channel: crate::extra_sessions::channel(&auth.path, headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok())),
        reason: &reason,
    };
    match undo::undo(&req, id, &input).await {
        Ok(done) => {
            // A restored cancellation tells whoever was told of it (038 FR-062).
            let sent = match done.restored {
                Some(restored) => crate::session_cancel::finish(&req, restored, None).await.map_err(|e| match e.code() {
                    Ok(code) => auth.problem(code),
                    Err(cause) => auth.internal(cause),
                })?,
                None => Default::default(),
            };
            let week = at.week.unwrap_or(req.actor.school.today);
            let to = match safe_return_to(&req, at.return_to.as_deref()) {
                Some(rt) => with_notice_param(&rt, "notice", "undone"),
                None => format!("{}/timetables?{}&notice=undone", office_root(&req), at.to_query(week)),
            };
            let school = req.actor.school_id;
            req.commit().await.map_err(|e| auth.internal(e))?;
            drop(conn);
            crate::session_cancel::announce(&db, queue.as_ref().map(|q| &q.0), school, sent, now_ms).await;
            crate::timetable_changes::announce(queue.as_ref().map(|q| &q.0), school, done.intents, apply::NOTICE_DELAY).await;
            Ok(see_other(&to))
        }
        Err(e) => {
            let (status, problem) = refused(&auth, tr, e)?;
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let req = auth.begin(&mut conn).await?;
            html(status, &page(&req, &auth, now_ms, at, Ask { problem: Some(problem), ..Ask::default() }).await?)
        }
    }
}
