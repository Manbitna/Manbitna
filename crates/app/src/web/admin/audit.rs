//! The audit trail page (feature 001 T073; FR-020; web-routes.md "School administration").
//!
//! `GET /s/{slug}/{role}/admin/audit` lists what happened in the school, newest first: who did it,
//! when, to whom, why and what changed. It filters by person (the one who did it or the one it was
//! done to), by action and by date, and pages with a cursor. Director, or administrator with
//! `manage_roles`; the same rows reach the Android app through `crate::api::admin::audit`. The
//! trail is only read here: nothing on this page can change it (the table is append-only).

use arabic::digits::localise_digits;
use askama::Template;
use axum::body::Bytes;
use axum::extract::Query;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::audit_trail::{AuditQuery, AuditRow, KNOWN_ACTIONS, count, list};
use db::context::Request;
use db::persons::{PeopleQuery, list_people};
use domain::{Action, Role};
use i18n::{Args, Translator};
use serde_json::Value;
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::data_view::{DataView, Filter, ListDef, ListState, Row};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::memberships::parse_day;
use crate::page::{Shell, display_name, may, translator_for_actor};
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::services::Services;
use crate::ui::{Cell, HeaderAction};
use crate::web::{listing, no_store, render};

pub fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/admin/audit", get(page)).route("/s/{slug}/{role}/admin/audit/print", post(print))
}

const LIST: ListDef<'static> = ListDef { views: &[], filters: &["person_id", "action", "from", "to"], aliases: &[] };

#[derive(Template)]
#[template(path = "admin/audit.html")]
struct AuditPage {
    layout: Layout,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    list: DataView,
}

/// The label of an action: `membership.ended` is `audit-action-membership-ended`; an action the
/// catalog does not know (a later feature's) is shown as written.
pub(crate) fn action_text(tr: Translator, action: &str) -> String {
    let key = format!("audit-action-{}", action.replace(['.', '_'], "-"));
    let text = tr.t(&key);
    if text == key { action.to_string() } else { text }
}

fn actor_text(tr: Translator, row: &AuditRow) -> String {
    let name = display_name(row.actor_name_ar.as_deref(), row.actor_name_latin.as_deref());
    match row.actor_kind.as_str() {
        "operator" if row.acted_as_member => tr.t_args("audit-actor-operator-as", &i18n::Args::new().str("name", name)),
        "operator" => tr.t("audit-actor-operator"),
        "system" => tr.t("audit-actor-system"),
        _ => {
            if name.is_empty() { tr.t("audit-actor-unknown") } else { name }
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
        Value::Bool(b) => tr.t(if *b { "audit-value-yes" } else { "audit-value-no" }),
        other => other.to_string(),
    }
}

/// One line per changed field: "field: from X to Y", or "field: Y" when it appears or disappears.
pub(crate) fn change_lines(tr: Translator, changes: &Value) -> Vec<String> {
    let Some(map) = changes.as_object() else { return Vec::new() };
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
                (true, _) => ("audit-change-set", String::new(), value_text(tr, field, new)),
                (false, true) => ("audit-change-set", String::new(), value_text(tr, field, old)),
                (false, false) => ("audit-change-from-to", value_text(tr, field, old), value_text(tr, field, new)),
            };
            tr.t_args(key, &Args::new().str("name", label).str("from", from).str("to", to))
        })
        .collect()
}

fn row_view(tr: Translator, row: &AuditRow) -> Row {
    let subject = display_name(row.subject_name_ar.as_deref(), row.subject_name_latin.as_deref());
    let details = std::iter::once(subject).filter(|s| !s.is_empty()).chain(change_lines(tr, &row.changes)).collect::<Vec<_>>().join(" · ");
    let when = localise_digits(&row.occurred_local.format("%Y-%m-%d %H:%M").to_string(), tr.digits);
    let who = actor_text(tr, row);
    let name = action_text(tr, &row.action);
    Row {
        id: row.id.to_string(),
        name: name.clone(),
        second: format!("\u{2066}{when}\u{2069} · {who}"),
        cells: vec![Cell::plain(name), Cell::ltr_text(when), Cell::plain(who), Cell::plain(listing::dash(details)), Cell::plain(listing::dash(row.reason.clone().unwrap_or_default()))],
        ..Row::default()
    }
}

/// The query of a list state; a filter that cannot be read is left out.
fn query_of(state: &ListState, limit: i64, ids: Option<Vec<Uuid>>) -> AuditQuery {
    let day = |name| parse_day(state.filter(name)).ok().flatten();
    AuditQuery {
        person_id: Uuid::parse_str(state.filter("person_id")).ok(),
        action: Some(state.filter("action").to_string()).filter(|a| !a.is_empty()),
        from: day("from"),
        to: day("to"),
        ids,
        limit,
        offset: state.offset(),
    }
}

/// The list of a state: its events, or a selection of them, with the choices of its filters.
async fn listing(req: &Request<'_>, tr: Translator, state: &ListState, limit: i64, ids: Option<Vec<Uuid>>) -> db::Result<DataView> {
    let actor = &req.actor;
    let base = school_path(&actor.school.slug, format_args!("/{}/admin/audit", actor.role.as_str()));
    // A chosen heading sorts the whole list, not one page of the query.
    let sorting = !state.sort.is_empty() && ids.is_none() && limit == listing::PAGE as i64;
    let mut query = query_of(state, limit, ids);
    if sorting {
        (query.limit, query.offset) = (listing::ALL_ROWS, 0);
    }
    let events = list(&req.tx, &actor.school.timezone, &query).await?;
    let total = count(&req.tx, &actor.school.timezone, &query).await?;
    let people = list_people(&req.tx, &PeopleQuery { limit: 500, ..PeopleQuery::default() }).await?;
    let filter = |name: &str, label: &str, choices: Vec<(String, String)>| Filter {
        name: name.into(),
        label: tr.t(label),
        date: matches!(name, "from" | "to"),
        choices,
        value: state.filter(name).to_string(),
        remove_href: state.without(&base, name),
        ..Filter::default()
    };
    let mut view = listing::empty_list(tr, "audit", tr.t("audit-title"), base.clone(), state, tr.t("audit-empty"));
    view.filters = vec![
        filter("person_id", "audit-filter-person", people.iter().map(|p| (p.person_id.to_string(), display_name(p.name_ar.as_deref(), p.name_latin.as_deref()))).collect()),
        filter("action", "audit-filter-action", KNOWN_ACTIONS.iter().map(|a| (a.to_string(), action_text(tr, a))).collect()),
        filter("from", "audit-filter-from", Vec::new()),
        filter("to", "audit-filter-to", Vec::new()),
    ];
    view.columns = [("action", "audit-col-action", 22), ("when", "audit-col-when", 16), ("who", "audit-col-who", 16), ("details", "audit-col-details", 0), ("reason", "audit-col-reason", 18)]
        .map(|(key, label, width)| listing::column(tr, key, label, width))
        .into();
    view.rows = events.iter().map(|e| row_view(tr, e)).collect();
    view.total = total;
    let end = state.offset() + events.len() as i64;
    view.next_href = (end < total).then(|| state.with_cursor(&base, &format!("o:{end}")));
    let fmt = SchoolFormat::new(&actor.school, tr);
    if sorting {
        view.next_href = None;
        return Ok(listing::paged(view, state, &fmt));
    }
    view.link_headings(state);
    view.counted(&fmt);
    Ok(view)
}

pub(crate) async fn page(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<Vec<(String, String)>>, headers: HeaderMap) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !may(&req.actor, Action::ViewAudit) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = translator_for_actor(&req.actor);
    let state = ListState::parse(LIST, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let list = listing(&req, tr, &state, listing::PAGE as i64, None).await.map_err(|e| auth.internal(e))?;
    if listing::wants_list(&headers) {
        return listing::fragment(list, &headers);
    }
    let title = tr.t("audit-title");
    let actions = vec![HeaderAction {
        icon: "users".into(),
        label: tr.t("admin-nav-people"),
        href: school_path(&req.actor.school.slug, format_args!("/{}/admin/people", req.actor.role.as_str())),
    }];
    let (_, layout, shell) = crate::web::students::common::chrome(&req, &auth, &title).await?;
    Ok(no_store(render(StatusCode::OK, &AuditPage { layout, shell, title, actions, list }, &headers)?))
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    print_events(req, &auth, &services, &Form::parse(&body)).await
}

/// The document of a posted state and selection, for the web and the API.
pub(crate) async fn print_events(req: Request<'_>, auth: &Auth, services: &Services, form: &Form) -> Result<Response, Problem> {
    if !may(&req.actor, Action::ViewAudit) {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = translator_for_actor(&req.actor);
    let mut state = ListState::parse(LIST, form.pairs());
    state.cursor = None;
    let ids = listing::selection(form);
    let selected = ids.is_some();
    let list = listing(&req, tr, &state, crate::web::directory_print::MAX_ROWS as i64 + 1, ids).await.map_err(|e| auth.internal(e))?;
    let table = listing::printed(&list, &state, &SchoolFormat::new(&req.actor.school, tr), "audit", "audit-title", Vec::new(), selected);
    listing::print(req, auth, services, form, table).await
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
        assert_eq!(action_text(tr, "membership.ended"), tr.t("audit-action-membership-ended"));
        assert_eq!(action_text(tr, "future.thing"), "future.thing", "an unknown action is shown as written");
        let lines = change_lines(tr, &json!({"status": ["active", "ended"], "role": ["teacher", null]}));
        assert_eq!(lines.len(), 2);
        assert!(lines.iter().any(|l| l.contains(&tr.t("status-ended")) && l.contains(&tr.t("status-active"))), "{lines:?}");
        assert!(lines.iter().any(|l| l.contains(&tr.t("role-teacher"))), "{lines:?}");
    }
}
