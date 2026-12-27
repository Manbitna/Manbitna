//! The teacher's own staff record, web (feature 003 US2, T044; web-routes.md "Teacher pages";
//! FR-004, FR-021): `GET /s/{slug}/teacher/me` shows the signed-in teacher's own stint, assignments,
//! weekly availability and, since it is their own, their phone number. A teacher never reads a
//! colleague's record or number, and never the directory: those are 403 pages of the office routes.
//!
//! The route carries `{role}` like every web route (the context of the request is the role in the
//! path); only `teacher` is served here, any other role is a 404.

use askama::Template;
use axum::body::Bytes;
use axum::extract::Path;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use domain::Action;
use domain::Role;
use domain::calendar::inclusive_end;
use i18n::Translator;
use std::collections::HashMap;
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::data_view::{DataView, ListDef, ListState, Part, Row};
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::services::Services;
use crate::staff::{self, Detail, LoadError};
use crate::ui::{Cell, Detail as Fact, HeaderAction};
use crate::web::listing;
use crate::web::office::staff::{ContactView, contact_view, facts};
use crate::web::students::common::{allow, chrome};
use crate::web::{no_store, render};

pub fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/me", get(me)).route("/s/{slug}/{role}/me/print", post(print))
}

const DEF: ListDef = ListDef { views: &[], filters: &[], sorts: &[], aliases: &[] };

#[derive(Template)]
#[template(path = "schedule/teacher_me.html")]
#[allow(dead_code)]
struct MePage {
    photo: Option<String>,
    photo_name: String,
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    facts: Vec<Fact>,
    list: DataView,
    contact: Option<ContactView>,
}

/// The teacher's groups and, under them, the weekly availability. A window has no id of its own,
/// so both parts are numbered for the selection.
fn my_list(tr: Translator, fmt: &SchoolFormat, base: &str, detail: &Detail, order: &[i16], ids: Option<&[Uuid]>) -> DataView {
    let state = ListState::parse(DEF, std::iter::empty());
    let mut list = listing::empty_list(tr, "me", tr.t("staff-assignments"), base.to_string(), &state, tr.t("sched-empty-assignments"));
    list.heading = tr.t("staff-assignments");
    list.columns = vec![
        listing::column(tr, "name", "ui-col-group", 40),
        listing::column(tr, "from", "calendar-first-day", 24),
        listing::column(tr, "until", "calendar-last-day", 24),
    ];
    for (i, a) in detail.assignments.iter().enumerate() {
        let id = Uuid::from_u128(i as u128 + 1);
        if !listing::chosen(ids, id) {
            continue;
        }
        let from = fmt.date(a.starts_on);
        let until = a.ends_on.map_or_else(|| tr.t("ui-empty-cell"), |end| fmt.date(inclusive_end(end)));
        list.rows.push(Row {
            id: id.to_string(),
            name: a.group_label.clone(),
            second: format!("{from} – {until}"),
            cells: vec![Cell::plain(a.group_label.clone()), Cell::plain(from), Cell::plain(until)],
            testid: "assignment".into(),
            ..Row::default()
        });
    }
    let mut windows: Vec<_> = detail.availability.iter().collect();
    windows.sort_by_key(|w| (order.iter().position(|d| *d == w.weekday).unwrap_or(usize::MAX), w.start));
    let rows = windows
        .iter()
        .enumerate()
        .map(|(i, w)| (Uuid::from_u128(i as u128 + 1001), w))
        .filter(|(id, _)| listing::chosen(ids, *id))
        .map(|(id, w)| {
            let day = tr.t(&format!("weekday-{}", w.weekday));
            let hours = fmt.digits(&format!("{}–{}", w.start.format("%H:%M"), w.end.format("%H:%M")));
            Row {
                id: id.to_string(),
                name: day.clone(),
                second: hours.clone(),
                cells: vec![Cell::plain(day), Cell::plain(hours)],
                testid: "window".into(),
                ..Row::default()
            }
        })
        .collect();
    list.more = vec![Part {
        heading: tr.t("staff-availability"),
        columns: vec![listing::column(tr, "day", "staff-availability", 40), listing::column(tr, "hours", "ui-col-time", 48)],
        rows,
        empty: tr.t("staff-availability-none"),
    }];
    listing::paged(list, &state, fmt)
}

/// Only the teacher's own context has "my record"; the office reads the directory instead.
fn teacher_only(auth: &Auth, params: &HashMap<String, String>) -> Result<(), Problem> {
    if params.get("role").and_then(|r| Role::parse(r)) == Some(Role::Teacher) { Ok(()) } else { Err(auth.problem(ProblemCode::NotFound)) }
}

async fn own(req: &db::context::Request<'_>, auth: &Auth) -> Result<Detail, Problem> {
    staff::load_own(req).await.map_err(|e| match e {
        LoadError::NotFound => auth.problem(ProblemCode::NotFound),
        LoadError::Forbidden => auth.problem(ProblemCode::Forbidden),
        LoadError::Db(e) => auth.internal(e),
    })
}

async fn print(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>, Extension(services): Extension<Services>, body: Bytes) -> Result<Response, Problem> {
    teacher_only(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewOwnSchedule)?;
    let detail = own(&req, &auth).await?;
    let form = Form::parse(&body);
    let ids = listing::selection(&form);
    let tr = crate::page::translator_for_actor(&req.actor);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let order = domain::calendar::week_order(&req.actor.school.weekend_days, &[1, 2, 3, 4, 5, 6, 7]);
    let list = my_list(tr, &fmt, "", &detail, &order, ids.as_deref());
    let state = ListState::parse(DEF, std::iter::empty());
    let table = listing::printed(&list, &state, &fmt, "my_details", "staff-me-title", Vec::new(), ids.is_some());
    listing::print(req, &auth, &services, &form, table).await
}

async fn me(auth: Auth, Path(params): Path<HashMap<String, String>>, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    teacher_only(&auth, &params)?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    allow(&auth, &req.actor, Action::ViewOwnSchedule)?;
    let actor = &req.actor;
    let detail = own(&req, &auth).await?;
    let tr_title = crate::page::translator_for_actor(actor).t("staff-me-title");
    let (tr, layout, shell) = chrome(&req, &auth, &tr_title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let order = domain::calendar::week_order(&actor.school.weekend_days, &[1, 2, 3, 4, 5, 6, 7]);
    let page = MePage {
        photo: crate::profile_photos::photo_url(&req, crate::profile_photos::Subject::Staff(detail.row.id), detail.row.person_id)
            .await.map_err(|e| auth.internal(e))?,
        photo_name: detail.row.name(),
        layout,
        tr,
        shell,
        title: tr.t("staff-me-title"),
        no_actions: Vec::new(),
        back_href: String::new(),
        facts: facts(tr, &fmt, &detail.row),
        list: my_list(tr, &fmt, &format!("/s/{}/teacher/me", actor.school.slug), &detail, &order, None),
        contact: contact_view(&detail, actor),
    };
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}
