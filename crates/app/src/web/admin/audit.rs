//! The audit trail page (feature 001 T073; FR-020; web-routes.md "School administration").
//!
//! `GET /s/{slug}/{role}/admin/audit` lists what happened in the school, newest first: who did it,
//! when, to whom, why and what changed. It filters by person (the one who did it or the one it was
//! done to), by action and by date, and pages with a cursor. Director, or administrator with
//! `manage_roles`; the same rows reach the Android app through `crate::api::admin::audit`. The
//! trail is only read here: nothing on this page can change it (the table is append-only).

use askama::Template;
use axum::body::Bytes;
use axum::extract::Query;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::audit_trail::{AuditQuery, AuditRow, KNOWN_ACTIONS, count, list, names};
use db::context::Request;
use db::persons::{PeopleQuery, list_people};
use domain::Action;
use i18n::Translator;
use uuid::Uuid;

use super::audit_words::{self, Reader};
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
/// catalog does not know (one removed since) reads as «another action», never as its code.
pub(crate) fn action_text(tr: Translator, action: &str) -> String {
    audit_words::action(tr, action).unwrap_or_else(|| tr.t("audit-action-other"))
}

/// One line per changed field, for a history whose entries name nothing by id (021).
pub(crate) fn change_lines(actor: &db::context::Actor, tr: Translator, fmt: &SchoolFormat, action: &str, changes: &serde_json::Value) -> Vec<String> {
    Reader::new(actor, tr, fmt, &std::collections::HashMap::new()).changes(action, changes)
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

fn row_view(reader: &Reader<'_>, row: &AuditRow) -> Row {
    let (tr, fmt) = (reader.tr, reader.fmt);
    let details = reader.details(row).join(" · ");
    let when = fmt.moment(row.occurred_local);
    let who = actor_text(tr, row);
    let name = action_text(tr, &row.action);
    Row {
        id: row.id.to_string(),
        name: name.clone(),
        second: [who.as_str(), when.as_str(), details.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "),
        cells: vec![Cell::plain(name), Cell::plain(when), Cell::plain(who), Cell::plain(listing::dash(details)), Cell::plain(listing::dash(reader.reason(row).unwrap_or_default()))],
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
    let fmt = SchoolFormat::new(&actor.school, tr);
    let base = school_path(&actor.school.slug, format_args!("/{}/admin/audit", actor.role.as_str()));
    // A chosen heading sorts the whole list, not one page of the query.
    let sorting = !state.sort.is_empty() && ids.is_none() && limit == listing::PAGE as i64;
    let mut query = query_of(state, limit, ids);
    if sorting {
        (query.limit, query.offset) = (listing::ALL_ROWS, 0);
    }
    let events = list(&req.tx, &actor.school.timezone, &query).await?;
    let total = count(&req.tx, &actor.school.timezone, &query).await?;
    let names = names(&req.tx, &audit_words::ids(&events)).await?;
    let reader = Reader::new(actor, tr, &fmt, &names);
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
    view.columns = [("action", "audit-col-action", 19), ("when", "audit-col-when", 26), ("who", "audit-col-who", 14), ("details", "audit-col-details", 0), ("reason", "audit-col-reason", 15)]
        .map(|(key, label, width)| listing::column(tr, key, label, width))
        .into();
    view.rows = events.iter().map(|e| row_view(&reader, e)).collect();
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
    use super::audit_words::{field_label, reason_codes};
    use super::*;
    use arabic::DigitSystem;
    use i18n::Lang;
    use std::collections::BTreeSet;
    use std::path::Path;

    /// The string that follows each `marker` in `source`, when it is a literal.
    fn literals(source: &str, marker: &str, quote: char) -> Vec<String> {
        source
            .split(marker)
            .skip(1)
            .filter_map(|rest| rest.trim_start().strip_prefix(quote)?.split_once(quote))
            .map(|(text, _)| text.to_string())
            .collect()
    }

    /// Every dotted lower-case name in quotes, such as `membership.ended`.
    fn dotted(source: &str, quote: char) -> Vec<String> {
        source
            .split(quote)
            .filter(|t| t.contains('.') && t.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_lowercase() || c == '_')))
            .map(str::to_string)
            .collect()
    }

    fn sources(dir: &Path, extension: &str, into: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, extension, into);
            } else if path.extension().is_some_and(|e| e == extension) && !path.ends_with("admin/audit.rs") && !path.ends_with("audit_trail.rs") {
                into.push(std::fs::read_to_string(path).unwrap());
            }
        }
    }

    /// 001 FR-020a: every action and field that is written, by Rust or by SQL, has words in the three
    /// languages, and every action can be filtered by.
    #[test]
    fn every_written_action_and_field_reads_in_words() {
        let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        let (mut rust, mut sql) = (Vec::new(), Vec::new());
        sources(&root.join("crates/db/src"), "rs", &mut rust);
        sources(&root.join("crates/app/src"), "rs", &mut rust);
        sources(&root.join("migrations"), "sql", &mut sql);

        let mut fields: BTreeSet<String> = BTreeSet::new();
        let mut actions: BTreeSet<String> = BTreeSet::new();
        for source in rust.iter().filter(|s| s.contains("AuditEvent") || s.contains("mod actions")) {
            for marker in [".change(", "field!(", "out.push((", "after_fields.insert("] {
                fields.extend(literals(source, marker, '"'));
            }
            for object in source.split("event.changes = json!({").skip(1) {
                fields.extend(object.split("});").next().unwrap().split(',').filter_map(|p| p.trim().strip_prefix('"')?.split_once("\": ")).map(|(f, _)| f.to_string()));
            }
            actions.extend(literals(source, "AuditEvent::new(", '"'));
            for block in source.split("mod actions {").skip(1) {
                actions.extend(dotted(block.split("\n}").next().unwrap(), '"'));
            }
        }
        for source in sql.iter().filter(|s| s.contains("audit_events") || s.contains("operator_audit(")) {
            for object in source.split("jsonb_build_object(").skip(1) {
                let mut pairs: Vec<&str> = object.split(';').next().unwrap().split("jsonb_build_array(").collect();
                pairs.pop();
                fields.extend(pairs.into_iter().filter_map(|p| p.trim_end().strip_suffix(',')?.trim_end().strip_suffix('\'')?.rsplit_once('\'')).map(|(_, f)| f.to_string()));
            }
        }
        // What writes an action through a variable is found by the first half of its name.
        let heads: BTreeSet<String> = actions.iter().map(String::as_str).chain(KNOWN_ACTIONS.iter().copied()).map(|a| a.split('.').next().unwrap().to_string()).collect();
        let named = |s: &String| dotted(s, '"').into_iter().chain(dotted(s, '\'')).collect::<Vec<_>>();
        for source in rust.iter().filter(|s| s.contains("AuditEvent")).chain(sql.iter().filter(|s| s.contains("audit_events") || s.contains("operator_audit("))) {
            actions.extend(named(source).into_iter().filter(|a| heads.contains(a.split('.').next().unwrap()) && !fields.contains(a) && field_label(a).is_none()));
        }
        // Not audit actions: an outbox event, and the receipt of an inbox write.
        actions.retain(|a| (!a.starts_with("inbox.") || a == "inbox.settings_updated") && !["register.reminder", "attendance.visible", "attendance.arrived"].contains(&a.as_str()));
        assert!(actions.len() > 120 && fields.len() > 120, "the scan finds what is written: {} and {}", actions.len(), fields.len());

        let mut missing = Vec::new();
        for lang in [Lang::Ar, Lang::Fr, Lang::En] {
            let tr = Translator::new(lang, DigitSystem::Latn);
            missing.extend(actions.iter().map(String::as_str).chain(KNOWN_ACTIONS.iter().copied()).filter(|a| audit_words::action(tr, a).is_none()).map(|a| format!("{lang:?} words for the action {a}")));
            for field in &fields {
                match field_label(field) {
                    None => missing.push(format!("the field {field} in audit_words::FIELDS")),
                    Some(label) if !label.is_empty() && tr.t(label) == label => missing.push(format!("{lang:?} {label}")),
                    _ => {}
                }
            }
            missing.extend(reason_codes().iter().map(|c| format!("audit-reason-{}", c.replace([' ', '_'], "-"))).filter(|k| tr.t(k) == *k).map(|k| format!("{lang:?} {k}")));
        }
        missing.extend(actions.iter().filter(|a| !KNOWN_ACTIONS.contains(&a.as_str())).map(|a| format!("{a} in KNOWN_ACTIONS")));
        assert!(missing.is_empty(), "missing: {missing:#?}");
        assert_eq!(action_text(Translator::new(Lang::Ar, DigitSystem::Latn), "future.thing"), Translator::new(Lang::Ar, DigitSystem::Latn).t("audit-action-other"));
    }
}
