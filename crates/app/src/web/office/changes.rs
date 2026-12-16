//! Drafts to publish, and publishing them on their own (feature 003 US5 T100; contracts/web-routes.md "One-off
//! changes"; FR-013, FR-014).
//!
//! `GET …/office/changes` lists the drafted session changes and the drafted holidays and closures with a checkbox
//! each; `…/changes/preview` shows what publishing the ticked ones does (the same code as the publish, inside a
//! savepoint that is rolled back); `POST …/changes/publish` publishes them together as **one** publication, in one
//! transaction: a change that no longer applies, or a booking that now clashes, refuses the whole call and nothing
//! is half published. A draft can be discarded here. Office only.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, RawQuery, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::changes::drafts::ChangeRow;
use db::context::Request;
use domain::Action;
use domain::calendar::inclusive_end;
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::changes::{self, SetForm};
use crate::forms::Form;
use crate::http::{Db, Problem, uuid_v7};
use crate::jobs::TimetableQueue;
use crate::layout::Layout;
use crate::page::{Shell, may};
use crate::render::SchoolFormat;
use crate::ui::{Detail as Fact, HeaderAction, Tab};
use crate::web::office::sessions::{begin, id_of, office_root, shown};
use crate::web::students::common::{allow, chrome};
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    let o = "/s/{slug}/{role}/office/changes";
    Router::new()
        .route(o, get(list))
        .route(&format!("{o}/preview"), get(preview))
        .route(&format!("{o}/publish"), post(publish))
        .route(&format!("{o}/{{id}}/discard"), post(discard))
}

/// A drafted session change, ready to show.
pub struct ChangeView {
    pub id: String,
    /// The group and the date.
    pub label: String,
    /// What it asks for, in words.
    pub summary: String,
    pub reason: String,
    pub kind: String,
    pub kind_label: String,
    pub discard_action: String,
}

/// A drafted holiday or closure, ready to show.
pub struct ExceptionDraftView {
    pub id: String,
    pub label: String,
    pub range: String,
    pub kind: String,
    pub programme: String,
    pub status_label: String,
}

struct Names {
    rooms: HashMap<Uuid, String>,
    staff: HashMap<Uuid, String>,
}

async fn load_names(req: &Request<'_>, today: chrono::NaiveDate) -> db::Result<Names> {
    let rooms = db::calendar::rooms::list(&req.tx, None, true).await?;
    let staff = db::staff::directory::list(
        &req.tx,
        &db::staff::Query {
            q: None,
            kind: None,
            directory: None,
            active_on: None,
            limit: 500,
            offset: 0,
        },
        today,
    )
    .await?;
    Ok(Names {
        rooms: rooms.into_iter().map(|r| (r.id, r.name)).collect(),
        staff: staff.into_iter().map(|s| (s.id, s.name())).collect(),
    })
}

/// What a change asks for, in words.
fn summary_of(c: &ChangeRow, tr: Translator, fmt: &SchoolFormat, names: &Names) -> String {
    let room = |key: &str| {
        c.after_uuid(key)
            .and_then(|id| names.rooms.get(&id))
            .cloned()
    };
    let teacher = |key: &str| {
        c.after_uuid(key)
            .and_then(|id| names.staff.get(&id))
            .cloned()
    };
    let times = match (c.after_time("start_time"), c.after_time("end_time")) {
        (Some(s), Some(e)) => crate::schedule::span(fmt, s, e),
        _ => String::new(),
    };
    match c.kind {
        db::changes::Kind::Room => match room("room_id") {
            Some(r) => tr.t_args("changes-summary-room", &Args::new().str("room", r)),
            None => tr.t("changes-summary-room-none"),
        },
        db::changes::Kind::Time => {
            tr.t_args("changes-summary-time", &Args::new().str("time", times))
        }
        db::changes::Kind::Teacher => match teacher("teacher_id") {
            Some(t) => tr.t_args("changes-summary-teacher", &Args::new().str("name", t)),
            None => tr.t("changes-summary-teacher-none"),
        },
        db::changes::Kind::Cancel => tr.t("changes-summary-cancel"),
        db::changes::Kind::Restore => tr.t("changes-summary-restore"),
        db::changes::Kind::Add => tr.t_args(
            "changes-summary-add",
            &Args::new()
                .str("time", times)
                .str(
                    "room",
                    room("room_id").unwrap_or_else(|| tr.t("schedule-no-room")),
                )
                .str(
                    "name",
                    teacher("teacher_id").unwrap_or_else(|| tr.t("schedule-no-teacher")),
                ),
        ),
    }
}

fn change_view(
    c: &ChangeRow,
    tr: Translator,
    fmt: &SchoolFormat,
    names: &Names,
    root: &str,
) -> ChangeView {
    ChangeView {
        id: c.id.to_string(),
        label: match c.date {
            Some(d) => format!("{} · {}", c.group_label, fmt.date(d)),
            None => c.group_label.clone(),
        },
        summary: summary_of(c, tr, fmt, names),
        reason: tr.t_args(
            "changes-reason-line",
            &Args::new().str("reason", c.reason.clone()),
        ),
        kind: c.kind.as_str().to_string(),
        kind_label: tr.t(&format!("changes-kind-{}", c.kind.as_str())),
        discard_action: format!("{root}/changes/{}/discard", c.id),
    }
}

// ---------------------------------------------------------------------------------------------
// The list

#[derive(Template)]
#[template(path = "office/changes.html")]
#[allow(dead_code)]
struct ListPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    ops_tabs: Vec<Tab>,
    notice: Option<String>,
    problem: Option<String>,
    empty: bool,
    new_href: String,
    preview_action: String,
    changes: Vec<ChangeView>,
    exceptions: Vec<ExceptionDraftView>,
    calendar_href: String,
    publications_href: String,
    can_publish: bool,
}

async fn build_list(
    req: &Request<'_>,
    auth: &Auth,
    notice: Option<String>,
    problem: Option<String>,
) -> Result<ListPage, Problem> {
    let actor = &req.actor;
    let title = crate::page::translator_for_actor(actor).t("changes-title");
    let (tr, layout, shell) = chrome(req, auth, &title).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let internal = |e: db::Error| auth.internal(e);
    let today = db::timetable::today(req).await.map_err(internal)?;
    let names = load_names(req, today).await.map_err(internal)?;
    let root = office_root(actor);
    let drafts = db::changes::drafts::list(&req.tx, Some("draft"), 200, 0)
        .await
        .map_err(internal)?;
    let mut changes: Vec<ChangeView> = drafts
        .iter()
        .map(|c| change_view(c, tr, &fmt, &names, &root))
        .collect();
    changes.reverse();
    let programmes = db::calendar::programmes::list(&req.tx, true)
        .await
        .map_err(internal)?;
    let exception_rows = db::calendar::exceptions::list(&req.tx, Some("draft"), None, None)
        .await
        .map_err(internal)?;
    let exceptions: Vec<ExceptionDraftView> = exception_rows
        .iter()
        .map(|e| ExceptionDraftView {
            id: e.id.to_string(),
            label: e.label.clone(),
            range: tr.t_args(
                "calendar-range",
                &Args::new()
                    .str("from", fmt.date(e.starts_on))
                    .str("to", fmt.date(inclusive_end(e.ends_on))),
            ),
            kind: tr.t(&format!("calendar-kind-{}", e.kind)),
            programme: e
                .programme_id
                .and_then(|p| {
                    programmes
                        .iter()
                        .find(|q| q.id == p)
                        .map(|q| q.name.clone())
                })
                .unwrap_or_else(|| tr.t("calendar-all-programmes")),
            status_label: tr.t(&format!("calendar-status-{}", e.status)),
        })
        .collect();
    Ok(ListPage {
        layout,
        tr,
        shell,
        title: tr.t("changes-title"),
        no_actions: Vec::new(),
        back_href: format!("{root}/sessions"),
        ops_tabs: super::daily_ops_tabs(actor, tr, "sessions"),
        notice,
        problem,
        empty: changes.is_empty() && exceptions.is_empty(),
        new_href: format!("{root}/sessions/new"),
        preview_action: format!("{root}/changes/preview"),
        changes,
        exceptions,
        calendar_href: format!("{root}/calendar?tab=exceptions"),
        publications_href: format!("{root}/publications"),
        can_publish: may(actor, Action::PublishChanges),
    })
}

async fn list(
    auth: Auth,
    Extension(db): Extension<Db>,
    axum::extract::Query(query): axum::extract::Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::ViewDraftTimetable);
    let tr = crate::page::translator_for_actor(&req.actor);
    let notice = match query.get("notice").map(String::as_str) {
        Some("drafted") => Some(tr.t("changes-notice-drafted")),
        Some("discarded") => Some(tr.t("changes-notice-discarded")),
        _ => None,
    };
    let page = build_list(&req, &auth, notice, None).await?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn discard(
    auth: Auth,
    Path(params): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    let id = id_of(&params, "id", &auth)?;
    begin!(auth, db, conn, req, Action::ManageSessionChanges);
    let root = office_root(&req.actor);
    let tr = crate::page::translator_for_actor(&req.actor);
    match changes::discard(&req, id).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&format!("{root}/changes?notice=discarded")))
        }
        Err(failed) => {
            drop(req);
            let s = shown(failed, tr, &auth)?;
            let req = auth.begin(&mut conn).await?;
            let page = build_list(&req, &auth, None, Some(s.banner)).await?;
            Ok(no_store(render(s.status, &page, &HeaderMap::new())?))
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Preview and publish

#[derive(Template)]
#[template(path = "office/changes_preview.html")]
#[allow(dead_code)]
struct PreviewPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    back_href: String,
    problem: Option<String>,
    facts: Vec<Fact>,
    teachers: Vec<String>,
    groups: Vec<String>,
    items: Vec<PreviewItem>,
    sessions: Vec<Fact>,
    publish_action: String,
    session_change_ids: Vec<String>,
    exception_ids: Vec<String>,
}

pub struct PreviewItem {
    pub label: String,
    pub summary: String,
    pub reason: String,
    pub kind_label: String,
}

fn set_of(form: &Form) -> SetForm {
    SetForm {
        session_change_ids: form
            .all("session_change_ids")
            .iter()
            .map(|s| s.to_string())
            .collect(),
        calendar_exception_ids: form
            .all("calendar_exception_ids")
            .iter()
            .map(|s| s.to_string())
            .collect(),
    }
}

async fn preview(
    auth: Auth,
    Extension(db): Extension<Db>,
    RawQuery(raw): RawQuery,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::PublishChanges);
    let actor = req.actor.clone();
    let tr = crate::page::translator_for_actor(&actor);
    let fmt = SchoolFormat::new(&actor.school, tr);
    let root = office_root(&actor);
    let form = Form::parse(raw.unwrap_or_default().as_bytes());
    let set = set_of(&form);
    match changes::preview(&req, &set).await {
        Ok(applied) => {
            let today = db::timetable::today(&req)
                .await
                .map_err(|e| auth.internal(e))?;
            let names = load_names(&req, today)
                .await
                .map_err(|e| auth.internal(e))?;
            let (tr, layout, shell) = chrome(&req, &auth, &tr.t("changes-preview-title")).await?;
            let count = |n: i64| fmt.digits(&n.to_string());
            let mut items: Vec<PreviewItem> = applied
                .changes
                .iter()
                .map(|c| {
                    let v = change_view(c, tr, &fmt, &names, &root);
                    PreviewItem {
                        label: v.label,
                        summary: v.summary,
                        reason: v.reason,
                        kind_label: v.kind_label,
                    }
                })
                .collect();
            for e in &applied.exceptions {
                items.push(PreviewItem {
                    label: e.label.clone(),
                    summary: tr.t_args(
                        "calendar-range",
                        &Args::new()
                            .str("from", fmt.date(e.starts_on))
                            .str("to", fmt.date(inclusive_end(e.ends_on))),
                    ),
                    reason: String::new(),
                    kind_label: tr.t(&format!("calendar-kind-{}", e.kind)),
                });
            }
            let page = PreviewPage {
                layout,
                tr,
                shell,
                title: tr.t("changes-preview-title"),
                no_actions: Vec::new(),
                back_href: format!("{root}/changes"),
                problem: None,
                facts: vec![
                    Fact {
                        label: tr.t("changes-preview-period"),
                        value: tr.t_args(
                            "calendar-range",
                            &Args::new()
                                .str("from", fmt.date(applied.affected_from))
                                .str("to", fmt.date(inclusive_end(applied.affected_to))),
                        ),
                        ltr: false,
                    },
                    Fact {
                        label: tr.t("timetable-preview-students"),
                        value: count(applied.students),
                        ltr: false,
                    },
                    Fact {
                        label: tr.t("timetable-preview-guardians"),
                        value: count(applied.guardians),
                        ltr: false,
                    },
                ],
                teachers: applied.teachers.iter().map(|t| t.name.clone()).collect(),
                groups: applied.groups.iter().map(|g| g.name.clone()).collect(),
                items,
                sessions: vec![
                    Fact {
                        label: tr.t("changes-preview-updated"),
                        value: count(applied.sessions.updated),
                        ltr: false,
                    },
                    Fact {
                        label: tr.t("changes-preview-cancelled"),
                        value: count(applied.sessions.cancelled),
                        ltr: false,
                    },
                    Fact {
                        label: tr.t("changes-preview-created"),
                        value: count(applied.sessions.created),
                        ltr: false,
                    },
                ],
                publish_action: format!("{root}/changes/publish"),
                session_change_ids: set.session_change_ids.clone(),
                exception_ids: set.calendar_exception_ids.clone(),
            };
            Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
        }
        Err(failed) => {
            drop(req);
            let s = shown(failed, tr, &auth)?;
            let req = auth.begin(&mut conn).await?;
            let page = build_list(&req, &auth, None, Some(s.banner)).await?;
            Ok(no_store(render(s.status, &page, &HeaderMap::new())?))
        }
    }
}

async fn publish(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Extension(queue): Extension<TimetableQueue>,
    body: Bytes,
) -> Result<Response, Problem> {
    begin!(auth, db, conn, req, Action::PublishChanges);
    let root = office_root(&req.actor);
    let tr = crate::page::translator_for_actor(&req.actor);
    let form = Form::parse(&body);
    let set = set_of(&form);
    match changes::publish(req, queue.as_ref(), uuid_v7((config.now_ms)()), &set).await {
        Ok(done) => Ok(see_other(&format!(
            "{root}/publications/{}?notice=changes-published",
            done.publication.id
        ))),
        Err(failed) => {
            let s = shown(failed, tr, &auth)?;
            let req = auth.begin(&mut conn).await?;
            let page = build_list(&req, &auth, None, Some(s.banner)).await?;
            Ok(no_store(render(s.status, &page, &HeaderMap::new())?))
        }
    }
}
