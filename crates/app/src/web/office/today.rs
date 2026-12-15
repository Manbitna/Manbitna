//! The office's today (feature 003 US6 T114, T115; contracts/web-routes.md "Today"; FR-020): the groups that meet
//! today in time order with room and teacher, the banner of a holiday or a closure, and the sessions that need a
//! teacher, each linking to its change dialog. The director's `todays_groups` and the administrator's `timetable`
//! home sections embed the same data ([`home_section`]). Office only.

use std::collections::HashMap;

use askama::Template;
use axum::extract::Query;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::context::Request;
use domain::Action;
use domain::calendar::parse_date;
use i18n::{Args, Translator};

use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::schedule::{self, Row, Today};
use crate::ui::{HeaderAction, Tab};
use crate::web::office::sessions::{begin, office_root};
use crate::web::students::common::{allow, chrome};
use crate::web::{no_store, render};

pub fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/office/today", get(today_page))
}

pub struct GroupBlock {
    pub label: String,
    pub rows: Vec<Row>,
}

#[derive(Template)]
#[template(path = "office/today.html")]
#[allow(dead_code)]
struct TodayPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    ops_tabs: Vec<Tab>,
    date_label: String,
    banner: Option<String>,
    needs: Vec<Row>,
    counts: String,
    groups: Vec<GroupBlock>,
    sessions_href: String,
}

/// The one query of the office's day: every session of the date.
pub async fn load(req: &Request<'_>, date: chrono::NaiveDate) -> db::Result<Today> {
    let views = db::timetable::reads::office_today(&req.tx, date).await?;
    Ok(schedule::today_of(&views))
}

/// The rows of a group's block, with each session's change link.
fn rows_of(views: &[db::timetable::reads::SessionView], tr: Translator, fmt: &SchoolFormat, root: &str) -> Vec<Row> {
    views.iter().map(|v| schedule::row(v, tr, fmt, &format!("{root}/sessions/{}/change", v.id))).collect()
}

async fn today_page(auth: Auth, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewSchedule);
    let actor = &req.actor;
    let title = crate::page::translator_for_actor(actor).t("today-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let internal = |e: db::Error| auth.internal(e);
    let local = db::timetable::today(&req).await.map_err(internal)?;
    let date = query.get("date").and_then(|d| parse_date(d).ok()).unwrap_or(local);
    let data = load(&req, date).await.map_err(internal)?;
    let root = office_root(actor);
    let count = |n: i64| fmt.digits(&n.to_string());
    let page = TodayPage {
        layout,
        tr,
        shell,
        title: tr.t("today-title"),
        no_actions: super::scan::entrance_action(actor, tr).into_iter().collect(),
        back_href: String::new(),
        ops_tabs: super::daily_ops_tabs(actor, tr, "today"),
        date_label: fmt.date(date),
        banner: data.closure.as_ref().map(|(kind, label)| schedule::holiday_banner(tr, kind, label)),
        needs: rows_of(&data.needs_teacher, tr, &fmt, &root),
        counts: tr.t_args(
            "today-counts",
            &Args::new().str("scheduled", count(data.scheduled)).str("changed", count(data.changed)).str("cancelled", count(data.cancelled)),
        ),
        groups: data.groups.iter().map(|(_, label, views)| GroupBlock { label: label.clone(), rows: rows_of(views, tr, &fmt, &root) }).collect(),
        sessions_href: format!("{root}/sessions?from={date}&from_to={date}"),
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}
