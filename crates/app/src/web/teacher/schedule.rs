//! The teacher's own timetable and the student's week, web (feature 003 US6 T112, T113, T115; contracts/web-routes.md
//! "Teacher pages", "Student and guardian pages"; FR-018, FR-019).
//!
//! `GET /s/{slug}/teacher/schedule?week=` is the teacher's week: only their own sessions, read through
//! `app.session_teacher_of_record` (so cover appears with no change once feature 004 replaces it), changed and
//! cancelled ones marked. `GET /s/{slug}/student/schedule?week=` is the student's own week (`crate::web::family::
//! schedule`). The teacher's **home** shows the next session first; that section is filled by `web::home`
//! (`schedule::home_data`), which is the same read. The route carries `{role}` like every web route; the role
//! decides which week it is, and any other role is a 404.

use std::collections::HashMap;

use askama::Template;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use domain::{Action, Role};
use i18n::{Args, Translator};

use crate::school_host::school_path;
use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::schedule;
use crate::ui::{HeaderAction, WeekNav};
use crate::web::students::common::{allow, chrome};
use crate::web::{no_store, render};

pub fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/schedule", get(week))
}

/// The week page of any of the three roles that have one.
#[derive(Template)]
#[template(path = "schedule/week.html")]
#[allow(dead_code)]
pub struct WeekPage {
    pub layout: Layout,
    pub tr: Translator,
    pub shell: Shell,
    pub title: String,
    pub subtitle: String,
    pub no_actions: Vec<HeaderAction>,
    pub back_href: String,
    pub nav: WeekNav,
    pub axis: schedule::WeekAxis,
    /// 052 FR-002, FR-008: live audio / start-audio links until `week_axis` renders inline audio links.
    pub audio_links: Vec<(String, String, String)>,
    /// 019 US4: the guardian's other children, as tabs; empty with one child and for other roles.
    pub switch: Vec<crate::ui::Tab>,
    pub switch_label: String,
    /// Shown instead of the week when there is no week to show (a guardian with no current child).
    pub notice: String,
    /// 039: the success banner above the week after an extra session was added, changed or cancelled.
    pub banner: String,
}

/// The pieces of a week page that do not depend on whose week it is.
pub struct Window {
    pub from: chrono::NaiveDate,
    pub to: chrono::NaiveDate,
    pub today: chrono::NaiveDate,
    pub label: String,
    pub prev: String,
    pub next: String,
    pub nav: WeekNav,
}

/// `?date=` as Spotlight sends it (044 FR-013): the week holding the date, with that day selected.
/// An explicit `week` or `day` wins.
pub fn dated(query: &mut HashMap<String, String>) {
    if let Some(date) = query.get("date").and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()) {
        query.entry("week".into()).or_insert_with(|| date.to_string());
        query.entry("day".into()).or_insert_with(|| chrono::Datelike::weekday(&date).number_from_monday().to_string());
    }
}

/// The week a request names: `?week=` (any date in it) or this one, on the school's first teaching day, with
/// the links to the weeks around it (`base` is the page's own path).
pub fn window(actor: &db::context::Actor, tr: Translator, today: chrono::NaiveDate, week: Option<&str>, base: &str) -> Window {
    let fmt = SchoolFormat::new(&actor.school, tr);
    let start = schedule::week_start(&actor.school.weekend_days);
    let (from, to) = schedule::week_window(week, today, start);
    let last = to - chrono::Duration::days(1);
    let (is_current, month_tag) = schedule::compact_week_meta(from, today, tr, &fmt);
    let label = tr.t_args("schedule-week-label", &Args::new().str("from", fmt.date(from)).str("to", fmt.date(last)));
    let prev = format!("{base}{}week={}", schedule::query_sep(base), from - chrono::Duration::days(7));
    let next = format!("{base}{}week={}", schedule::query_sep(base), to);
    let nav = WeekNav {
        label: label.clone(),
        previous: prev.clone(),
        next: next.clone(),
        current: base.to_string(),
        is_current,
        month_tag,
    };
    Window { from, to, today, label, prev, next, nav }
}

/// Convert a dated `SessionView` into a read-only `WeekLesson` for `week_axis` (067 FR-022).
pub(crate) fn session_lesson(
    v: &db::timetable::reads::SessionView,
    tr: Translator,
    fmt: &SchoolFormat,
    group_as_teacher: bool,
    hide_teacher: bool,
    extra_mark: Option<&str>,
    href: String,
) -> schedule::WeekLesson {
    let r = schedule::row(v, tr, fmt, "");
    let mut parts = Vec::new();
    if !r.chip_label.is_empty() {
        parts.push(r.chip_label);
    }
    if v.extra && !r.notes.is_empty() {
        parts.extend(r.notes);
    }
    if let Some(m) = extra_mark.filter(|m| !m.is_empty()) {
        parts.push(m.to_string());
    }
    let (group, teacher) = if group_as_teacher && !r.teacher.is_empty() {
        (r.teacher, String::new())
    } else if hide_teacher {
        (r.group, String::new())
    } else {
        (r.group, r.teacher)
    };
    schedule::WeekLesson {
        id: v.id.to_string(),
        date: v.date,
        start: v.start,
        end: v.end,
        group,
        teacher,
        room: r.room,
        mark: parts.join(" · "),
        cancelled: v.status == "cancelled",
        extra: v.extra,
        highlighted: false,
        href,
        movable: String::new(),
    }
}

async fn week(auth: Auth, State(config): State<Config>, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>, headers: HeaderMap) -> Result<Response, Problem> {
    match params.get("role").and_then(|r| Role::parse(r)) {
        Some(Role::Teacher) => teacher_week(auth, db, query, &config).await,
        Some(Role::Student) => crate::web::family::schedule::student_week(auth, db, query, &config).await,
        Some(Role::Guardian) => crate::web::family::schedule::guardian_first(auth, db, &headers, query).await,
        _ => Err(auth.problem(ProblemCode::NotFound)),
    }
}

async fn teacher_week(auth: Auth, db: Db, mut query: HashMap<String, String>, config: &Config) -> Result<Response, Problem> {
    dated(&mut query);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewOwnSchedule)?;
    let actor = &req.actor;
    let title = crate::page::translator_for_actor(actor).t("schedule-teacher-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let today = db::timetable::today(&req).await.map_err(|e| auth.internal(e))?;
    let base = school_path(&actor.school.slug, format_args!("/{}/schedule", actor.role.as_str()));
    let w = window(actor, tr, today, query.get("week").map(String::as_str), &base);
    let views = db::timetable::reads::teacher_sessions(&req.tx, actor.person_id, w.from, w.to).await.map_err(|e| auth.internal(e))?;
    let calendar = db::timetable::reads::week_calendar(&req, db::timetable::reads::CalendarViewer::Teacher, w.from, w.to, None).await.map_err(|e| auth.internal(e))?;
    // 039 T056: an extra session she added opens its own page (history, edit, cancel) until it starts.
    let own_extra: std::collections::HashSet<uuid::Uuid> = if views.iter().any(|v| v.extra) {
        let q = db::extra_sessions::list::Query { from: Some(w.from), to: Some(w.to), ..Default::default() };
        db::extra_sessions::list::list_for(&req, &q).await.map_err(|e| auth.internal(e))?.into_iter().filter(|r| r.open).map(|r| r.session_id).collect()
    } else {
        Default::default()
    };
    // 052 FR-002: the audio action sits on the session itself, so a school with one register a day has it too.
    let mut audio = HashMap::new();
    if crate::web::voice_lessons::available(config.voice_live) {
        for v in views.iter().filter(|v| v.date == today && v.status != "cancelled") {
            if let Some(action) = crate::web::voice_lessons::session_action(&req, &auth, config, tr, v.id).await? {
                audio.insert(v.id, action);
            }
        }
    }
    let audio_links: Vec<(String, String, String)> = views
        .iter()
        .filter_map(|v| audio.get(&v.id).map(|(href, label)| (format!("{} · {}", v.group_label, schedule::span(&fmt, v.start, v.end)), href.clone(), label.clone())))
        .collect();
    let lessons: Vec<schedule::WeekLesson> = views
        .iter()
        .filter(|v| !v.is_holiday())
        .map(|v| {
            let href = if own_extra.contains(&v.id) {
                school_path(&actor.school.slug, format_args!("/teacher/extra-sessions/{}/edit", v.id))
            } else {
                school_path(&actor.school.slug, format_args!("/teacher/sessions/{}/register", v.id))
            };
            session_lesson(v, tr, &fmt, false, true, None, href)
        })
        .collect();
    let now = fmt.local(crate::web::attendance_ui::now_utc(config));
    let axis = schedule::week_axis(
        schedule::AxisInput {
            from: w.from,
            now,
            open: query.get("day").map(String::as_str),
            mode: schedule::AxisMode::parse(query.get("view").map(String::as_str)),
            recurring: false,
            cluster: query.get("cluster").map(String::as_str),
            unavailable: &[],
            read_only: true,
            base: &base,
            calendar: &calendar,
            hours: &[],
            lessons: &lessons,
            places: &[],
        },
        tr,
        &fmt,
    );
    let page = WeekPage {
        layout,
        tr,
        shell,
        title: tr.t("schedule-teacher-title"),
        subtitle: String::new(),
        // 013 FR-013: the teacher's reports of absence are one tap from the week, with a word.
        no_actions: vec![
            HeaderAction {
                icon: "calendar".into(),
                label: tr.t("absence-my-title"),
                href: school_path(&actor.school.slug, "/teacher/absences"),
            },
            // 039 FR-006: «إضافة حصة إضافية» from «جدولي».
            HeaderAction { icon: "plus".into(), label: tr.t("extra-add-action"), href: school_path(&actor.school.slug, "/teacher/extra-sessions/new") },
        ],
        back_href: String::new(),
        nav: w.nav,
        axis,
        audio_links,
        switch: Vec::new(),
        switch_label: String::new(),
        notice: String::new(),
        banner: crate::web::teacher::extra_sessions::notice_text(tr, query.get("notice")),
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}
