//! Sensitive permission grants, web (feature 001 T076, T077; US6; FR-017, FR-020; web-routes.md
//! "School administration"; components #8 select, #9 date, #31 list, #33 banner, #35 dialog).
//!
//! - `GET …/admin/grants`: the school's grants (tuition, salary visibility, contact numbers, cover
//!   announcements, managing roles): who holds what, why, since when and until when, with a form to
//!   grant and a dialog to revoke. Director, or administrator with `manage_roles`.
//! - `POST …/admin/grants`: grants a permission with a reason (required) and an optional end.
//! - `POST …/admin/grants/{id}/revoke`: revokes one in force, with a reason (required, kept apart from
//!   the reason it was granted for).
//!
//! Every grant and revocation writes its audit event in the same transaction and takes effect on the
//! holder's next request. The rules, and the cover-desk exception, live in [`crate::grants`]; the
//! Android app reaches the same functions through `crate::api::admin::grants`.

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
use db::grants::{GrantRow, GrantState};
use db::persons::{PeopleQuery, list_people};
use domain::{Action, Permission};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::grants::{GrantFailure, GrantInput, GrantRefusal, create_grant, is_last_manager, reason_text, revoke_grant};
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::memberships::parse_day;
use crate::page::{Shell, display_name, layout_for_actor, may, translator_for_actor};
use crate::data_view::{Action as RowAction, DataView, ListDef, ListState, Row, RowActions};
use crate::render::SchoolFormat;
use crate::services::Services;
use crate::ui::{Cell, HeaderAction};
use crate::web::listing;
use crate::ui_forms::{Choice, DateCfg};
use crate::web::admin::people::date_cfg;
use crate::web::{no_store, render, see_other};

const LIST_LIMIT: i64 = 100;

pub fn routes() -> Router<Config> {
    let base = "/s/{slug}/{role}/admin/grants";
    Router::new()
        .route(base, get(list).post(add))
        .route(&format!("{base}/{{grant_id}}/revoke"), post(revoke))
        .route(&format!("{base}/print"), post(print))
}

const DEF: ListDef<'static> = ListDef { views: &[], filters: &[], sorts: &["default", "name", "date"], aliases: &[] };

/// What a row's ⋯ opens: the facts that have no column, and the revocation of one in force.
pub struct GrantView {
    pub detail_id: String,
    pub title: String,
    pub details: Vec<String>,
    /// `(dialog id, post address)`.
    pub revoke: Option<(String, String)>,
}

#[derive(Default, Clone)]
pub struct GrantErrors {
    pub membership_id: String,
    pub permission: String,
    pub reason: String,
    pub ends_on: String,
}

#[derive(Default, Clone)]
struct FormValues {
    membership_id: String,
    permission: String,
    reason: String,
    ends_on: String,
    errors: GrantErrors,
}

pub struct GrantForm {
    pub holders: Vec<Choice>,
    pub permissions: Vec<Choice>,
    pub membership_id: String,
    pub permission: String,
    pub reason: String,
    pub ends_on: String,
    pub errors: GrantErrors,
}

#[derive(Template)]
#[template(path = "admin/grants.html")]
#[allow(dead_code)]
struct GrantsPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    notice: Option<String>,
    problem: Option<String>,
    close_label: String,
    intro: String,
    grants: Vec<GrantView>,
    list: DataView,
    form_title: String,
    form_action: String,
    holder_label: String,
    permission_label: String,
    reason_label: String,
    ends_label: String,
    ends_help: String,
    submit_label: String,
    date_cfg: DateCfg,
    form: GrantForm,
}

#[derive(Default)]
struct Shown {
    notice: Option<&'static str>,
    problem: Option<String>,
    form: FormValues,
}

fn notice_key(value: &str) -> Option<&'static str> {
    match value {
        "grant-created" => Some("grant-created"),
        "grant-revoked" => Some("grant-revoked"),
        _ => None,
    }
}

fn grants_path(actor: &Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}/admin/grants", actor.role.as_str()))
}

/// The grants as one data view (046): those of the state or of the selection, with what their sheets
/// hold.
async fn grant_list(req: &Request<'_>, auth: &Auth, state: &ListState, ids: Option<&[Uuid]>) -> Result<(DataView, Vec<GrantView>), Problem> {
    let actor = &req.actor;
    let tr = translator_for_actor(actor);
    let fmt = SchoolFormat::new(&actor.school, tr);
    let mut rows = db::grants::list(&req.tx, &actor.school.timezone, LIST_LIMIT).await.map_err(|e| auth.internal(e))?;
    rows.retain(|g| listing::chosen(ids, g.grant_id));
    let holder = |g: &GrantRow| display_name(g.holder_name_ar.as_deref(), g.holder_name_latin.as_deref());
    match state.sort.as_str() {
        "name" => rows.sort_by_key(|g| arabic::normalise(&holder(g))),
        "date" => rows.sort_by_key(|g| g.granted_local),
        _ => {}
    }
    if state.desc {
        rows.reverse();
    }
    let path = grants_path(actor);
    let mut list = listing::empty_list(tr, "grants", tr.t("grants-title"), path.clone(), state, tr.t("grants-empty"));
    let mut status = listing::column(tr, "status", "ui-col-status", 14);
    status.trail = true;
    list.columns = vec![
        listing::sortable(listing::column(tr, "name", "grant-holder-label", 20), state, &path),
        listing::column(tr, "permission", "grant-permission-label", 26),
        crate::data_view::DvColumn { optional: true, ..listing::column(tr, "reason", "grant-reason-label", 20) },
        listing::sortable(listing::column(tr, "date", "grant-col-granted", 16), state, &path),
        status,
    ];
    let mut sheets = Vec::new();
    for g in &rows {
        let name = holder(g);
        let permission = tr.t(g.permission.message_key());
        let reason = reason_text(tr, &g.reason);
        let granted = fmt.date(g.granted_local.date());
        let (chip, state_key) = match g.state {
            GrantState::Active => ("present", "grant-state-active"),
            GrantState::Expired => ("late", "grant-state-expired"),
            GrantState::Revoked => ("absent", "grant-state-revoked"),
        };
        let mut details = vec![permission.clone(), tr.t(g.holder_role.message_key()), tr.t_args("grant-detail-reason", &Args::new().str("reason", reason.clone()))];
        if g.group_id.is_some() {
            details.push(tr.t("grant-scoped"));
        }
        let by = display_name(g.granted_by_name_ar.as_deref(), g.granted_by_name_latin.as_deref());
        details.push(if by.is_empty() {
            tr.t_args("grant-detail-by-default", &Args::new().str("date", granted.clone()))
        } else {
            tr.t_args("grant-detail-by", &Args::new().str("name", by).str("date", granted.clone()))
        });
        if let Some(ends) = g.ends_local {
            details.push(tr.t_args("grant-detail-ends", &Args::new().str("date", local_text(ends, tr))));
        }
        if let (Some(at), Some(why)) = (g.revoked_local, g.revoked_reason.as_ref()) {
            details.push(tr.t_args("grant-detail-revoked", &Args::new().str("date", fmt.date(at.date())).str("reason", why.clone())));
        }
        let detail_id = format!("grant-{}", g.grant_id);
        let revoke = (g.state == GrantState::Active && may(actor, Action::ManageGrants))
            .then(|| (format!("revoke-grant-{}", g.grant_id), format!("{path}/{}/revoke", g.grant_id)));
        let mut items = vec![RowAction::link("file-text", tr.t("grant-details"), format!("#{detail_id}"))];
        if let Some((dialog, _)) = &revoke {
            items.push(RowAction { danger: true, ..RowAction::link("circle-minus", tr.t("grant-revoke"), format!("#{dialog}")) });
        }
        list.rows.push(Row {
            id: g.grant_id.to_string(),
            name: name.clone(),
            href: format!("#{detail_id}"),
            second: permission.clone(),
            cells: vec![Cell::plain(name.clone()), Cell::plain(permission.clone()), Cell::plain(reason), Cell::plain(granted), Cell::chip(chip, tr.t(state_key))],
            actions: RowActions { button: None, items },
            testid: "grant".into(),
            data_state: chip.into(),
            ..Row::default()
        });
        sheets.push(GrantView { detail_id, title: name, details, revoke });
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

/// The grants on paper; the API's print calls it too.
pub(crate) async fn document(req: Request<'_>, auth: &Auth, services: &Services, form: &Form) -> Result<Response, Problem> {
    if !may(&req.actor, Action::ManageGrants) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let state = ListState::parse(DEF, form.pairs().filter(|(k, _)| *k != "cursor"));
    let ids = listing::selection(form);
    let (list, _) = grant_list(&req, auth, &state, ids.as_deref()).await?;
    let fmt = SchoolFormat::new(&req.actor.school, translator_for_actor(&req.actor));
    let table = listing::printed(&list, &state, &fmt, "grants", "grants-title", Vec::new(), ids.is_some());
    listing::print(req, auth, services, form, table).await
}

/// A moment on the school's clock, as `2026-12-01 14:30` in the school's digits.
fn local_text(at: NaiveDateTime, tr: Translator) -> String {
    localise_digits(&at.format("%Y-%m-%d %H:%M").to_string(), tr.digits)
}

async fn build(req: &Request<'_>, auth: &Auth, shown: &Shown, state: &ListState) -> Result<GrantsPage, Problem> {
    let actor = &req.actor;
    let tr = translator_for_actor(actor);
    let (list, grants) = grant_list(req, auth, state, None).await?;
    let list = listing::paged(list, state, &SchoolFormat::new(&actor.school, tr));
    let people = list_people(&req.tx, &PeopleQuery { limit: 500, ..PeopleQuery::default() })
        .await
        .map_err(|e| auth.internal(e))?;
    let memberships = db::context::my_memberships(&req.tx, &auth.token.hash())
        .await
        .map_err(|e| auth.internal(e))?;

    // 057 FR-016: once a holder is chosen, only what means something for their role is offered.
    let holder_role = people.iter().flat_map(|p| &p.memberships).find(|m| m.membership_id.to_string() == shown.form.membership_id).map(|m| m.role);
    let mut holders = vec![Choice::new("", tr.t("action-choose"))];
    for p in &people {
        let name = display_name(p.name_ar.as_deref(), p.name_latin.as_deref());
        for m in p.memberships.iter().filter(|m| m.status != "ended") {
            holders.push(Choice::new(m.membership_id.to_string(), format!("{name} · {}", tr.t(m.role.message_key()))));
        }
    }
    let mut permissions = vec![Choice::new("", tr.t("action-choose"))];
    permissions.extend(Permission::ALL.iter().filter(|p| holder_role.is_none_or(|role| p.applies_to(role))).map(|p| {
        let choice = Choice::new(p.as_str(), tr.t(p.message_key()));
        match p {
            Permission::SalaryVisibility => choice.hint(tr.t("permission-salary-visibility-hint")),
            Permission::ContactVisibility => choice.hint(tr.t("permission-contact-visibility-hint")),
            _ => choice,
        }
    }));

    Ok(GrantsPage {
        layout: layout_for_actor(actor, tr, tr.t("grants-title")),
        shell: Shell::new(actor, tr, &memberships, auth.school_host.as_ref()).at(&auth.path),
        title: tr.t("grants-title"),
        no_actions: vec![HeaderAction { href: "#new-grant".into(), icon: "plus".into(), label: tr.t("grant-add") }],
        notice: shown.notice.map(|k| tr.t(k)),
        problem: shown.problem.clone(),
        close_label: tr.t("action-close"),
        intro: tr.t("grants-intro"),
        grants,
        list,
        form_title: tr.t("grant-add"),
        form_action: grants_path(actor),
        holder_label: tr.t("grant-holder-label"),
        permission_label: tr.t("grant-permission-label"),
        reason_label: tr.t("grant-reason-label"),
        ends_label: tr.t("grant-ends-label"),
        ends_help: tr.t("grant-ends-help"),
        submit_label: tr.t("grant-submit"),
        date_cfg: date_cfg(actor, tr),
        form: GrantForm {
            holders,
            permissions,
            membership_id: shown.form.membership_id.clone(),
            permission: shown.form.permission.clone(),
            reason: shown.form.reason.clone(),
            ends_on: shown.form.ends_on.clone(),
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
    if !may(&req.actor, Action::ManageGrants) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let mut shown = Shown { notice: query.get("notice").and_then(|n| notice_key(n)), ..Shown::default() };
    shown.form.membership_id = query.get("membership_id").cloned().unwrap_or_default();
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
    let tr = translator_for_actor(&req.actor);
    let form = Form::parse(&body);
    let mut values = FormValues {
        membership_id: form.text("membership_id"),
        permission: form.text("permission"),
        reason: form.text("reason"),
        ends_on: form.text("ends_on"),
        errors: GrantErrors::default(),
    };
    let membership_id = Uuid::parse_str(&values.membership_id).ok();
    let permission = Permission::parse(&values.permission);
    let ends_on = parse_day(&values.ends_on);
    if membership_id.is_none() {
        values.errors.membership_id = tr.t("validation-required");
    }
    if permission.is_none() {
        values.errors.permission = tr.t("validation-required");
    }
    if ends_on.is_err() {
        values.errors.ends_on = tr.t("validation-date-invalid");
    }
    let (Some(membership_id), Some(permission), Ok(ends_on)) = (membership_id, permission, ends_on) else {
        return invalid(&req, &auth, values).await;
    };
    let ends_at = match ends_on {
        Some(day) => Some(
            db::grants::day_start(&req.tx, day, &req.actor.school.timezone)
                .await
                .map_err(|e| auth.internal(e))?,
        ),
        None => None,
    };
    let input = GrantInput { membership_id, permission, group_id: None, ends_at, reason: values.reason.clone() };
    match create_grant(&req, &input, (config.now_ms)()).await {
        Ok(_) => {
            let actor = req.actor.clone();
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!("{}?notice=grant-created", grants_path(&actor))))
        }
        Err(GrantFailure::Refused(GrantRefusal::Forbidden)) => Err(auth.problem(ProblemCode::Forbidden)),
        Err(GrantFailure::Refused(GrantRefusal::Field(field, key))) => {
            let text = tr.t(key);
            match field {
                "membership_id" => values.errors.membership_id = text,
                "permission" => values.errors.permission = text,
                "ends_at" => values.errors.ends_on = text,
                _ => values.errors.reason = text,
            }
            invalid(&req, &auth, values).await
        }
        Err(GrantFailure::Refused(_)) => Err(auth.problem(ProblemCode::NotFound)),
        Err(GrantFailure::Db(e)) => Err(auth.internal(e)),
    }
}

/// The page again with the field messages (422). Someone who may create a grant only through the
/// cover-desk exception cannot read the grants, so they get the plain refusal instead of the page.
async fn invalid(req: &Request<'_>, auth: &Auth, values: FormValues) -> Result<Response, Problem> {
    if !may(&req.actor, Action::ManageGrants) {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
    page_response(req, auth, &Shown { form: values, ..Shown::default() }, StatusCode::UNPROCESSABLE_ENTITY).await
}

async fn revoke(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ManageGrants) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = translator_for_actor(&req.actor);
    let grant_id = params
        .get("grant_id")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let reason = Form::parse(&body).text("reason");
    let problem = match revoke_grant(&req, grant_id, &reason).await {
        Ok(_) => {
            let actor = req.actor.clone();
            return match req.commit().await {
                Ok(()) => Ok(see_other(&format!("{}?notice=grant-revoked", grants_path(&actor)))),
                // Two requests raced past the pre-check; the database guard refused this one.
                Err(e) if is_last_manager(&e) => {
                    let again = auth.begin(&mut conn).await?;
                    let shown = Shown { problem: Some(tr.t("problem-last-manager")), ..Shown::default() };
                    page_response(&again, &auth, &shown, StatusCode::CONFLICT).await
                }
                Err(e) => Err(auth.internal(e)),
            };
        }
        Err(GrantFailure::Refused(GrantRefusal::Forbidden)) => return Err(auth.problem(ProblemCode::Forbidden)),
        Err(GrantFailure::Refused(GrantRefusal::NotFound)) => return Err(auth.problem(ProblemCode::NotFound)),
        Err(GrantFailure::Refused(GrantRefusal::LastManager)) => (StatusCode::CONFLICT, tr.t("problem-last-manager")),
        Err(GrantFailure::Refused(GrantRefusal::Field(_, key) | GrantRefusal::State(key))) => {
            (StatusCode::UNPROCESSABLE_ENTITY, tr.t(key))
        }
        Err(GrantFailure::Db(e)) => return Err(auth.internal(e)),
    };
    let shown = Shown { problem: Some(problem.1), ..Shown::default() };
    page_response(&req, &auth, &shown, problem.0).await
}
