//! Office absent pupils list and family call sheet web pages (feature 004 US6 T138; web-routes.md).

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::contact::{self, StartAttemptInput};
use domain::attendance::Mark;
use domain::{Action, Resource};
use i18n::Translator;
use uuid::Uuid;

use crate::Config;
use crate::api::attendance::map_contact_refusal;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::ui::{HeaderAction, Tab};
use crate::web::attendance_ui::{
    allow_action, mark_label, now_utc, private_no_store, school_today,
};
use crate::web::students::common::{chrome, home_path};
use crate::web::{render, see_other};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/attendance/absent", get(absent_list))
        .route("/s/{slug}/{role}/students/{studentId}/contact", get(call_sheet))
        .route("/s/{slug}/{role}/students/{studentId}/contact-attempts", post(log_attempt))
        .route("/s/{slug}/{role}/contact-attempts/{attemptId}/outcome", post(record_outcome))
}

struct AbsentRow {
    student_name: String,
    group_label: String,
    mark_label: String,
    mark: String,
    followup_label: String,
    call_href: String,
    pupil_href: String,
}

#[derive(Template)]
#[template(path = "attendance/office/absent.html")]
struct AbsentPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    date_label: String,
    date_input: String,
    action: String,
    no_actions: Vec<HeaderAction>,
    tabs: Vec<Tab>,
    back_href: String,
    items: Vec<AbsentRow>,
}

struct CallGuardianRow {
    guardian_id: String,
    name: String,
    relationship: String,
    verified: bool,
    tel_display: String,
    tel_href: String,
}

struct CallAttemptRow {
    outcome_label: String,
    started_by: String,
    started_at: String,
    note: String,
    can_set_outcome: bool,
    outcome_action: String,
}

#[derive(Template)]
#[template(path = "attendance/office/call_sheet.html")]
struct CallSheetPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    notice: Option<String>,
    attempt_action: String,
    guardians: Vec<CallGuardianRow>,
    attempts: Vec<CallAttemptRow>,
}

async fn absent_list(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let today = school_today(&req.actor, now_utc(&config));
    let date = query
        .get("date")
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        .unwrap_or(today);
    let group_id = query.get("group").and_then(|s| Uuid::parse_str(s).ok());
    let stored = db::attendance_settings::get(&req.tx).await.map_err(|e| auth.internal(e))?;
    let (raw, _) = contact::absent_pupils(&req.tx, date, group_id, 100, 0)
        .await
        .map_err(|e| auth.internal(e))?;

    let tr = crate::page::translator_for_actor(&req.actor);
    let title = tr.t("contact-absent-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let root = format!("/s/{}/{}", req.actor.school.slug, req.actor.role.as_str());
    let items = raw
        .iter()
        .map(|i| {
            let followup = if i.attempts == 0 {
                tr.t("contact-not-called")
            } else if let Some(ref o) = i.last_outcome {
                format!("{}: {}", tr.t("contact-called"), tr.t(&format!("contact-outcome-{o}")))
            } else {
                tr.t("contact-called")
            };
            AbsentRow {
                student_name: i.student_name.clone(),
                group_label: i.group_label.clone(),
                mark: i.mark.clone(),
                mark_label: Mark::parse(&i.mark)
                    .map(|mk| mark_label(&tr, &stored.settings.mark_labels, mk))
                    .unwrap_or_else(|| i.mark.clone()),
                followup_label: followup,
                call_href: format!("{root}/students/{}/contact", i.student_id),
                pupil_href: format!("{root}/students/{}/attendance", i.student_id),
            }
        })
        .collect();
    let page = AbsentPage {
        layout,
        tr,
        shell,
        title,
        date_label: fmt.date(date),
        date_input: date.to_string(),
        action: format!("{root}/attendance/absent"),
        no_actions: Vec::new(),
        tabs: super::cover::daily_tabs(&req.actor, tr, "absent"),
        back_href: home_path(&req.actor),
        items,
    };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn call_sheet(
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
    let today = school_today(&req.actor, now_utc(&config));
    if !allow_action(&req, Action::StartContactAttempt, &Resource::Student { school_id: req.actor.school_id, student_id }, today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let linked = db::relationships::guardians_of(&req.tx, student_id, today)
        .await
        .map_err(|e| auth.internal(e))?;
    let raw_attempts = contact::list_attempts_for_student(&req.tx, student_id)
        .await
        .map_err(|e| auth.internal(e))?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let title = tr.t("contact-call-sheet-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let root = format!("/s/{}/{}", req.actor.school.slug, req.actor.role.as_str());
    let fmt = SchoolFormat::new(&req.actor.school, tr);

    let guardians = linked
        .into_iter()
        .map(|g| {
            let num = g.contact.as_ref().and_then(|c| c.number.as_ref());
            let tel_display = num.map(|n| n.number_e164.clone()).unwrap_or_default();
            let tel_href = if tel_display.is_empty() { String::new() } else { format!("tel:{tel_display}") };
            CallGuardianRow {
                guardian_id: g.guardian_id.to_string(),
                name: g.name_ar.filter(|s| !s.trim().is_empty()).or(g.name_latin).unwrap_or_default(),
                relationship: g.relationship,
                verified: num.is_some_and(|n| n.verified_at.is_some()),
                tel_display,
                tel_href,
            }
        })
        .collect();

    let attempts = raw_attempts
        .iter()
        .map(|a| CallAttemptRow {
            outcome_label: a
                .outcome
                .as_deref()
                .map(|o| tr.t(&format!("contact-outcome-{o}")))
                .unwrap_or_else(|| tr.t("contact-called")),
            started_by: a.started_by.clone(),
            started_at: fmt.datetime(a.started_at),
            note: a.note.clone().unwrap_or_default(),
            can_set_outcome: a.outcome.is_none(),
            outcome_action: format!("{root}/contact-attempts/{}/outcome", a.id),
        })
        .collect();

    let page = CallSheetPage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: format!("{root}/attendance/absent"),
        notice: query.get("notice").map(|k| tr.t(k)),
        attempt_action: format!("{root}/students/{student_id}/contact-attempts"),
        guardians,
        attempts,
    };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn log_attempt(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let student_id = params
        .get("studentId")
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let today = school_today(&req.actor, now);
    if !allow_action(&req, Action::StartContactAttempt, &Resource::Student { school_id: req.actor.school_id, student_id }, today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let form = Form::parse(&body);
    let client_id = form
        .get("client_id")
        .and_then(|s| Uuid::parse_str(s.trim()).ok())
        .unwrap_or_else(|| uuid_v7((config.now_ms)()));
    let guardian_id = form
        .get("guardian_id")
        .and_then(|s| Uuid::parse_str(s.trim()).ok())
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let purpose = form.get("purpose").unwrap_or("absence_follow_up");
    let attendance_mark_id = form.get("attendance_mark_id").and_then(|s| Uuid::parse_str(s.trim()).ok());
    let outcome = form.get("outcome").filter(|s| !s.trim().is_empty());
    let note = form.get("note").filter(|s| !s.trim().is_empty());

    contact::start_attempt(
        &req,
        &StartAttemptInput {
            client_id,
            student_id,
            guardian_id,
            attendance_mark_id,
            purpose,
            outcome,
            note,
            on: today,
            now,
        },
    )
    .await
    .map_err(|r| map_contact_refusal(r, &auth))?;
    let root = format!("/s/{}/{}", req.actor.school.slug, req.actor.role.as_str());
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(private_no_store(see_other(&format!("{root}/students/{student_id}/contact"))))
}

async fn record_outcome(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let attempt_id = params
        .get("attemptId")
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let today = school_today(&req.actor, now);
    if !allow_action(&req, Action::StartContactAttempt, &Resource::Student { school_id: req.actor.school_id, student_id: Uuid::nil() }, today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let form = Form::parse(&body);
    let outcome = form.get("outcome").unwrap_or("");
    let note = form.get("note").filter(|s| !s.trim().is_empty());
    let updated = contact::record_outcome(&req, attempt_id, outcome, note, now)
        .await
        .map_err(|r| map_contact_refusal(r, &auth))?;
    let root = format!("/s/{}/{}", req.actor.school.slug, req.actor.role.as_str());
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(private_no_store(see_other(&format!("{root}/students/{}/contact", updated.student_id))))
}
