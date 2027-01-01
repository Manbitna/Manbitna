//! The family's schedule pages, web (feature 003 US6 T113; contracts/web-routes.md "Student and guardian pages";
//! FR-019, FR-021).
//!
//! - `GET /s/{slug}/student/schedule?week=`: the student's own week.
//! - `GET /s/{slug}/guardian/child/{studentId}/schedule?week=`: the child's week for a guardian. The reach is
//!   **re-checked on every request**, inside the single query that reads the week
//!   (`db::timetable::reads::family_week`): a guardian whose link has ended, a sibling under another guardian or
//!   an unrelated child answers the 403 page with nothing of the child.
//!
//! Families see published sessions only: no draft, no holiday-cancelled session as a row (a holiday appears as a
//! banner on its days), and no teacher phone number. A room, time or teacher change and a cancellation carry a
//! visible mark and the usual value ("الغرفة ٣ بدل ٢").

use std::collections::HashMap;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Router};
use db::timetable::reads::Reach;
use domain::Role;
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::render::SchoolFormat;
use crate::schedule;
use crate::web::students::common::chrome;
use crate::web::teacher::schedule::{WeekPage, window};
use crate::web::{no_store, render};

pub fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/child/{student_id}/schedule", get(guardian_week))
}

async fn read_and_render(auth: Auth, db: Db, mut query: HashMap<String, String>, role: Role, student: Option<Uuid>, config: &Config) -> Result<Response, Problem> {
    crate::web::teacher::schedule::dated(&mut query);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let actor = &req.actor;
    if actor.role != role {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr0 = crate::page::translator_for_actor(actor);
    let title = tr0.t("schedule-family-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let internal = |e: db::Error| auth.internal(e);
    let today = db::timetable::today(&req).await.map_err(internal)?;
    // The student's own week needs their record; a guardian names the child in the URL.
    let (student_id, reach) = match (role, student) {
        (Role::Guardian, Some(id)) => (id, Reach::Guardian),
        _ => match db::relationships::student_of_person(&req.tx, actor.person_id).await.map_err(internal)? {
            Some(id) => (id, Reach::Student),
            None => return Err(auth.problem(ProblemCode::Forbidden)),
        },
    };
    let base = match student {
        Some(id) => school_path(&actor.school.slug, format_args!("/{}/child/{id}/schedule", actor.role.as_str())),
        None => school_path(&actor.school.slug, format_args!("/{}/schedule", actor.role.as_str())),
    };
    let w = window(actor, tr, today, query.get("week").map(String::as_str), &base);
    let Some(week) = db::timetable::reads::family_week(&req.tx, actor.person_id, reach, student_id, today, w.from, w.to).await.map_err(internal)? else {
        // Not theirs: the 403 page, with nothing of the child.
        return Err(auth.problem(ProblemCode::Forbidden));
    };
    // The week's rows, with the holidays as banners on their days.
    let mut views = week.sessions.clone();
    for (kind, label, date) in &week.holidays {
        views.push(holiday_marker(*date, kind, label));
    }
    let calendar = db::timetable::reads::week_calendar(&req, db::timetable::reads::CalendarViewer::Family { reach, student: student_id }, w.from, w.to, None).await.map_err(internal)?;
    let live = crate::web::voice_lessons::cards(&req, &auth, Some(student_id), config).await?;
    let live_label = tr.t("voice-live-now");
    let primary = match student {
        Some(id) => school_path(&actor.school.slug, format_args!("/guardian/child/{id}/attendance")),
        None => school_path(&actor.school.slug, "/student/attendance"),
    };
    let audio_links: Vec<(String, String, String)> = live
        .iter()
        .filter_map(|call| views.iter().find(|v| v.id == call.session).map(|v| (format!("{} · {}", v.group_label, schedule::span(&fmt, v.start, v.end)), call.href.clone(), live_label.clone())))
        .collect();
    let lessons: Vec<schedule::WeekLesson> = views
        .iter()
        .filter(|v| !v.is_holiday())
        .map(|v| {
            let is_live = live.iter().any(|call| call.session == v.id);
            crate::web::teacher::schedule::session_lesson(v, tr, &fmt, false, false, is_live.then_some(live_label.as_str()), primary.clone())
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
    // 019 US4: a guardian of two or more children switches child here, on the same week and day.
    let children = if student.is_some() { crate::family::children(&req, today).await.map_err(internal)? } else { Vec::new() };
    let keep = {
        let mut params = vec![format!("week={}", w.from)];
        if let Some(view) = query.get("view").filter(|v| *v == "focus" || *v == "week") {
            params.push(format!("view={view}"));
        }
        if let Some(day) = query.get("day").and_then(|v| v.parse::<u8>().ok()) {
            params.push(format!("day={day}"));
        }
        format!("?{}", params.join("&"))
    };
    let switch = if children.len() < 2 {
        Vec::new()
    } else {
        children
            .iter()
            .map(|c| crate::ui::Tab {
                label: crate::page::display_name(c.name_ar.as_deref(), c.name_latin.as_deref()),
                href: school_path(&actor.school.slug, format_args!("/guardian/child/{}/schedule{keep}", c.student_id)),
                selected: Some(c.student_id) == student,
                badge: String::new(),
            })
            .collect()
    };
    let back_href = student.map(|id| school_path(&actor.school.slug, format_args!("/{}/child/{id}", actor.role.as_str()))).unwrap_or_default();
    let page = WeekPage {
        layout,
        tr,
        shell,
        title: tr.t("schedule-family-title"),
        subtitle: week.student_name.clone(),
        no_actions: Vec::new(),
        back_href,
        nav: w.nav,
        axis,
        audio_links,
        switch,
        switch_label: tr.t("guardians-section-children"),
        notice: String::new(),
        banner: String::new(),
    };
    let response = no_store(render(StatusCode::OK, &page, &HeaderMap::new())?);
    Ok(match student {
        Some(id) => super::home::remember_child(response, actor, id),
        None => response,
    })
}

/// A holiday as the day builder expects it: a cancelled session with the reason and the label, which
/// [`schedule::days`] turns into the day's banner and never into a row.
fn holiday_marker(date: chrono::NaiveDate, kind: &str, label: &str) -> db::timetable::reads::SessionView {
    db::timetable::reads::SessionView {
        id: Uuid::nil(),
        group_id: Uuid::nil(),
        group_label: String::new(),
        date,
        start: chrono::NaiveTime::MIN,
        end: chrono::NaiveTime::MIN,
        status: "cancelled".into(),
        cancel_reason: Some(kind.to_string()),
        cancel_note: None,
        holiday_label: Some(label.to_string()),
        room_id: None,
        room_name: None,
        teacher_id: None,
        teacher_name: None,
        extra: false,
        extra_info: None,
        has_slot: false,
        usual_start: None,
        usual_end: None,
        usual_room_id: None,
        usual_room_name: None,
        usual_teacher_id: None,
        usual_teacher_name: None,
        needs_teacher: "none".into(),
        editable: false,
        cover: false,
        moved_from: None,
    }
}

/// The student's own week (called by the teacher module's `{role}` route).
pub async fn student_week(auth: Auth, db: Db, query: HashMap<String, String>, config: &Config) -> Result<Response, Problem> {
    read_and_render(auth, db, query, Role::Student, None, config).await
}

/// `GET /s/{slug}/guardian/schedule` (019 US4, contracts "Web routes"): the last child opened, else the first linked today, on the
/// week and day asked for (303); with no child linked today, the week page's empty state.
pub async fn guardian_first(auth: Auth, db: Db, headers: &HeaderMap, query: HashMap<String, String>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let actor = &req.actor;
    if actor.role != Role::Guardian {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let today = db::timetable::today(&req).await.map_err(|e| auth.internal(e))?;
    let children = crate::family::children(&req, today).await.map_err(|e| auth.internal(e))?;
    if let Some(child) = super::home::selected(&children, None, super::home::last_child(headers, actor)) {
        let mut to = school_path(&actor.school.slug, format_args!("/guardian/child/{child}/schedule"));
        // Only well-formed values travel on: the Location header never carries what the client typed.
        let week = query.get("week").and_then(|v| v.parse::<chrono::NaiveDate>().ok()).map(|d| format!("week={d}"));
        let day = query.get("day").and_then(|v| v.parse::<u8>().ok()).map(|d| format!("day={d}"));
        let kept: Vec<String> = week.into_iter().chain(day).collect();
        if !kept.is_empty() {
            to = format!("{to}?{}", kept.join("&"));
        }
        return Ok(axum::response::Redirect::to(&to).into_response());
    }
    let tr0 = crate::page::translator_for_actor(actor);
    let title = tr0.t("schedule-family-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let base = school_path(&actor.school.slug, "/guardian/schedule");
    let w = window(actor, tr, today, None, &base);
    let axis = schedule::week_axis(
        schedule::AxisInput {
            from: w.from,
            now: today.and_time(chrono::NaiveTime::MIN),
            open: None,
            mode: schedule::AxisMode::Overview,
            recurring: false,
            cluster: None,
            unavailable: &[],
            read_only: true,
            base: &base,
            calendar: &[],
            hours: &[],
            lessons: &[],
            places: &[],
        },
        tr,
        &fmt,
    );
    let page = WeekPage {
        layout,
        tr,
        shell,
        title,
        subtitle: String::new(),
        no_actions: Vec::new(),
        back_href: String::new(),
        nav: w.nav,
        axis,
        audio_links: Vec::new(),
        switch: Vec::new(),
        switch_label: String::new(),
        notice: tr.t("schedule-family-no-child"),
        banner: String::new(),
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn guardian_week(auth: Auth, State(config): State<Config>, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    if params.get("role").and_then(|r| Role::parse(r)) != Some(Role::Guardian) {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let id = params.get("student_id").and_then(|p| Uuid::parse_str(p).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    read_and_render(auth, db, query, Role::Guardian, Some(id), &config).await
}
