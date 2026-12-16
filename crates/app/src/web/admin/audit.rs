//! The audit trail page (feature 001 T073; FR-020; web-routes.md "School administration").
//!
//! `GET /s/{slug}/{role}/admin/audit` lists what happened in the school, newest first: who did it,
//! when, to whom, why and what changed. It filters by person (the one who did it or the one it was
//! done to), by action and by date, and pages with a cursor. Director, or administrator with
//! `manage_roles`; the same rows reach the Android app through `crate::api::admin::audit`. The
//! trail is only read here: nothing on this page can change it (the table is append-only).

use std::collections::HashMap;

use arabic::digits::localise_digits;
use askama::Template;
use axum::extract::Query;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::audit_trail::{AuditQuery, AuditRow, KNOWN_ACTIONS, list};
use db::persons::{PeopleQuery, list_people};
use domain::{Action, Role};
use i18n::{Args, Translator};
use serde_json::Value;
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::forms::url_encode;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::memberships::parse_day;
use crate::page::{Shell, display_name, layout_for_actor, may, translator_for_actor};
use crate::school_host::school_path;
use crate::ui::{Cell, Column, HeaderAction, TableRow};
use crate::ui_forms::{Choice, DateCfg};
use crate::web::admin::people::date_cfg;
use crate::web::{no_store, render};

const PAGE_SIZE: i64 = 30;

pub fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/admin/audit", get(page))
}

#[derive(Template)]
#[template(path = "admin/audit.html")]
#[allow(dead_code)]
struct AuditPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    action_path: String,
    clear_href: String,
    person_label: String,
    people: Vec<Choice>,
    person: String,
    action_label: String,
    actions: Vec<Choice>,
    action: String,
    from_label: String,
    from: String,
    from_error: String,
    to_label: String,
    to: String,
    to_error: String,
    date_cfg: DateCfg,
    filter_label: String,
    clear_label: String,
    caption: String,
    columns: Vec<Column>,
    rows: Vec<TableRow>,
    empty_text: String,
    next_href: Option<String>,
    next_label: String,
}

/// The label of an action: `membership.ended` is `audit-action-membership-ended`; an action the
/// catalog does not know (a later feature's) is shown as written.
pub(crate) fn action_text(tr: Translator, action: &str) -> String {
    let key = format!("audit-action-{}", action.replace(['.', '_'], "-"));
    let text = tr.t(&key);
    if text == key {
        action.to_string()
    } else {
        text
    }
}

fn actor_text(tr: Translator, row: &AuditRow) -> String {
    match row.actor_kind.as_str() {
        "operator" => tr.t("audit-actor-operator"),
        "system" => tr.t("audit-actor-system"),
        _ => {
            let name = display_name(
                row.actor_name_ar.as_deref(),
                row.actor_name_latin.as_deref(),
            );
            if name.is_empty() {
                tr.t("audit-actor-unknown")
            } else {
                name
            }
        }
    }
}

/// A changed value as a person reads it: a role by its name, a status by its word, a date in the
/// school's digits, anything else as written.
fn value_text(tr: Translator, field: &str, value: &Value) -> String {
    match value {
        Value::Null => tr.t("status-none"),
        Value::String(s) => match field {
            "role" => Role::parse(s).map_or_else(|| s.clone(), |r| tr.t(r.message_key())),
            "status" => {
                let key = format!("status-{s}");
                let text = tr.t(&key);
                if text == key { s.clone() } else { text }
            }
            _ => localise_digits(s, tr.digits),
        },
        Value::Number(n) => localise_digits(&n.to_string(), tr.digits),
        Value::Bool(b) => tr.t(if *b {
            "audit-value-yes"
        } else {
            "audit-value-no"
        }),
        other => other.to_string(),
    }
}

/// One line per changed field: "field: from X to Y", or "field: Y" when it appears or disappears.
pub(crate) fn change_lines(tr: Translator, changes: &Value) -> Vec<String> {
    let Some(map) = changes.as_object() else {
        return Vec::new();
    };
    map.iter()
        .map(|(field, pair)| {
            let (old, new) = match pair.as_array().map(Vec::as_slice) {
                Some([old, new]) => (old, new),
                _ => return format!("{field}: {pair}"),
            };
            let key = format!("audit-field-{}", field.replace(['.', '_'], "-"));
            let label = tr.t(&key);
            let label = if label == key { field.clone() } else { label };
            // A value that appears or disappears is one fact ("role: teacher"), not a change from
            // something to nothing.
            let (key, from, to) = match (old.is_null(), new.is_null()) {
                (true, _) => (
                    "audit-change-set",
                    String::new(),
                    value_text(tr, field, new),
                ),
                (false, true) => (
                    "audit-change-set",
                    String::new(),
                    value_text(tr, field, old),
                ),
                (false, false) => (
                    "audit-change-from-to",
                    value_text(tr, field, old),
                    value_text(tr, field, new),
                ),
            };
            tr.t_args(
                key,
                &Args::new()
                    .str("name", label)
                    .str("from", from)
                    .str("to", to),
            )
        })
        .collect()
}

fn row_view(tr: Translator, row: &AuditRow) -> TableRow {
    let empty = tr.t("ui-empty-cell");
    let non_empty = |s: String| {
        if s.trim().is_empty() {
            empty.clone()
        } else {
            s
        }
    };
    let subject = display_name(
        row.subject_name_ar.as_deref(),
        row.subject_name_latin.as_deref(),
    );
    let mut details = Vec::new();
    if !subject.is_empty() {
        details.push(subject);
    }
    details.extend(change_lines(tr, &row.changes));
    TableRow {
        cells: vec![
            Cell::plain(action_text(tr, &row.action)),
            Cell::ltr_text(localise_digits(
                &row.occurred_local.format("%Y-%m-%d %H:%M").to_string(),
                tr.digits,
            )),
            Cell::plain(actor_text(tr, row)),
            Cell::plain(non_empty(details.join(" · "))),
            Cell::plain(non_empty(row.reason.clone().unwrap_or_default())),
        ],
        ..TableRow::default()
    }
}

async fn page(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ViewAudit) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let actor = req.actor.clone();
    let tr = translator_for_actor(&actor);

    let person_id = query.get("person_id").and_then(|p| Uuid::parse_str(p).ok());
    let action = query
        .get("action")
        .map(|a| a.trim().to_string())
        .filter(|a| !a.is_empty());
    let from_text = query
        .get("from")
        .map(|d| d.trim().to_string())
        .unwrap_or_default();
    let to_text = query
        .get("to")
        .map(|d| d.trim().to_string())
        .unwrap_or_default();
    let (from, from_error) = match parse_day(&from_text) {
        Ok(day) => (day, String::new()),
        Err(_) => (None, tr.t("validation-date-invalid")),
    };
    let (to, to_error) = match parse_day(&to_text) {
        Ok(day) => (day, String::new()),
        Err(_) => (None, tr.t("validation-date-invalid")),
    };
    let offset = query
        .get("cursor")
        .and_then(|c| c.parse::<i64>().ok())
        .unwrap_or(0)
        .max(0);

    let mut events = list(
        &req.tx,
        &actor.school.timezone,
        &AuditQuery {
            person_id,
            action: action.clone(),
            from,
            to,
            limit: PAGE_SIZE + 1,
            offset,
        },
    )
    .await
    .map_err(|e| auth.internal(e))?;
    let has_more = events.len() as i64 > PAGE_SIZE;
    events.truncate(PAGE_SIZE as usize);
    let people = list_people(
        &req.tx,
        &PeopleQuery {
            limit: 500,
            ..PeopleQuery::default()
        },
    )
    .await
    .map_err(|e| auth.internal(e))?;
    let memberships = db::context::my_memberships(&req.tx, &auth.token.hash())
        .await
        .map_err(|e| auth.internal(e))?;
    req.commit().await.map_err(|e| auth.internal(e))?;

    let base = school_path(
        &actor.school.slug,
        format_args!("/{}/admin/audit", actor.role.as_str()),
    );
    let mut filters = Vec::new();
    if let Some(p) = person_id {
        filters.push(format!("person_id={p}"));
    }
    if let Some(a) = &action {
        filters.push(format!("action={}", url_encode(a)));
    }
    if !from_text.is_empty() {
        filters.push(format!("from={}", url_encode(&from_text)));
    }
    if !to_text.is_empty() {
        filters.push(format!("to={}", url_encode(&to_text)));
    }
    let next_href = has_more.then(|| {
        let mut parts = filters.clone();
        parts.push(format!("cursor={}", offset + PAGE_SIZE));
        format!("{base}?{}", parts.join("&"))
    });

    let mut person_options = vec![Choice::new("", tr.t("audit-person-any"))];
    person_options.extend(people.iter().map(|p| {
        Choice::new(
            p.person_id.to_string(),
            display_name(p.name_ar.as_deref(), p.name_latin.as_deref()),
        )
    }));
    let mut action_options = vec![Choice::new("", tr.t("audit-action-any"))];
    action_options.extend(
        KNOWN_ACTIONS
            .iter()
            .map(|a| Choice::new(*a, action_text(tr, a))),
    );

    let column = |key: &str| Column {
        label: tr.t(key),
        ..Column::default()
    };
    let page = AuditPage {
        layout: layout_for_actor(&actor, tr, tr.t("audit-title")),
        shell: Shell::new(&actor, tr, &memberships, auth.school_host.as_ref()).at(&school_path(
            &actor.school.slug,
            format_args!("/{}/admin/audit", actor.role.as_str()),
        )),
        title: tr.t("audit-title"),
        no_actions: vec![HeaderAction {
            icon: "users".into(),
            label: tr.t("admin-nav-people"),
            href: school_path(
                &actor.school.slug,
                format_args!("/{}/admin/people", actor.role.as_str()),
            ),
        }],
        action_path: base.clone(),
        clear_href: base,
        person_label: tr.t("audit-filter-person"),
        people: person_options,
        person: person_id.map(|p| p.to_string()).unwrap_or_default(),
        action_label: tr.t("audit-filter-action"),
        actions: action_options,
        action: action.unwrap_or_default(),
        from_label: tr.t("audit-filter-from"),
        from: from_text,
        from_error,
        to_label: tr.t("audit-filter-to"),
        to: to_text,
        to_error,
        date_cfg: date_cfg(&actor, tr),
        filter_label: tr.t("audit-filter-submit"),
        clear_label: tr.t("audit-filter-clear"),
        caption: tr.t("audit-title"),
        columns: vec![
            column("audit-col-action"),
            column("audit-col-when"),
            column("audit-col-who"),
            column("audit-col-details"),
            column("audit-col-reason"),
        ],
        rows: events.iter().map(|e| row_view(tr, e)).collect(),
        empty_text: tr.t("audit-empty"),
        next_href,
        next_label: tr.t("action-continue"),
        tr,
    };
    Ok(no_store(render(
        StatusCode::OK,
        &page,
        &axum::http::HeaderMap::new(),
    )?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use arabic::DigitSystem;
    use i18n::Lang;
    use serde_json::json;

    #[test]
    fn actions_and_changes_read_in_words() {
        let tr = Translator::new(Lang::Ar, DigitSystem::Latn);
        assert_eq!(
            action_text(tr, "membership.ended"),
            tr.t("audit-action-membership-ended")
        );
        assert_eq!(
            action_text(tr, "future.thing"),
            "future.thing",
            "an unknown action is shown as written"
        );
        let lines = change_lines(
            tr,
            &json!({"status": ["active", "ended"], "role": ["teacher", null]}),
        );
        assert_eq!(lines.len(), 2);
        assert!(
            lines
                .iter()
                .any(|l| l.contains(&tr.t("status-ended")) && l.contains(&tr.t("status-active"))),
            "{lines:?}"
        );
        assert!(
            lines.iter().any(|l| l.contains(&tr.t("role-teacher"))),
            "{lines:?}"
        );
    }
}
