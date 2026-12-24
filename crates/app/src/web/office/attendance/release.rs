//! Office release queue web pages (feature 004 US5 T127; web-routes.md "Office").

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::context::Request;
use db::registers;
use domain::{Action as Rule, Resource};
use i18n::Translator;
use uuid::Uuid;

use crate::Config;
use crate::api::registers::map_register_refusal;
use crate::auth::Auth;
use crate::data_view::{Action, ListDef, ListState, Row as DvRow, RowActions};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::queue::{self, Frame, Item, Spec};
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::ui::Cell;
use crate::web::attendance_ui::{allow_action, now_utc, private_no_store, school_today};
use crate::web::see_other;
use crate::web::students::common::home_path;

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/registers/release", get(show))
        .route("/s/{slug}/{role}/registers/release/print", post(print))
        .route("/s/{slug}/{role}/sessions/{sessionId}/register/release", post(release_one))
}

const SORTS: [&str; 3] = ["order", "name", "date"];
pub(crate) const DEF: ListDef<'static> = ListDef { views: &[], filters: &["group", "date"], sorts: &SORTS, aliases: &[] };

pub(crate) fn spec(tr: Translator, base: String) -> Spec {
    Spec {
        id: "release",
        base,
        title_key: "release-queue-title",
        views: Vec::new(),
        filters: vec![("group", tr.t("ui-col-group")), ("date", tr.t("ui-col-date"))],
        columns: vec![("name", tr.t("ui-col-group"), 18), ("date", tr.t("ui-col-date"), 16), ("time", tr.t("ui-col-time"), 14), ("counts", tr.t("ui-col-details"), 0)],
        search_label: None,
        empty: tr.t("release-queue-empty"),
    }
}

/// The submitted registers that wait for the office.
pub(crate) async fn load(req: &Request<'_>, tr: Translator) -> db::Result<(Vec<Item>, Vec<registers::AwaitingReleaseItem>)> {
    let raw = registers::awaiting_release(&req.tx, None, None).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
    let items = raw
        .iter()
        .map(|i| {
            let id = i.session.id;
            let date = fmt.date(i.session.session_date);
            let time = fmt.digits(&format!("{}–{}", i.session.start_time.format("%H:%M"), i.session.end_time.format("%H:%M")));
            let counts = [("mark-present", i.present), ("mark-absent", i.absent), ("mark-late", i.late), ("mark-excused", i.excused)]
                .map(|(key, n)| format!("{}: {}", tr.t(key), fmt.digits(&n.to_string())))
                .join(" · ");
            let register = format!("{root}/sessions/{id}/register");
            Item {
                cut: false,
                id,
                views: Vec::new(),
                filters: vec![("group", i.session.group_id.to_string(), i.session.group_label.clone()), ("date", i.session.session_date.to_string(), date.clone())],
                search: i.session.group_label.clone(),
                sort: vec![("name", i.session.group_label.clone()), ("date", format!("{} {}", i.session.session_date, i.session.start_time))],
                amount: 0,
                row: DvRow {
                    name: i.session.group_label.clone(),
                    href: register.clone(),
                    cells: vec![Cell::plain(i.session.group_label.clone()), Cell::plain(date.clone()), Cell::ltr_text(time.clone()), Cell::plain(counts.clone())],
                    second: format!("\u{2066}{time}\u{2069} · {} · {counts}", fmt.day_month(i.session.session_date)),
                    actions: RowActions {
                        button: Some(Action { label: tr.t("release-action"), icon: "send".into(), post: format!("{register}/release"), ..Action::default() }),
                        items: vec![Action::link("clipboard-check", tr.t("outstanding-open-register"), register)],
                    },
                    ..DvRow::default()
                },
            }
        })
        .collect();
    Ok((items, raw))
}

async fn show(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(query): Query<Vec<(String, String)>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let state = ListState::parse(DEF, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let (items, _) = load(&req, tr).await.map_err(|e| auth.internal(e))?;
    let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
    let list = queue::data_view(tr, &fmt, &state, &spec(tr, format!("{root}/registers/release")), &SORTS, &items);
    let frame = Frame {
        back_href: home_path(&req.actor),
        tabs: crate::web::office::daily_ops_tabs(&req.actor, tr, "release"),
        notice: query.iter().find(|(k, v)| k == "notice" && v.starts_with("release-")).map(|(_, v)| tr.t(v)),
        ..Frame::default()
    };
    queue::respond(&req, &auth, &headers, list, "release-queue-title", frame).await
}

async fn print(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, body: Bytes) -> Result<Response, Problem> {
    print_list(auth, &db, &services, &Form::parse(&body)).await
}

pub(crate) async fn print_list(auth: Auth, db: &Db, services: &crate::services::Services, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let state = ListState::parse(DEF, form.pairs().filter(|(k, _)| *k != "cursor"));
    let (items, _) = load(&req, tr).await.map_err(|e| auth.internal(e))?;
    queue::print(req, &auth, services, form, &state, &spec(tr, String::new()), &items).await
}

async fn release_one(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let session_id = params
        .get("sessionId")
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let today = school_today(&req.actor, now);
    if !allow_action(&req, Rule::ReleaseRegister, &Resource::Session { school_id: req.actor.school_id, session_id }, today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    registers::release(&req, session_id, uuid_v7((config.now_ms)()), now)
        .await
        .map_err(|r| map_register_refusal(r, &auth))?;
    let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(private_no_store(see_other(&format!("{root}/registers/release?notice=release-done-toast"))))
}
