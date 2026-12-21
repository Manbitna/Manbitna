//! Office absent pupils list and family call sheet web pages (feature 004 US6 T138; web-routes.md).
//!
//! A call is one contact attempt (015 FR-028). The dial link and the outcome form of a guardian's row
//! carry the same attempt id, so the attempt the dial opens and the outcome chosen afterwards are one
//! record, started and concluded by the people who did each; nothing here guesses that the call
//! connected. The sheet speaks like the student record's call sheet (`students::call`): the
//! relationship in words, the number in national form with the school's digits.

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
use domain::students::Relationship;
use domain::{Action, Resource};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::api::attendance::map_contact_refusal;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::{Shell, display_name};
use crate::render::SchoolFormat;
use crate::ui::{HeaderAction, Tab};
use crate::web::attendance_ui::{
    allow_action, mark_label, now_utc, private_no_store, school_today,
};
use crate::web::students::call::{CallSheet, call_sheet as guardian_sheet};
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
    student_id: String,
    student_name: String,
    group_label: String,
    mark_label: String,
    mark: String,
    followup_label: String,
    call_href: String,
    pupil_href: String,
    profile_href: String,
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

/// One guardian of the pupil on the call sheet.
struct CallGuardianRow {
    guardian_id: String,
    name: String,
    relationship: String,
    /// The student record's call sheet for this guardian: who, the number in national form, the
    /// target of the dial link and its verification. `None` when there is no number to show.
    sheet: Option<CallSheet>,
    /// The id of this row's call: the dial link logs it and the outcome form concludes it. It is the
    /// id of the caller's own attempt of the day while that has no outcome, so a page reopened after
    /// dialling still concludes that attempt instead of starting a second one.
    client_id: String,
    /// "Called at 10:12 · outcome not recorded yet" while the caller's attempt is open.
    pending: String,
}

struct CallAttemptRow {
    /// The `id` of this row's outcome field (unique on the page, for its label).
    field_id: String,
    guardian_name: String,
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
    /// 038 FR-024: a call about a presence request carries its purpose and the request.
    purpose: String,
    presence_request_id: String,
    /// The day of the absent list this sheet was opened from, carried through the forms.
    date_input: String,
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
    let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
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
                student_id: i.student_id.to_string(),
                student_name: i.student_name.clone(),
                group_label: i.group_label.clone(),
                mark: i.mark.clone(),
                mark_label: Mark::parse(&i.mark)
                    .map(|mk| mark_label(&tr, &stored.settings.mark_labels, mk))
                    .unwrap_or_else(|| i.mark.clone()),
                followup_label: followup,
                // A normal link to the call sheet page (015 FR-027): it opens where the call is, and
                // remembers the day so that going back returns to this pupil's row.
                call_href: format!("{root}/students/{}/contact?date={date}", i.student_id),
                pupil_href: format!("{root}/students/{}/attendance", i.student_id),
                profile_href: crate::web::students::common::record_path(&req.actor, i.student_id),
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
        tabs: crate::web::office::daily_ops_tabs(&req.actor, tr, "absent"),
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
    // A pupil this school does not have has no call sheet (never a sheet of nobody).
    let Some(sex) = contact::student_sex(&req.tx, student_id).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::NotFound));
    };
    let linked = db::relationships::guardians_of(&req.tx, student_id, today)
        .await
        .map_err(|e| auth.internal(e))?;
    let raw_attempts = contact::list_attempts_for_student(&req.tx, student_id)
        .await
        .map_err(|e| auth.internal(e))?;
    let tr = crate::page::translator_for_actor(&req.actor);
    let title = tr.t("contact-call-sheet-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let region = req.actor.school.phone_region.clone();
    let gender = if sex.is_female() { i18n::Gender::Female } else { i18n::Gender::Male };

    let guardians = linked
        .iter()
        .map(|g| {
            // The caller's own call of the day that has no outcome yet: the dial and the outcome form
            // of this row go on referring to it.
            let open = raw_attempts.iter().find(|a| {
                a.guardian_id == g.guardian_id
                    && a.outcome.is_none()
                    && a.started_by_membership == req.actor.membership_id
                    && fmt.local_date(a.started_at) == today
            });
            CallGuardianRow {
                guardian_id: g.guardian_id.to_string(),
                name: display_name(g.name_ar.as_deref(), g.name_latin.as_deref()),
                relationship: tr.t_args(
                    Relationship::parse(&g.relationship).map_or("relationship-other", Relationship::message_key),
                    &Args::new().gender(gender),
                ),
                sheet: guardian_sheet(tr, sex, &region, g),
                client_id: open.map_or_else(|| uuid_v7((config.now_ms)()), |a| a.id).to_string(),
                pending: open
                    .map(|a| tr.t_args("contact-pending-outcome", &Args::new().str("time", fmt.time(a.started_at))))
                    .unwrap_or_default(),
            }
        })
        .collect();

    let attempts = raw_attempts
        .iter()
        .map(|a| CallAttemptRow {
            field_id: format!("attempt-outcome-{}", a.id),
            guardian_name: a.guardian_name.clone(),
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

    let date = query.get("date").and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());
    let presence_request = (query.get("purpose").map(String::as_str) == Some("presence_request"))
        .then(|| query.get("request").and_then(|s| Uuid::parse_str(s).ok()))
        .flatten();
    let page = CallSheetPage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        back_href: format!(
            "{root}/attendance/absent?date={}#pupil-{student_id}",
            date.unwrap_or(today)
        ),
        notice: query.get("notice").map(|k| tr.t(k)),
        attempt_action: format!("{root}/students/{student_id}/contact-attempts"),
        purpose: if presence_request.is_some() { "presence_request".into() } else { "absence_follow_up".into() },
        presence_request_id: presence_request.map(|id| id.to_string()).unwrap_or_default(),
        date_input: date.unwrap_or(today).to_string(),
        guardians,
        attempts,
    };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
}

/// Where a form on the call sheet returns to: the sheet again, with the day it was opened from and a
/// word that the call was saved.
fn sheet_path(root: &str, student_id: Uuid, form: &Form) -> String {
    let day = form
        .get("date")
        .and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok())
        .map(|d| format!("&date={d}"))
        .unwrap_or_default();
    let presence = form
        .get("presence_request_id")
        .filter(|s| !s.trim().is_empty())
        .map(|r| format!("&purpose=presence_request&request={}", r.trim()))
        .unwrap_or_default();
    format!("{root}/students/{student_id}/contact?notice=contact-saved-toast{day}{presence}")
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
    // The dial's beacon sends no `outcome` at all. A form that sends one empty chose nothing: it is
    // refused instead of becoming an attempt that quietly has no outcome, and none is ever assumed.
    if form.get("outcome").is_some_and(|s| s.trim().is_empty()) {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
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
            presence_request_id: form.get("presence_request_id").and_then(|s| Uuid::parse_str(s.trim()).ok()),
            outcome,
            note,
            on: today,
            now,
        },
    )
    .await
    .map_err(|r| map_contact_refusal(r, &auth))?;
    let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(private_no_store(see_other(&sheet_path(&root, student_id, &form))))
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
    let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(private_no_store(see_other(&sheet_path(&root, updated.student_id, &form))))
}
