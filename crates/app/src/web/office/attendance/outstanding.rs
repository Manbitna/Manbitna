//! Office outstanding registers & remind handler (feature 004 US4 T116, US7 T148; web-routes.md).

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use db::context::Request;
use db::registers::{self, Refusal};
use domain::{Action as Rule, Resource};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::data_view::{Action, Bulk, DataView, Fragment, ListDef, ListState, Row as DvRow, RowActions};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::queue::{self, Item, Spec};
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::ui::{Cell, HeaderAction, Tab};
use crate::web::attendance_ui::{allow_action, now_utc, private_no_store, school_today};
use crate::web::students::common::chrome;
use crate::web::{directory_print, render, see_other};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/registers/outstanding", get(show))
        .route("/s/{slug}/{role}/registers/outstanding/print", post(print))
        .route("/s/{slug}/{role}/registers/outstanding/remind", post(remind_selected))
        .route("/s/{slug}/{role}/sessions/{sessionId}/register/remind", post(remind))
}

const VIEWS: [&str; 3] = ["today", "week", "unreminded"];
const SORTS: [&str; 3] = ["due", "name", "date"];
/// `from`, `to`, `through` and `range` are the period of older addresses; they stay in the links.
pub(crate) const DEF: ListDef<'static> = ListDef {
    views: &VIEWS,
    filters: &["teacher", "date", "progress", "group", "from", "to", "through"],
    sorts: &SORTS,
    aliases: &[("from", "*", "view", "week"), ("range", "today", "view", "today")],
};

/// The longest period the list reads in one request.
const MAX_DAYS: i64 = 62;
/// The most reminders of one bulk action: each is checked and written by itself, inside the
/// Worker's subrequests. shortcut: raise it with a set-based reminder if a school ever needs more.
pub(crate) const MAX_BULK: usize = 30;

/// The dates the list reads: a picked day, an older address's period, else the window the home and
/// Today count in (`schedule::overdue_window`).
fn window(state: &ListState, today: NaiveDate) -> (NaiveDate, NaiveDate) {
    let date = |name: &str| NaiveDate::parse_from_str(state.filter(name), "%Y-%m-%d").ok();
    if let Some(day) = date("date") {
        return (day, day + Duration::days(1));
    }
    if let Some(from) = date("from") {
        let to = date("through").map(|t| t + Duration::days(1)).or_else(|| date("to")).unwrap_or(from + Duration::days(1));
        if to > from && (to - from).num_days() <= MAX_DAYS {
            return (from, to);
        }
    }
    crate::schedule::overdue_window(today)
}

/// The overdue registers of the state's period, as the list's rows, and the reminder of each.
pub(crate) async fn load(req: &Request<'_>, tr: Translator, state: &ListState, now: DateTime<Utc>) -> db::Result<(Vec<Item>, Vec<db::registers::OutstandingItem>)> {
    let today = school_today(&req.actor, now);
    let (from, to) = window(state, today);
    // shortcut: the 200 oldest of one period; a school with more needs paging in SQL.
    let overdue = registers::overdue(&req.tx, from, to, Uuid::parse_str(state.filter("group")).ok(), None, now, 200, 0).await?.items;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
    let here = state.href(&format!("{root}/registers/outstanding"));
    let ret = crate::forms::url_encode(&here);
    let items = overdue
        .iter()
        .map(|i| {
            let id = i.session.id;
            let date = fmt.date(i.session.session_date);
            let time = fmt.digits(&format!("{}–{}", i.session.start_time.format("%H:%M"), i.session.end_time.format("%H:%M")));
            let progress = tr.t(i.status.message_key());
            let teacher = if i.cover { format!("{} ({})", i.teacher_name, tr.t("cover-badge")) } else { i.teacher_name.clone() };
            let reminded = i.last_reminded_at.map(|at| tr.t_args("outstanding-reminded-at", &Args::new().str("when", fmt.datetime(at))));
            let teacher_href = i.teacher_id.map(|t| crate::web::office::staff::profile_path(&req.actor, t)).unwrap_or_default();
            let register = crate::page::with_return(&format!("{root}/sessions/{id}/register"), &here);
            let mut views = vec!["week"];
            if i.session.session_date == today {
                views.push("today");
            }
            if reminded.is_none() {
                views.push("unreminded");
            }
            let mut menu = vec![Action::link("clipboard-check", tr.t("outstanding-open-register"), register.clone())];
            if !teacher_href.is_empty() {
                menu.push(Action::link("user", tr.t("outstanding-open-teacher"), teacher_href.clone()));
            }
            let button = reminded.is_none().then(|| Action {
                label: tr.t("outstanding-remind"),
                icon: "bell".into(),
                post: format!("{root}/sessions/{id}/register/remind?ret={ret}"),
                ..Action::default()
            });
            Item {
                id,
                views,
                filters: vec![
                    ("teacher", i.teacher_id.map(|t| t.to_string()).unwrap_or_default(), i.teacher_name.clone()),
                    ("date", i.session.session_date.to_string(), date.clone()),
                    ("progress", i.status.message_key().to_string(), progress.clone()),
                    ("group", i.session.group_id.to_string(), i.session.group_label.clone()),
                ],
                search: format!("{} {}", i.session.group_label, i.teacher_name),
                sort: vec![("name", i.session.group_label.clone()), ("date", format!("{} {}", i.session.session_date, i.session.start_time))],
                amount: 0,
                row: DvRow {
                    id: id.to_string(),
                    name: i.session.group_label.clone(),
                    href: register,
                    cells: vec![
                        Cell::plain(i.session.group_label.clone()),
                        Cell::link(teacher.clone(), teacher_href),
                        Cell::plain(date.clone()),
                        Cell::ltr_text(time.clone()),
                        Cell::chip("unmarked", progress),
                        match &reminded {
                            Some(when) => Cell::chip("present", when.clone()),
                            None => Cell::plain("–"),
                        },
                    ],
                    second: format!("{date} \u{2066}{time}\u{2069} · {teacher}"),
                    actions: RowActions { button, items: menu },
                    ..DvRow::default()
                },
            }
        })
        .collect();
    Ok((items, overdue))
}

fn spec<'a>(tr: Translator, base: String, views: &'a [(&'static str, String)], filters: &'a [(&'static str, String)], columns: &'a [(&'static str, String, u8)]) -> Spec<'a> {
    Spec { id: "outstanding", base, title_key: "outstanding-title", views, filters, columns, search_label: Some(tr.t("outstanding-search")), empty: tr.t("outstanding-empty-period") }
}

pub(crate) fn view_labels(tr: Translator, fmt: &SchoolFormat) -> [(&'static str, String); 3] {
    let days = fmt.digits(&(db::registers::OVERDUE_LOOKBACK_DAYS + 1).to_string());
    [
        ("today", tr.t("outstanding-range-today")),
        ("week", tr.t_args("outstanding-range-week", &Args::new().str("days", days))),
        ("unreminded", tr.t("outstanding-view-unreminded")),
    ]
}

fn labels(tr: Translator) -> ([(&'static str, String); 4], [(&'static str, String, u8); 6]) {
    (
        [("teacher", tr.t("ui-col-teacher")), ("date", tr.t("ui-col-date")), ("progress", tr.t("outstanding-col-progress")), ("group", tr.t("ui-col-group"))],
        [
            ("name", tr.t("ui-col-group"), 18),
            ("teacher", tr.t("ui-col-teacher"), 20),
            ("date", tr.t("ui-col-date"), 14),
            ("time", tr.t("ui-col-time"), 14),
            ("status", tr.t("outstanding-col-progress"), 14),
            ("reminder", tr.t("outstanding-col-reminder"), 0),
        ],
    )
}

fn state_of<'p>(pairs: impl IntoIterator<Item = (&'p str, &'p str)>) -> ListState {
    ListState::parse(DEF, pairs)
}

#[derive(Template)]
#[template(path = "attendance/office/outstanding.html")]
struct OutstandingPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    sub: String,
    tabs: Vec<Tab>,
    notice: Option<String>,
    problem: Option<String>,
    list: DataView,
}

async fn show(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<Vec<(String, String)>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let now = now_utc(&config);
    let state = state_of(query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let title = crate::page::translator_for_actor(&req.actor).t("outstanding-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
    let (items, _) = load(&req, tr, &state, now).await.map_err(|e| auth.internal(e))?;
    let (filters, columns) = labels(tr);
    let views = view_labels(tr, &fmt);
    let base = format!("{root}/registers/outstanding");
    let mut list = queue::data_view(tr, &fmt, &state, &spec(tr, base.clone(), &views, &filters, &columns), &SORTS, &items);
    list.bulk = vec![Bulk { icon: "bell".into(), label: tr.t("outstanding-remind"), action: format!("{base}/remind"), same_tab: true }];
    if headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request") {
        return Ok(private_no_store(render(StatusCode::OK, &Fragment { v: list }, &headers)?));
    }
    let asked = |name: &str| query.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str());
    let notice = asked("notice").filter(|k| k.starts_with("outstanding-")).map(|k| {
        let count = asked("n").and_then(|n| n.parse::<u32>().ok()).unwrap_or(0);
        tr.t_args(k, &Args::new().str("count", fmt.digits(&count.to_string())))
    });
    let page = OutstandingPage {
        layout,
        tr,
        shell,
        title,
        actions: vec![HeaderAction { icon: "sun".into(), label: tr.t("today-title"), href: format!("{root}/office/today") }],
        sub: tr.t("outstanding-sub"),
        // A view of today's sessions, not a tab of its own (046 FR-008).
        tabs: crate::web::office::daily_ops_tabs(&req.actor, tr, "today"),
        notice,
        problem: asked("problem").filter(|k| k.starts_with("problem-")).map(|k| tr.t(k)),
        list,
    };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn print(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, body: Bytes) -> Result<Response, Problem> {
    print_list(auth, &config, &db, &services, &Form::parse(&body)).await
}

/// The list's print, from the web's form and from the API's body.
pub(crate) async fn print_list(auth: Auth, config: &Config, db: &Db, services: &crate::services::Services, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let state = state_of(form.pairs().filter(|(k, _)| *k != "cursor"));
    let (items, _) = load(&req, tr, &state, now_utc(config)).await.map_err(|e| auth.internal(e))?;
    let (filters, columns) = labels(tr);
    let views = view_labels(tr, &fmt);
    let table = queue::table(tr, &fmt, &state, &spec(tr, String::new(), &views, &filters, &columns), &items, queue::selection(form).as_deref());
    directory_print::table(req, &auth, services, table).await
}

/// Reminds the teachers of the selected rows of a state. Each register is found again through the
/// list's own query and checked by itself; one already reminded, submitted or out of reach is left.
pub(crate) async fn remind_chosen(req: &Request<'_>, auth: &Auth, config: &Config, form: &Form) -> Result<usize, Problem> {
    if !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let now = now_utc(config);
    let today = school_today(&req.actor, now);
    let tr = crate::page::translator_for_actor(&req.actor);
    let state = state_of(form.pairs().filter(|(k, _)| *k != "cursor"));
    let (items, _) = load(req, tr, &state, now).await.map_err(|e| auth.internal(e))?;
    let ids = queue::selection(form);
    let chosen = queue::chosen(&state, &items, ids.as_deref()).into_iter().filter(|i| i.views.contains(&"unreminded")).take(MAX_BULK);
    let mut sent = 0;
    for item in chosen {
        let resource = Resource::Session { school_id: req.actor.school_id, session_id: item.id };
        if !allow_action(req, Rule::RemindTeacher, &resource, today).await {
            return Err(auth.problem(ProblemCode::Forbidden));
        }
        match registers::remind(req, item.id, uuid_v7((config.now_ms)()), now).await {
            Ok(_) => sent += 1,
            Err(Refusal::RateLimited(_) | Refusal::RegisterSubmitted(_) | Refusal::SessionCancelled | Refusal::NotFound) => {}
            Err(refusal) => return Err(crate::api::registers::map_register_refusal(refusal, auth)),
        }
    }
    Ok(sent)
}

async fn remind_selected(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let form = Form::parse(&body);
    let sent = remind_chosen(&req, &auth, &config, &form).await?;
    let base = school_path(&req.actor.school.slug, format_args!("/{}/registers/outstanding", req.actor.role.as_str()));
    let back = state_of(form.pairs()).href(&base);
    req.commit().await.map_err(|e| auth.internal(e))?;
    let join = if back.contains('?') { '&' } else { '?' };
    Ok(private_no_store(see_other(&format!("{back}{join}notice=outstanding-bulk-reminded&n={sent}"))))
}

async fn remind(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let session_id = params
        .get("sessionId")
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let now = now_utc(&config);
    let today = school_today(&req.actor, now);
    if !allow_action(&req, Rule::RemindTeacher, &Resource::Session { school_id: req.actor.school_id, session_id }, today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
    // The list the reminder was sent from, with its period and filters (027 FR-004); a bad `ret` is ignored.
    let back = crate::page::return_to(query.get("ret").map(String::as_str), &req.actor.school.slug)
        .map(|r| r.href)
        .filter(|h| h.contains("/registers/outstanding"))
        .unwrap_or_else(|| format!("{root}/registers/outstanding"));
    let back_with = |key: &str, value: &str| format!("{back}{}{key}={value}", if back.contains('?') { '&' } else { '?' });
    // The director home posts with htmx and stays where it is (012 FR-048): same reminder and audit,
    // answered by a toast instead of a redirect.
    let in_place = headers.contains_key("hx-request") && !headers.contains_key("hx-boosted");
    let tr = crate::page::translator_for_actor(&req.actor);
    let toast = |key: &str, error: Option<&'static str>| {
        let mut reply = StatusCode::NO_CONTENT.into_response();
        let message = tr.t(key);
        let trigger = match error {
            Some(code) => crate::web::office::timetable::error_toast(&message, code, auth.request_id),
            None => crate::web::office::timetable::toast(&message),
        };
        reply.headers_mut().insert("hx-trigger", trigger);
        Ok(private_no_store(reply))
    };
    match registers::remind(&req, session_id, uuid_v7((config.now_ms)()), now).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            if in_place {
                return toast("outstanding-reminded-toast", None);
            }
            Ok(private_no_store(see_other(&back_with("notice", "outstanding-reminded-toast"))))
        }
        Err(Refusal::RateLimited(_)) if in_place => toast("problem-rate-limited", Some("rate_limited")),
        // The register arrived after the home was loaded.
        Err(Refusal::RegisterSubmitted(_)) if in_place => toast("home-remind-submitted", Some("register_submitted")),
        Err(Refusal::RateLimited(_)) => Ok(private_no_store(see_other(&back_with("problem", "problem-rate-limited")))),
        Err(r) => Err(crate::api::registers::map_register_refusal(r, &auth)),
    }
}
