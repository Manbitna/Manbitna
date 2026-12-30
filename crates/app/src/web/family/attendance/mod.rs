//! Family and student released attendance pages (feature 004 US5 T128; web-routes.md "Families and students"):
//! - `GET /s/{slug}/guardian/child/{studentId}/attendance` (403 unless linked today)
//! - `GET /s/{slug}/student/attendance` (own released attendance only)

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{Duration, NaiveDate};
use db::registers;
use domain::attendance::Mark;
use domain::{Action, Resource, Role};
use i18n::Translator;
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::auth::Auth;
use crate::data_view::{DataView, Empty, Filter, ListDef, ListState, Row};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::services::Services;
use crate::ui::{Cell, HeaderAction};
use crate::web::attendance_ui::{allow_action, mark_label, now_utc, private_no_store, school_today};
use crate::web::students::common::{chrome, home_path};
use crate::web::{listing, render};

/// The routes of the family's attendance pages, mounted by [`super::routes`].
pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/child/{studentId}/attendance", get(child_attendance))
        .route("/s/{slug}/{role}/child/{studentId}/attendance/print", post(child_print))
        .route("/s/{slug}/{role}/attendance", get(my_attendance))
        .route("/s/{slug}/{role}/attendance/print", post(my_print))
}

#[derive(Template)]
#[template(path = "attendance/family/attendance.html")]
struct FamilyAttendancePage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    student_name: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    list: DataView,
}

/// The marks a child's page lists before «عرض الكل».
const LATEST: usize = 5;

/// The latest released marks of the past year, for the child's page.
pub(super) async fn latest(req: &db::context::Request<'_>, student_id: Uuid, today: NaiveDate) -> db::Result<Vec<crate::web::home::RegisterLink>> {
    let Some(view) = registers::family_attendance(&req.tx, student_id, today - Duration::days(365), today + Duration::days(1)).await? else {
        return Ok(Vec::new());
    };
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    Ok(view
        .entries
        .iter()
        .take(LATEST)
        .map(|e| crate::web::home::RegisterLink {
            href: String::new(),
            primary: e.group_label.clone(),
            secondary: [Some(fmt.session_day(e.register_date)), e.start_time.zip(e.end_time).map(|(s, en)| fmt.time_range(s, en))].into_iter().flatten().collect::<Vec<_>>().join(" · "),
            chip_kind: e.mark.as_str(),
            chip_label: mark_label(&tr, &view.labels, e.mark),
        })
        .collect())
}

const LIST: ListDef<'static> = ListDef { views: &["all", "absent", "late"], filters: &["child", "date"], aliases: &[] };

/// The released marks of a pupil over the last month, or on the day of the state, and the pupil's name.
async fn attendance_list(req: &db::context::Request<'_>, auth: &Auth, student_id: Uuid, state: &ListState, today: NaiveDate) -> Result<(String, DataView), Problem> {
    let day = NaiveDate::parse_from_str(state.filter("date"), "%Y-%m-%d").ok();
    let (from, to) = day.map_or((today - Duration::days(30), today + Duration::days(1)), |d| (d, d + Duration::days(1)));
    let Some(view) = registers::family_attendance(&req.tx, student_id, from, to).await.map_err(|e| auth.internal(e))? else {
        return Err(auth.problem(ProblemCode::Forbidden));
    };
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let guardian = req.actor.role == Role::Guardian;
    let base = if guardian { child_path(req, student_id) } else { school_path(&req.actor.school.slug, "/student/attendance") };
    let mut list = listing::empty_list(tr, "attendance", tr.t("family-attendance-title"), base.clone(), state, tr.t("family-attendance-empty"));
    if day.is_none() {
        list.empty = Empty { title: tr.t("family-attendance-empty"), ..Empty::default() };
    }
    // The child is the page's own: choosing a sibling opens the sibling's page.
    let siblings = crate::family::children(req, today).await.map_err(|e| auth.internal(e))?;
    if siblings.len() > 1 {
        let choices = siblings.iter().filter(|c| c.student_id != student_id).map(|c| (c.student_id.to_string(), crate::page::display_name(c.name_ar.as_deref(), c.name_latin.as_deref()))).collect();
        list.filters.push(Filter { name: "child".into(), label: tr.t("inbox-filter-child"), any: view.student_name.clone(), choices, ..Filter::default() });
    }
    list.filters.push(Filter { name: "date".into(), label: tr.t("ui-col-date"), date: true, value: day.map(|d| d.to_string()).unwrap_or_default(), remove_href: state.without(&base, "date"), ..Filter::default() });
    list.filters.iter_mut().for_each(|f| f.write_day(&fmt));
    let shown = |mark: Mark, key: &str| match key {
        "absent" => matches!(mark, Mark::Absent | Mark::Excused),
        "late" => mark == Mark::Late,
        _ => true,
    };
    let count = |key: &str| view.entries.iter().filter(|e| shown(e.mark, key)).count();
    list.views = listing::views(state, &base, &fmt, &[("all", tr.t("dv-all"), count("all")), ("absent", mark_label(&tr, &view.labels, Mark::Absent), count("absent")), ("late", mark_label(&tr, &view.labels, Mark::Late), count("late"))]);
    list.columns = vec![listing::column(tr, "session", "records-session", 0), listing::column(tr, "status", "ui-col-status", 26), listing::column(tr, "date", "ui-col-date", 20), listing::column(tr, "time", "ui-col-time", 16)];
    list.rows = view
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| shown(e.mark, &state.view))
        .map(|(i, e)| {
            let nth = view.entries[..i].iter().filter(|o| (o.register_date, o.start_time) == (e.register_date, e.start_time)).count();
            let date = fmt.session_day(e.register_date);
            let time = match (e.start_time, e.end_time) {
                (Some(s), Some(en)) => fmt.time_range(s, en),
                _ => String::new(),
            };
            let mark = mark_label(&tr, &view.labels, e.mark);
            let mark = if e.corrected { format!("{mark} · {}", tr.t("register-corrected-flag")) } else { mark };
            Row {
                id: listing::dated_id(e.register_date, e.start_time, nth).to_string(),
                name: e.group_label.clone(),
                second: format!("{date} · {mark}"),
                cells: vec![Cell::plain(e.group_label.clone()), Cell { chip_kind: e.mark.as_str().into(), chip_label: mark, ..Cell::default() }, Cell::plain(date), Cell::ltr_text(time)],
                testid: "family-attendance-row".into(),
                ..Row::default()
            }
        })
        .collect();
    Ok((view.student_name, list))
}

fn child_path(req: &db::context::Request<'_>, student_id: Uuid) -> String {
    school_path(&req.actor.school.slug, format_args!("/guardian/child/{student_id}/attendance"))
}

async fn respond(req: &db::context::Request<'_>, auth: &Auth, student_id: Uuid, state: &ListState, today: NaiveDate, back_href: String, headers: &HeaderMap) -> Result<Response, Problem> {
    let (student_name, list) = attendance_list(req, auth, student_id, state, today).await?;
    let list = listing::paged(list, state, &SchoolFormat::new(&req.actor.school, crate::page::translator_for_actor(&req.actor)));
    if listing::wants_list(headers) {
        return listing::fragment(list, headers);
    }
    let title = list.label.clone();
    // 059: the family announces an absence from here too.
    let mut no_actions = Vec::new();
    if req.actor.role == Role::Guardian && crate::pupil_absences::offered(req, student_id).await {
        let label = crate::page::translator_for_actor(&req.actor).t("absence-notice-action");
        let href = crate::page::with_return(&format!("{}?new=1", crate::web::pupil_absences::path(&req.actor, student_id)), &auth.path);
        no_actions.push(HeaderAction { icon: "calendar".into(), label, href });
    }
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let page = FamilyAttendancePage { layout, tr, shell, title, student_name, no_actions, back_href, list };
    Ok(private_no_store(render(StatusCode::OK, &page, headers)?))
}

/// A child linked to the calling guardian today, whose attendance the link shows.
async fn guardian_child(req: &db::context::Request<'_>, auth: &Auth, student_id: Uuid, today: NaiveDate) -> Result<(), Problem> {
    let resource = Resource::Student { school_id: req.actor.school_id, student_id };
    if req.actor.role == Role::Guardian && allow_action(req, Action::ViewChildAttendance, &resource, today).await { Ok(()) } else { Err(auth.problem(ProblemCode::Forbidden)) }
}

/// The calling pupil's own record.
async fn own_record(req: &db::context::Request<'_>, auth: &Auth) -> Result<Uuid, Problem> {
    if req.actor.role != Role::Student {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    registers::student_id_for_person(&req.tx, req.actor.person_id).await.map_err(|e| auth.internal(e))?.ok_or_else(|| auth.problem(ProblemCode::Forbidden))
}

fn student_of(auth: &Auth, params: &HashMap<String, String>) -> Result<Uuid, Problem> {
    params.get("studentId").and_then(|s| Uuid::parse_str(s).ok()).ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

pub(crate) async fn child_attendance(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<Vec<(String, String)>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let student_id = student_of(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    guardian_child(&req, &auth, student_id, today).await?;
    let mut state = ListState::parse(LIST, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    let sibling = Uuid::parse_str(state.filter("child")).ok().filter(|c| *c != student_id);
    state.drop_filter("child");
    if let Some(child) = sibling {
        // The whole page changes, not only its list. The sibling's page checks the link again.
        let to = state.href(&child_path(&req, child));
        if listing::wants_list(&headers) {
            let value = axum::http::HeaderValue::from_str(&to).map_err(|e| auth.internal(e))?;
            return Ok(([("hx-redirect", value)], StatusCode::OK).into_response());
        }
        return Ok(crate::web::see_other(&to));
    }
    let back = school_path(&req.actor.school.slug, format_args!("/guardian/child/{student_id}"));
    let response = respond(&req, &auth, student_id, &state, today, back, &headers).await?;
    Ok(super::home::remember_child(response, &req.actor, student_id))
}

pub(crate) async fn my_attendance(
    auth: Auth,
    State(config): State<Config>,
    Query(query): Query<Vec<(String, String)>>,
    Extension(db): Extension<Db>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(&config));
    // 033 FR-021: the phone bar's «الحضور» has no child in its address: the last child opened, else the first.
    if req.actor.role == Role::Guardian {
        let children = crate::family::children(&req, today).await.map_err(|e| auth.internal(e))?;
        let Some(child) = super::home::selected(&children, None, super::home::last_child(&headers, &req.actor)) else {
            return Err(auth.problem(ProblemCode::Forbidden));
        };
        return Ok(crate::web::see_other(&child_path(&req, child)));
    }
    let student_id = own_record(&req, &auth).await?;
    let mut state = ListState::parse(LIST, query.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    state.drop_filter("child");
    respond(&req, &auth, student_id, &state, today, home_path(&req.actor), &headers).await
}

async fn child_print(auth: Auth, State(config): State<Config>, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    let child = student_of(&auth, &params)?;
    print_attendance(auth, &config, &db, &services, Some(child), &Form::parse(&body)).await
}

async fn my_print(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    print_attendance(auth, &config, &db, &services, None, &Form::parse(&body)).await
}

/// The document of a guardian's child, or of the caller's own record, for the web and the API.
pub(crate) async fn print_attendance(auth: Auth, config: &Config, db: &Db, services: &Services, child: Option<Uuid>, form: &Form) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let today = school_today(&req.actor, now_utc(config));
    let student_id = match child {
        Some(child) => {
            guardian_child(&req, &auth, child, today).await?;
            child
        }
        None => own_record(&req, &auth).await?,
    };
    let mut state = ListState::parse(LIST, form.pairs());
    state.drop_filter("child");
    let (name, list) = attendance_list(&req, &auth, student_id, &state, today).await?;
    listing::print_about(req, &auth, services, &name, list, &state, ("attendance", "family-attendance-title"), form).await
}
