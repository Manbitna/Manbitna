//! The tuition tab of the school settings (006 T018; FR-004): the approval limit, director only
//! (`ManageTuitionSettings`), typed in the major unit and audited as `tuition.settings.updated`, and the
//! legal identifiers printed on every new receipt (006 receipts milestone, research R19).

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::Query;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::context::Request;
use db::tuition::receipts::{self, LegalIdentifier};
use db::tuition::{reads, writes};
use domain::Action;
use i18n::Translator;

use super::{Money, guard};
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem};
use crate::layout::Layout;
use crate::page::{Shell, layout_for_actor, translator_for_actor};
use crate::school_host::school_path;
use crate::tuition::{self, FieldErrors};
use crate::ui::{HeaderAction, Tab};
use crate::web::admin::settings::admin_tabs;
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    Router::new()
        .route(
            "/s/{slug}/{role}/admin/settings/tuition",
            get(show).post(save),
        )
        .route(
            "/s/{slug}/{role}/admin/settings/tuition/legal",
            post(save_legal),
        )
}

#[derive(Template)]
#[template(path = "finance/settings.html")]
#[allow(dead_code)]
struct SettingsPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    tabs_label: String,
    tabs: Vec<Tab>,
    notice: Option<String>,
    problem: Option<String>,
    close_label: String,
    action: String,
    limit: String,
    error: String,
    legal_action: String,
    legal: Vec<LegalRow>,
    legal_error: String,
}

/// One row of the legal identifiers form: the field names and what they hold.
struct LegalRow {
    label_name: String,
    label: String,
    value_name: String,
    value: String,
}

/// A receipt carries at most this many identifiers (the database enforces the same).
const LEGAL_ROWS: usize = 5;

async fn respond(
    req: &Request<'_>,
    auth: &Auth,
    notice: bool,
    value: Option<String>,
    typed_legal: Option<Vec<LegalIdentifier>>,
    errors: FieldErrors,
    status: StatusCode,
) -> Result<Response, Problem> {
    let actor = &req.actor;
    let tr = translator_for_actor(actor);
    let memberships = db::context::my_memberships(&req.tx, &auth.token.hash())
        .await
        .map_err(|e| auth.internal(e))?;
    let current = reads::approval_limit(&req.tx)
        .await
        .map_err(|e| auth.internal(e))?;
    let mut items = match typed_legal {
        Some(items) => items,
        None => receipts::legal_identifiers(&req.tx)
            .await
            .map_err(|e| auth.internal(e))?,
    };
    items.resize(
        LEGAL_ROWS,
        LegalIdentifier {
            label: String::new(),
            value: String::new(),
        },
    );
    let legal = items
        .into_iter()
        .enumerate()
        .map(|(i, e)| LegalRow {
            label_name: format!("legal_label_{i}"),
            label: e.label,
            value_name: format!("legal_value_{i}"),
            value: e.value,
        })
        .collect();
    let page = SettingsPage {
        layout: layout_for_actor(actor, tr, tr.t("tuition-settings-title")),
        shell: Shell::new(actor, tr, &memberships, auth.school_host.as_ref()).at(&auth.path),
        title: tr.t("tuition-settings-title"),
        no_actions: Vec::new(),
        tabs_label: tr.t("admin-title"),
        tabs: admin_tabs(actor, tr, "tuition"),
        notice: notice.then(|| tr.t("settings-saved")),
        problem: (!errors.is_empty()).then(|| tr.t("problem-validation-failed")),
        close_label: tr.t("action-close"),
        action: school_path(
            &actor.school.slug,
            format_args!("/{}/admin/settings/tuition", actor.role.as_str()),
        ),
        limit: value.unwrap_or_else(|| Money::of(actor, tr).input(current)),
        error: errors.0.get("limit").map(|k| tr.t(k)).unwrap_or_default(),
        legal_action: school_path(
            &actor.school.slug,
            format_args!("/{}/admin/settings/tuition/legal", actor.role.as_str()),
        ),
        legal,
        legal_error: errors.0.get("legal").map(|k| tr.t(k)).unwrap_or_default(),
        tr,
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn show(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::ManageTuitionSettings)?;
    respond(
        &req,
        &auth,
        q.contains_key("saved"),
        None,
        None,
        FieldErrors::default(),
        StatusCode::OK,
    )
    .await
}

async fn save(auth: Auth, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::ManageTuitionSettings)?;
    let typed = Form::parse(&body).text("limit");
    let minor = Money::of(&req.actor, translator_for_actor(&req.actor)).minor_units;
    let mut errors = FieldErrors::default();
    // Zero is allowed: then every adjustment needs the director.
    let limit = match typed.trim() {
        "0" => Some(0),
        t => tuition::amount(t, minor, "limit", &mut errors),
    };
    let Some(limit) = limit else {
        return respond(
            &req,
            &auth,
            false,
            Some(typed),
            None,
            errors,
            StatusCode::UNPROCESSABLE_ENTITY,
        )
        .await;
    };
    writes::set_approval_limit(&req, limit)
        .await
        .map_err(|e| auth.problem(tuition::problem(&e)))?;
    let to = school_path(
        &req.actor.school.slug,
        format_args!("/{}/admin/settings/tuition?saved", req.actor.role.as_str()),
    );
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}

/// The identifiers the form holds: a row with neither field is empty, one with only a label or only
/// a value is refused.
fn legal_from(form: &Form) -> Result<Vec<LegalIdentifier>, Vec<LegalIdentifier>> {
    let mut items = Vec::new();
    let mut ok = true;
    for i in 0..LEGAL_ROWS {
        let (label, value) = (
            form.text(&format!("legal_label_{i}")),
            form.text(&format!("legal_value_{i}")),
        );
        let (label, value) = (label.trim().to_string(), value.trim().to_string());
        if label.is_empty() && value.is_empty() {
            continue;
        }
        ok &= !label.is_empty()
            && !value.is_empty()
            && label.chars().count() <= 60
            && value.chars().count() <= 120;
        items.push(LegalIdentifier { label, value });
    }
    if ok { Ok(items) } else { Err(items) }
}

async fn save_legal(
    auth: Auth,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::ManageTuitionSettings)?;
    let items = match legal_from(&Form::parse(&body)) {
        Ok(items) => items,
        Err(typed) => {
            let mut errors = FieldErrors::default();
            errors.0.insert("legal", "tuition-legal-error");
            return respond(
                &req,
                &auth,
                false,
                None,
                Some(typed),
                errors,
                StatusCode::UNPROCESSABLE_ENTITY,
            )
            .await;
        }
    };
    receipts::set_legal_identifiers(&req, &items)
        .await
        .map_err(|e| auth.problem(tuition::problem(&e)))?;
    let to = school_path(
        &req.actor.school.slug,
        format_args!("/{}/admin/settings/tuition?saved", req.actor.role.as_str()),
    );
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}
