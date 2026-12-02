//! Office read-only register view (with correction dialog & history) and pupil attendance page
//! (with separate contact attempts section) (feature 004 US4 T116, US6 T141; web-routes.md).

use std::collections::HashMap;

use askama::Template;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use chrono::{Duration, NaiveDate};
use db::{contact, registers};
use domain::attendance::{Mark, RegisterState, Scope};
use i18n::Translator;
use uuid::Uuid;

use crate::Config;
use crate::api::registers::map_register_refusal;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::ui::HeaderAction;
use crate::web::attendance_ui::{
    attendance_words, format_school_datetime, mark_label, now_utc, private_no_store, school_today,
};
use crate::web::students::common::{chrome, home_path};
use crate::web::render;

pub fn routes() -> Router<Config> {
    Router::new()
        .route(
            "/s/{slug}/{role}/sessions/{sessionId}/register",
            get(show_register_dispatch).post(submit_register_dispatch),
        )
        .route("/s/{slug}/{role}/students/{studentId}/attendance", get(show_pupil))
}

async fn show_register_dispatch(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    if params.get("role").map(String::as_str) == Some("teacher") {
        crate::web::teacher::attendance::registers::show(auth, State(config), Path(params), Query(query), Extension(db), headers).await
    } else {
        show_register(auth, State(config), Path(params), Query(query), Extension(db), headers).await
    }
}

async fn submit_register_dispatch(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<Response, Problem> {
    if params.get("role").map(String::as_str) == Some("teacher") {
        crate::web::teacher::attendance::registers::submit_nojs(auth, State(config), Path(params), Extension(db), headers, body).await
    } else {
        Err(auth.problem(ProblemCode::NotFound))
    }
}

struct OfficePupilRow {
    student_id: String,
    name: String,
    mark: String,
    mark_label: String,
    corrected: bool,
    pupil_href: String,
}

struct HistRow {
    student_name: String,
    from_label: String,
    to_label: String,
    corrected_by: String,
    corrected_at: String,
    reason: String,
}

#[derive(Template)]
#[template(path = "attendance/office/register_office.html")]
struct OfficeRegisterPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    subtitle: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    scope_label: String,
    status_label: String,
    teacher_name: String,
    is_submitted: bool,
    corr_url: String,
    lbl_present: String,
    lbl_absent: String,
    lbl_late: String,
    lbl_excused: String,
    roster: Vec<OfficePupilRow>,
    history: Vec<HistRow>,
}

struct PupilEntryRow {
    group_label: String,
    date_label: String,
    mark_label: String,
    corrected: bool,
    corrections: Vec<String>,
}

struct PupilContactRow {
    outcome_label: String,
    started_by: String,
    started_at: String,
    note: String,
}

#[derive(Template)]
#[template(path = "attendance/office/pupil_attendance.html")]
struct PupilAttendancePage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    student_name: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    entries: Vec<PupilEntryRow>,
    attempts: Vec<PupilContactRow>,
}

async fn show_register(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let session_id = params
        .get("sessionId")
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let now = now_utc(&config);
    let view = registers::get_register(&req.tx, req.actor.membership_id, req.actor.role, session_id, now)
        .await
        .map_err(|r| map_register_refusal(r, &auth))?;
    let hist = registers::history(&req.tx, session_id).await.map_err(|e| auth.internal(e))?;

    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let words = attendance_words(&tr, &view.labels);
    let root = format!("/s/{}/{}", req.actor.school.slug, req.actor.role.as_str());
    let scope_lbl = tr.t(if view.scope == Scope::Day { "register-scope-day" } else { "register-scope-session" });
    let title = format!("{scope_lbl} · {}", view.session.group_label);
    let subtitle = format!(
        "{} · {}-{}",
        fmt.date(view.session.session_date),
        view.session.start_time.format("%H:%M"),
        view.session.end_time.format("%H:%M")
    );
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let tz = &req.actor.school.timezone;

    let roster = view
        .roster
        .iter()
        .map(|e| {
            let m = e.mark.clone().unwrap_or_default();
            let ml = Mark::parse(&m)
                .map(|mk| mark_label(&tr, &view.labels, mk))
                .unwrap_or_else(|| words.unmarked.clone());
            OfficePupilRow {
                student_id: e.student_id.to_string(),
                name: e.name.clone(),
                mark: m,
                mark_label: ml,
                corrected: e.corrected,
                pupil_href: format!("{root}/students/{}/attendance", e.student_id),
            }
        })
        .collect();

    let history = hist
        .iter()
        .map(|c| HistRow {
            student_name: c.student_name.clone(),
            from_label: c
                .from_mark
                .as_deref()
                .and_then(Mark::parse)
                .map(|mk| mark_label(&tr, &view.labels, mk))
                .unwrap_or_else(|| tr.t("ui-empty-cell")),
            to_label: Mark::parse(&c.to_mark)
                .map(|mk| mark_label(&tr, &view.labels, mk))
                .unwrap_or_else(|| c.to_mark.clone()),
            corrected_by: c.corrected_by.clone(),
            corrected_at: format_school_datetime(c.corrected_at, tz),
            reason: c.reason.clone(),
        })
        .collect();

    let page = OfficeRegisterPage {
        layout,
        tr,
        shell,
        title,
        subtitle,
        no_actions: Vec::new(),
        back_href: format!("{root}/registers/outstanding"),
        notice: query.get("notice").map(|k| tr.t(k)),
        scope_label: scope_lbl,
        status_label: tr.t(view.status.message_key()),
        teacher_name: view.teacher_of_record_name,
        is_submitted: view.status == RegisterState::Submitted,
        corr_url: format!("{root}/sessions/{session_id}/register/corrections"),
        lbl_present: words.present,
        lbl_absent: words.absent,
        lbl_late: words.late,
        lbl_excused: words.excused,
        roster,
        history,
    };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn show_pupil(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let student_id = params
        .get("studentId")
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let today = school_today(&req.actor, now_utc(&config));
    let from = query
        .get("from")
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        .unwrap_or_else(|| today - Duration::days(30));
    let to = query
        .get("to")
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        .filter(|t| *t > from)
        .unwrap_or_else(|| today + Duration::days(1));

    let Some(view) = registers::student_attendance(&req.tx, student_id, from, to)
        .await
        .map_err(|e| auth.internal(e))?
    else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    let stored = db::attendance_settings::get(&req.tx).await.map_err(|e| auth.internal(e))?;
    let raw_attempts = contact::list_attempts_for_student(&req.tx, student_id)
        .await
        .map_err(|e| auth.internal(e))?;

    let tr = crate::page::translator_for_actor(&req.actor);
    let title = tr.t("pupil-attendance-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let tz = &req.actor.school.timezone;

    let entries = view
        .entries
        .iter()
        .map(|e| PupilEntryRow {
            group_label: e.session.group_label.clone(),
            date_label: fmt.date(e.register_date),
            mark_label: Mark::parse(&e.mark)
                .map(|mk| mark_label(&tr, &stored.settings.mark_labels, mk))
                .unwrap_or_else(|| e.mark.clone()),
            corrected: e.corrected,
            corrections: e
                .corrections
                .iter()
                .map(|c| format!("{} · {} ({})", c.corrected_by, c.reason, format_school_datetime(c.corrected_at, tz)))
                .collect(),
        })
        .collect();

    let attempts = raw_attempts
        .iter()
        .map(|a| PupilContactRow {
            outcome_label: a
                .outcome
                .as_deref()
                .map(|o| tr.t(&format!("contact-outcome-{o}")))
                .unwrap_or_else(|| tr.t("contact-called")),
            started_by: a.started_by.clone(),
            started_at: format_school_datetime(a.started_at, tz),
            note: a.note.clone().unwrap_or_default(),
        })
        .collect();

    let page = PupilAttendancePage {
        layout,
        tr,
        shell,
        title,
        student_name: view.student_name,
        no_actions: Vec::new(),
        back_href: home_path(&req.actor),
        entries,
        attempts,
    };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
}
