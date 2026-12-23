//! The office's today (feature 003 US6 T114, T115; contracts/web-routes.md "Today"; FR-020): the groups that meet
//! today in time order with room and teacher, the banner of a holiday or a closure, and the sessions that need a
//! teacher, each linking to its change dialog. The director's `todays_groups` and the administrator's `timetable`
//! home sections embed the same data ([`home_section`]). Office only.

use std::collections::HashMap;

use askama::Template;
use axum::extract::{Query, State};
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
use crate::school_host::school_path;
use crate::web::office::sessions::begin;
use crate::web::students::common::{allow, chrome};
use crate::web::{no_store, render};

pub fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/office/today", get(today_page))
}

/// The summary above the table (027 FR-003): what needs the office first, or the all-done line.
pub struct Summary {
    /// `warn` while registers are overdue, `ok` when none is.
    pub tone: &'static str,
    pub count: String,
    pub title: String,
    pub text: String,
    pub action_label: String,
    pub action_href: String,
}

#[derive(Template)]
#[template(path = "office/today.html")]
#[allow(dead_code)]
struct TodayPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    back_href: String,
    recent_href: String,
    ops_tabs: Vec<Tab>,
    date_label: String,
    banner: Option<String>,
    summary: Summary,
    /// The sessions that lack a teacher, even when their registers are not yet overdue (FR-003).
    uncovered: Option<Summary>,
    panel_title: String,
    counts: String,
    rows: Vec<Row>,
    /// 038 FR-022, FR-023: running urgent requests (request handlers only).
    presence: Option<crate::web::presence::TodayPresence>,
}

/// The one query of the office's day: every session of the date.
pub async fn load(req: &Request<'_>, date: chrono::NaiveDate) -> db::Result<Today> {
    let views = db::timetable::reads::office_today(&req.tx, date).await?;
    Ok(schedule::today_of(&views))
}

/// The summary line of the overdue registers, shared by Today and (through the same count) Home.
pub fn overdue_summary(tr: Translator, fmt: &SchoolFormat, overdue: schedule::Overdue, root: &str, today: chrono::NaiveDate) -> Summary {
    let (from, to) = schedule::overdue_window(today);
    let count = fmt.digits(&overdue.count.to_string());
    if overdue.count == 0 {
        Summary { tone: "ok", count: String::new(), title: String::new(), text: tr.t("today-overdue-none"), action_label: String::new(), action_href: String::new() }
    } else {
        Summary {
            tone: "warn",
            title: tr.t_args("home-alert-registers", &Args::new().str("count", count.clone())),
            text: tr.t("home-alert-registers-text"),
            count,
            action_label: tr.t("home-decision-registers-action"),
            action_href: format!("{root}/registers/outstanding?from={from}&to={to}"),
        }
    }
}

async fn today_page(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewSchedule);
    let actor = &req.actor;
    let title = crate::page::translator_for_actor(actor).t("today-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let internal = |e: db::Error| auth.internal(e);
    let local = db::timetable::today(&req).await.map_err(internal)?;
    let date = query.get("date").and_then(|d| parse_date(d).ok()).unwrap_or(local);
    let now = crate::web::attendance_ui::now_utc(&config);
    let views = db::timetable::reads::office_today(&req.tx, date).await.map_err(internal)?;
    let data = schedule::today_of(&views);
    // The overdue count is the school's, not the viewed date's: the same number as the home and the late list.
    let overdue = schedule::overdue_registers(&req.tx, local, now).await.map_err(internal)?;
    let registers = schedule::RegisterIndex::new(&db::registers::day_states(&req.tx, date, date.succ_opt().unwrap_or(date), now).await.map_err(internal)?);
    let root = school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()));
    let here = if query.contains_key("date") { format!("{root}/office/today?date={date}") } else { format!("{root}/office/today") };
    let now_local = fmt.local(now);
    let mut rows: Vec<Row> = views
        .iter()
        .filter(|v| !v.is_holiday())
        .map(|v| schedule::office_row(v, tr, &fmt, &root, &here, registers.of(v), now_local))
        .collect();
    rows.sort_by(|a, b| a.time.cmp(&b.time).then_with(|| a.group.cmp(&b.group)));
    let presence = crate::web::presence::today(&req, tr, date).await.map_err(internal)?;
    if let Some(p) = &presence {
        // The cancelled row keeps one line; its group request's replies follow the reason.
        for r in rows.iter_mut() {
            if let Some((label, _)) = uuid::Uuid::parse_str(&r.id).ok().and_then(|id| p.by_session.get(&id)) {
                r.notes.push(label.clone());
                r.call_href.clear();
            }
        }
    }
    let mut ops_tabs = super::daily_ops_tabs(actor, tr, "today");
    if presence.as_ref().is_some_and(|p| !p.strip.is_empty()) {
        for t in ops_tabs.iter_mut().filter(|t| t.selected) {
            t.badge = fmt.digits(&presence.as_ref().map_or(0, |p| p.strip.len()).to_string());
        }
    }
    let count = |n: i64| fmt.digits(&n.to_string());
    let uncovered = (!data.needs_teacher.is_empty()).then(|| {
        let n = count(data.needs_teacher.len() as i64);
        Summary { tone: "warn", title: String::new(), text: tr.t_args("today-needs-count", &Args::new().str("count", n.clone())), count: n, action_label: tr.t("ops-tab-cover"), action_href: format!("{root}/cover") }
    });
    let page = TodayPage {
        layout,
        tr,
        shell,
        title: tr.t("today-title"),
        // The entrance scanner (027 US3, FR-014) comes first, then the search for another day.
        actions: super::scan::entrance_action(actor, tr)
            .into_iter()
            .chain([HeaderAction { icon: "search".into(), label: tr.t("today-search-other-day"), href: format!("{root}/office/sessions") }])
            .collect(),
        recent_href: if super::scan::entrance_action(actor, tr).is_some() { format!("{}/recent", super::scan::entrance_href(actor)) } else { String::new() },
        back_href: String::new(),
        ops_tabs,
        date_label: fmt.date(date),
        banner: data.closure.as_ref().map(|(kind, label)| schedule::holiday_banner(tr, kind, label)),
        summary: overdue_summary(tr, &fmt, overdue, &root, local),
        uncovered,
        panel_title: tr.t_args("today-panel-title", &Args::new().str("count", count(data.scheduled + data.changed))),
        counts: tr.t_args("today-counts", &Args::new().str("scheduled", count(data.scheduled)).str("changed", count(data.changed)).str("cancelled", count(data.cancelled))),
        rows,
        presence,
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}
