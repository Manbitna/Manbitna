//! Support grants, web (feature 001 T081; US7; FR-020, FR-022; web-routes.md "School administration").
//!
//! - `GET …/admin/support`: the school's support grants (operator, purpose, window, status, how many
//!   requests the operator made under it) with a form to grant and a dialog to revoke. Director, or
//!   administrator with `manage_roles`.
//! - `POST …/admin/support`: lets one platform operator read the school's records for a stated purpose
//!   and a chosen duration (at most 7 days), starting now.
//! - `POST …/admin/support/{id}/revoke`: ends it at once, with a reason.
//!
//! Creation and revocation are audited in the same transaction (`support_grant.created`,
//! `support_grant.revoked`); the operator's requests under the grant are audited by the database
//! (`support.access`) and visible in the audit trail. The rules live in [`crate::support`]; the
//! Android app reaches them through `crate::api::admin::support`.

use std::collections::HashMap;

use arabic::digits::localise_digits;
use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::NaiveDateTime;
use db::context::{Actor, Request};
use db::support::SupportState;
use domain::Action;
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, display_name, layout_for_actor, may, translator_for_actor};
use crate::support::{
    DURATIONS, SupportFailure, SupportInput, SupportRefusal, create_support_grant, duration_minutes,
    revoke_support_grant,
};
use crate::data_view::{Action as RowAction, DataView, DvColumn, ListDef, ListState, Row, RowActions};
use crate::render::SchoolFormat;
use crate::services::Services;
use crate::ui::{Cell, HeaderAction, Tab};
use crate::web::listing;
use crate::ui_forms::Choice;
use crate::web::admin::nav;
use crate::web::{no_store, render, see_other};

const LIST_LIMIT: i64 = 100;

pub fn routes() -> Router<Config> {
    let base = "/s/{slug}/{role}/admin/support";
    Router::new()
        .route(base, get(list).post(add))
        .route(&format!("{base}/{{support_id}}/revoke"), post(revoke))
        .route(&format!("{base}/print"), post(print))
}

const DEF: ListDef<'static> = ListDef { views: &[], filters: &[], sorts: &["default", "name", "date"], aliases: &[] };

/// What a row's ⋯ opens: the facts of a grant, and the end of an open one.
pub struct SupportView {
    pub detail_id: String,
    pub title: String,
    pub details: Vec<String>,
    /// `(dialog id, post address)`.
    pub revoke: Option<(String, String)>,
}

#[derive(Default, Clone)]
pub struct SupportErrors {
    pub operator: String,
    pub purpose: String,
    pub duration: String,
}

#[derive(Default, Clone)]
struct FormValues {
    operator: String,
    purpose: String,
    duration: String,
    errors: SupportErrors,
}

pub struct SupportForm {
    pub operators: Vec<Choice>,
    pub durations: Vec<Choice>,
    pub operator: String,
    pub purpose: String,
    pub duration: String,
    pub errors: SupportErrors,
}

#[derive(Template)]
#[template(path = "admin/support.html")]
#[allow(dead_code)]
struct SupportPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    admin_nav_label: String,
    admin_tabs: Vec<Tab>,
    notice: Option<String>,
    problem: Option<String>,
    close_label: String,
    intro: String,
    grants: Vec<SupportView>,
    list: DataView,
    audit_href: String,
    audit_label: String,
    form_title: String,
    form_action: String,
    operator_label: String,
    purpose_label: String,
    duration_label: String,
    max_hint: String,
    submit_label: String,
    form: SupportForm,
}

#[derive(Default)]
struct Shown {
    notice: Option<&'static str>,
    problem: Option<String>,
    form: FormValues,
}

fn notice_key(value: &str) -> Option<&'static str> {
    match value {
        "support-created" => Some("support-created"),
        "support-revoked" => Some("support-revoked"),
        _ => None,
    }
}

fn support_path(actor: &Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}/admin/support", actor.role.as_str()))
}

fn local_text(at: NaiveDateTime, tr: Translator) -> String {
    localise_digits(&at.format("%Y-%m-%d %H:%M").to_string(), tr.digits)
}

/// The support grants as one data view (046): those of the state or of the selection.
async fn support_list(req: &Request<'_>, auth: &Auth, state: &ListState, ids: Option<&[Uuid]>) -> Result<(DataView, Vec<SupportView>), Problem> {
    let actor = &req.actor;
    let tr = translator_for_actor(actor);
    let fmt = SchoolFormat::new(&actor.school, tr);
    let mut rows = db::support::list(&req.tx, &actor.school.timezone, LIST_LIMIT).await.map_err(|e| auth.internal(e))?;
    let operators = db::support::operators(&req.tx).await.map_err(|e| auth.internal(e))?;
    let names: HashMap<Uuid, String> = operators.iter().map(|o| (o.account_id, o.email.clone())).collect();
    rows.retain(|g| listing::chosen(ids, g.id));
    match state.sort.as_str() {
        "name" => rows.sort_by_key(|g| arabic::normalise(&g.purpose)),
        "date" => rows.sort_by_key(|g| g.starts_local),
        _ => {}
    }
    if state.desc {
        rows.reverse();
    }
    let path = support_path(actor);
    let mut list = listing::empty_list(tr, "support-grants", tr.t("support-title"), path.clone(), state, tr.t("support-empty"));
    let mut status = listing::column(tr, "status", "ui-col-status", 14);
    status.trail = true;
    list.columns = vec![
        listing::sortable(listing::column(tr, "name", "support-purpose-label", 26), state, &path),
        DvColumn { optional: true, ..listing::column(tr, "operator", "support-operator-label", 20) },
        listing::sortable(listing::column(tr, "date", "support-col-from", 16), state, &path),
        listing::column(tr, "until", "support-col-until", 16),
        listing::numeric(DvColumn { optional: true, ..listing::column(tr, "accesses", "support-col-accesses", 10) }),
        status,
    ];
    let mut sheets = Vec::new();
    for g in &rows {
        let operator = names.get(&g.operator_account_id).cloned().unwrap_or_default();
        let (from, to) = (local_text(g.starts_local, tr), local_text(g.ends_local, tr));
        let accesses = localise_digits(&g.accesses.to_string(), tr.digits);
        let mut details = vec![
            tr.t_args("support-detail-operator", &Args::new().str("operator", operator.clone())),
            tr.t_args("support-detail-window", &Args::new().str("from", from.clone()).str("to", to.clone())),
            tr.t_args("support-detail-accesses", &Args::new().str("count", accesses.clone())),
        ];
        details.push(match g.last_access_local {
            Some(last) => tr.t_args("support-detail-last", &Args::new().str("date", local_text(last, tr))),
            None => tr.t("support-detail-unused"),
        });
        let by = display_name(g.granted_by_name_ar.as_deref(), g.granted_by_name_latin.as_deref());
        if !by.is_empty() {
            details.push(tr.t_args("grant-detail-by", &Args::new().str("name", by).str("date", from.clone())));
        }
        let (chip, key) = match g.state {
            SupportState::Active => ("present", "support-status-active"),
            SupportState::Scheduled => ("late", "support-status-scheduled"),
            SupportState::Expired => ("neutral", "support-status-expired"),
            SupportState::Revoked => ("absent", "support-status-revoked"),
        };
        let detail_id = format!("support-{}", g.id);
        let revoke = (g.state.is_open() && may(actor, Action::ManageSupportGrants))
            .then(|| (format!("revoke-support-{}", g.id), format!("{path}/{}/revoke", g.id)));
        let mut items = vec![RowAction::link("file-text", tr.t("grant-details"), format!("#{detail_id}"))];
        if let Some((dialog, _)) = &revoke {
            items.push(RowAction { danger: true, ..RowAction::link("circle-minus", tr.t("support-revoke"), format!("#{dialog}")) });
        }
        list.rows.push(Row {
            id: g.id.to_string(),
            name: g.purpose.clone(),
            href: format!("#{detail_id}"),
            second: format!("{from} – {to}"),
            cells: vec![
                Cell::plain(g.purpose.clone()),
                Cell::ltr_text(operator),
                Cell::ltr_text(from),
                Cell::ltr_text(to),
                Cell::plain(accesses),
                Cell::chip(chip, tr.t(key)),
            ],
            actions: RowActions { button: None, items },
            testid: "support-grant".into(),
            data_state: chip.into(),
            ..Row::default()
        });
        sheets.push(SupportView { detail_id, title: g.purpose.clone(), details, revoke });
    }
    list.total = list.rows.len() as i64;
    list.counted(&fmt);
    Ok((list, sheets))
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    document(req, &auth, &services, &Form::parse(&body)).await
}

/// The support grants on paper; the API's print calls it too.
pub(crate) async fn document(req: Request<'_>, auth: &Auth, services: &Services, form: &Form) -> Result<Response, Problem> {
    if !may(&req.actor, Action::ManageSupportGrants) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let state = ListState::parse(DEF, form.pairs().filter(|(k, _)| *k != "cursor"));
    let ids = listing::selection(form);
    let (list, _) = support_list(&req, auth, &state, ids.as_deref()).await?;
    let fmt = SchoolFormat::new(&req.actor.school, translator_for_actor(&req.actor));
    let table = listing::printed(&list, &state, &fmt, "support_grants", "support-title", Vec::new(), ids.is_some());
    listing::print(req, auth, services, table).await
}

async fn build(req: &Request<'_>, auth: &Auth, shown: &Shown, state: &ListState) -> Result<SupportPage, Problem> {
    let actor = &req.actor;
    let tr = translator_for_actor(actor);
    let (list, grants) = support_list(req, auth, state, None).await?;
    let list = listing::paged(list, state, &SchoolFormat::new(&actor.school, tr));
    let operators = db::support::operators(&req.tx).await.map_err(|e| auth.internal(e))?;
    let memberships = db::context::my_memberships(&req.tx, &auth.token.hash())
        .await
        .map_err(|e| auth.internal(e))?;

    let mut choices = vec![Choice::new("", tr.t("action-choose"))];
    choices.extend(operators.iter().filter(|o| o.active).map(|o| Choice::new(o.account_id.to_string(), o.email.clone())));
    let durations = DURATIONS.iter().map(|(v, _, key)| Choice::new(*v, tr.t(key))).collect();

    Ok(SupportPage {
        layout: layout_for_actor(actor, tr, tr.t("support-title")),
        shell: Shell::new(actor, tr, &memberships, auth.school_host.as_ref()).at(&auth.path),
        title: tr.t("support-title"),
        no_actions: vec![HeaderAction { href: "#new-support".into(), icon: "plus".into(), label: tr.t("support-submit") }],
        admin_nav_label: tr.t("admin-nav-label"),
        admin_tabs: nav::tabs(actor, tr, "support"),
        notice: shown.notice.map(|k| tr.t(k)),
        problem: shown.problem.clone(),
        close_label: tr.t("action-close"),
        intro: tr.t("support-intro"),
        grants,
        list,
        audit_href: school_path(&actor.school.slug, format_args!("/{}/admin/audit?action=support.access", actor.role.as_str())),
        audit_label: tr.t("support-audit-link"),
        form_title: tr.t("support-submit"),
        form_action: support_path(actor),
        operator_label: tr.t("support-operator-label"),
        purpose_label: tr.t("support-purpose-label"),
        duration_label: tr.t("support-duration-label"),
        max_hint: tr.t("support-max-hint"),
        submit_label: tr.t("support-submit"),
        form: SupportForm {
            operators: choices,
            durations,
            operator: shown.form.operator.clone(),
            purpose: shown.form.purpose.clone(),
            duration: if shown.form.duration.is_empty() { "2h".to_string() } else { shown.form.duration.clone() },
            errors: shown.form.errors.clone(),
        },
        tr,
    })
}

async fn page_response(req: &Request<'_>, auth: &Auth, shown: &Shown, status: StatusCode) -> Result<Response, Problem> {
    let page = build(req, auth, shown, &ListState::parse(DEF, [])).await?;
    Ok(no_store(render(status, &page, &axum::http::HeaderMap::new())?))
}

async fn list(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ManageSupportGrants) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let shown = Shown { notice: query.get("notice").and_then(|n| notice_key(n)), ..Shown::default() };
    let state = ListState::parse(DEF, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let page = build(&req, &auth, &shown, &state).await?;
    Ok(no_store(render(StatusCode::OK, &page, &axum::http::HeaderMap::new())?))
}

async fn add(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ManageSupportGrants) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = translator_for_actor(&req.actor);
    let form = Form::parse(&body);
    let mut values = FormValues {
        operator: form.text("operator"),
        purpose: form.text("purpose"),
        duration: form.text("duration"),
        errors: SupportErrors::default(),
    };
    let operator = Uuid::parse_str(&values.operator).ok();
    let minutes = duration_minutes(&values.duration);
    if operator.is_none() {
        values.errors.operator = tr.t("support-error-operator");
    }
    if minutes.is_none() {
        values.errors.duration = tr.t("validation-required");
    }
    let (Some(operator), Some(minutes)) = (operator, minutes) else {
        return page_response(&req, &auth, &Shown { form: values, ..Shown::default() }, StatusCode::UNPROCESSABLE_ENTITY).await;
    };
    let input = SupportInput::from_now(operator, values.purpose.clone(), (config.now_ms)(), minutes);
    match create_support_grant(&req, &input, (config.now_ms)()).await {
        Ok(_) => {
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!("{}?notice=support-created", support_path(&actor))))
        }
        Err(SupportFailure::Refused(SupportRefusal::Forbidden)) => Err(auth.problem(ProblemCode::Forbidden)),
        Err(SupportFailure::Refused(SupportRefusal::Field(field, key))) => {
            let text = tr.t(key);
            match field {
                "operator" => values.errors.operator = text,
                "purpose" => values.errors.purpose = text,
                _ => values.errors.duration = text,
            }
            page_response(&req, &auth, &Shown { form: values, ..Shown::default() }, StatusCode::UNPROCESSABLE_ENTITY).await
        }
        Err(SupportFailure::Refused(_)) => Err(auth.problem(ProblemCode::NotFound)),
        Err(SupportFailure::Db(e)) => Err(auth.internal(e)),
    }
}

async fn revoke(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ManageSupportGrants) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = translator_for_actor(&req.actor);
    let id = params
        .get("support_id")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let reason = Form::parse(&body).text("reason");
    let text = match revoke_support_grant(&req, id, &reason).await {
        Ok(_) => {
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            return Ok(see_other(&format!("{}?notice=support-revoked", support_path(&actor))));
        }
        Err(SupportFailure::Refused(SupportRefusal::Forbidden)) => return Err(auth.problem(ProblemCode::Forbidden)),
        Err(SupportFailure::Refused(SupportRefusal::NotFound)) => return Err(auth.problem(ProblemCode::NotFound)),
        Err(SupportFailure::Refused(SupportRefusal::Field(_, key) | SupportRefusal::State(key))) => tr.t(key),
        Err(SupportFailure::Db(e)) => return Err(auth.internal(e)),
    };
    let shown = Shown { problem: Some(text), ..Shown::default() };
    page_response(&req, &auth, &shown, StatusCode::UNPROCESSABLE_ENTITY).await
}
