//! A group's exercises and hand-ins (feature 029, slice 4; FR-026, FR-027). The assigned teacher writes;
//! the office reads. Forms work without JavaScript.

use std::collections::{HashMap, HashSet};

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::context::Request;
use db::progress::{self, Exercise};
use domain::{Action, Resource};
use i18n::Translator;
use uuid::Uuid;

use super::reason_ok;
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::ui::{Cell, Column, HeaderAction, TableRow};
use crate::ui_forms::DateCfg;
use crate::web::attendance_ui::allow_action;
use crate::web::students::common::{chrome, date_cfg};
use crate::web::{no_store, render, see_other};

const MAX_TITLE: usize = 120;
const MAX_SUBJECT: usize = 60;

pub(super) fn routes() -> Router<Config> {
    let base = "/s/{slug}/{role}/groups/{id}/exercises";
    Router::new()
        .route(base, get(page).post(create))
        .route(&format!("{base}/{{exercise}}/handins"), post(record))
        .route(
            &format!("{base}/{{exercise}}/handins/{{student}}/undo"),
            post(undo),
        )
        .route(&format!("{base}/{{exercise}}/withdraw"), post(withdraw))
}

struct Pupil {
    id: Uuid,
    name: String,
}

struct Shown {
    title: String,
    subject: String,
    due: String,
    handins_action: String,
    withdraw_action: String,
    missing: Vec<Pupil>,
    received: Vec<Pupil>,
}

#[derive(Default)]
struct Typed {
    title: String,
    subject: String,
    due: String,
}

#[derive(Template)]
#[template(path = "progress/exercises.html")]
#[allow(dead_code)]
struct ExercisesPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    actions: Vec<HeaderAction>,
    back_href: String,
    page_href: String,
    notice: Option<String>,
    can_record: bool,
    columns: Vec<Column>,
    rows: Vec<TableRow>,
    selected: Option<Shown>,
    typed: Typed,
    date_cfg: DateCfg,
    /// The message under each refused field, empty when accepted.
    title_error: String,
    subject_error: String,
    due_error: String,
    open: bool,
}

/// The group of the address, for a reader or (`write`) its assigned teacher.
async fn group_for(
    req: &Request<'_>,
    auth: &Auth,
    params: &HashMap<String, String>,
    write: bool,
) -> Result<Uuid, Problem> {
    let group = params
        .get("id")
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let action = if write {
        Action::RecordProgress
    } else {
        Action::ViewProgress
    };
    let resource = Resource::Group {
        school_id: req.actor.school_id,
        group_id: group,
    };
    if !allow_action(req, action, &resource, req.actor.school.today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    Ok(group)
}

fn id_of(auth: &Auth, params: &HashMap<String, String>, name: &str) -> Result<Uuid, Problem> {
    params
        .get(name)
        .and_then(|p| Uuid::parse_str(p).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

fn base_of(req: &Request<'_>, group: Uuid) -> String {
    school_path(
        &req.actor.school.slug,
        format_args!("/{}/groups/{group}/exercises", req.actor.role.as_str()),
    )
}

/// Refused fields of the new-exercise form, with what was typed.
type Refused = (Typed, [bool; 3]);

async fn respond(
    req: &Request<'_>,
    auth: &Auth,
    group: Uuid,
    query: &HashMap<String, String>,
    refused: Option<Refused>,
) -> Result<Response, Problem> {
    let actor = &req.actor;
    let today = actor.school.today;
    let row = db::groups::get(&req.tx, group, today)
        .await
        .map_err(|e| auth.internal(e))?
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let (tr, layout, shell) = chrome(req, auth, &row.label).await?;
    let fmt = SchoolFormat::new(&actor.school, tr);
    let can_record = allow_action(
        req,
        Action::RecordProgress,
        &Resource::Group {
            school_id: actor.school_id,
            group_id: group,
        },
        today,
    )
    .await;
    // shortcut: the newest 100 are listed; page them when a group sets more.
    let exercises: Vec<Exercise> = progress::exercises(&req.tx, group)
        .await
        .map_err(|e| auth.internal(e))?
        .into_iter()
        .take(100)
        .collect();
    let page_href = base_of(req, group);
    let asked = query.get("exercise").and_then(|e| Uuid::parse_str(e).ok());
    let selected = match exercises.iter().find(|e| Some(e.root_id) == asked) {
        None => None,
        Some(e) => {
            // The pupils who were in the group on the due date.
            let roster = db::groups::roster(&req.tx, group, e.due_on)
                .await
                .map_err(|err| auth.internal(err))?;
            let got: HashSet<Uuid> = progress::received(&req.tx, e.root_id)
                .await
                .map_err(|err| auth.internal(err))?
                .into_iter()
                .collect();
            let (received, missing) = roster
                .into_iter()
                .map(|p| Pupil {
                    id: p.student_id,
                    name: p.name,
                })
                .partition(|p| got.contains(&p.id));
            Some(Shown {
                title: e.title.clone(),
                subject: e.subject.clone(),
                due: fmt.date(e.due_on),
                handins_action: format!("{page_href}/{}/handins", e.root_id),
                withdraw_action: format!("{page_href}/{}/withdraw", e.root_id),
                missing,
                received,
            })
        }
    };
    let rows = exercises
        .iter()
        .map(|e| TableRow {
            cells: vec![
                Cell::link(
                    e.title.clone(),
                    format!("{page_href}?exercise={}", e.root_id),
                ),
                Cell::plain(e.subject.clone()),
                Cell::plain(fmt.date(e.due_on)),
            ],
            ..TableRow::default()
        })
        .collect();
    let status = if refused.is_some() {
        StatusCode::UNPROCESSABLE_ENTITY
    } else {
        StatusCode::OK
    };
    let open = refused.is_some();
    let (typed, bad) = refused.unwrap_or_else(|| {
        (
            Typed {
                due: today.to_string(),
                ..Typed::default()
            },
            [false; 3],
        )
    });
    let error = |bad: bool, key: &str| if bad { tr.t(key) } else { String::new() };
    let page = ExercisesPage {
        layout,
        tr,
        shell,
        title: row.label.clone(),
        actions: Vec::new(),
        back_href: match selected {
            Some(_) => page_href.clone(),
            None => school_path(
                &actor.school.slug,
                format_args!("/{}/groups/{group}/progress", actor.role.as_str()),
            ),
        },
        notice: query.get("saved").map(|_| tr.t("progress-notice-homework")),
        can_record,
        columns: ["progress-exercise", "progress-subject", "progress-due"]
            .map(|k| Column {
                label: tr.t(k),
                ..Column::default()
            })
            .to_vec(),
        rows,
        selected,
        title_error: error(bad[0], "progress-error-exercise-title"),
        subject_error: error(bad[1], "progress-error-subject"),
        due_error: error(bad[2], "progress-error-due"),
        typed,
        date_cfg: date_cfg(actor, tr),
        page_href,
        open,
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn page(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let group = group_for(&req, &auth, &params, false).await?;
    respond(&req, &auth, group, &query, None).await
}

async fn create(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let group = group_for(&req, &auth, &params, true).await?;
    let form = Form::parse(&body);
    let typed = Typed {
        title: form.text("title"),
        subject: form.text("subject"),
        due: form.text("due"),
    };
    let fits = |text: &str, max: usize| !text.is_empty() && text.chars().count() <= max;
    let due = typed.due.parse::<NaiveDate>().ok();
    let bad = [
        !fits(&typed.title, MAX_TITLE),
        !fits(&typed.subject, MAX_SUBJECT),
        due.is_none(),
    ];
    let Some(due) = due.filter(|_| bad == [false; 3]) else {
        return respond(&req, &auth, group, &HashMap::new(), Some((typed, bad))).await;
    };
    progress::create(
        &req,
        uuid_v7((config.now_ms)()),
        group,
        &typed.title,
        &typed.subject,
        due,
    )
    .await
    .map_err(|e| auth.internal(e))?;
    let to = format!("{}?saved=1", base_of(&req, group));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}

async fn record(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let group = group_for(&req, &auth, &params, true).await?;
    let exercise = id_of(&auth, &params, "exercise")?;
    // shortcut: one insert per ticked pupil; batch when a group outgrows the Worker's subrequest limit.
    for student in Form::parse(&body)
        .all("student")
        .into_iter()
        .filter_map(|s| Uuid::parse_str(s).ok())
        .take(40)
    {
        progress::hand_in(
            &req,
            uuid_v7((config.now_ms)()),
            group,
            exercise,
            student,
            None,
        )
        .await
        .map_err(|e| auth.internal(e))?;
    }
    let to = format!("{}?exercise={exercise}&saved=1", base_of(&req, group));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}

async fn undo(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let group = group_for(&req, &auth, &params, true).await?;
    let (exercise, student) = (
        id_of(&auth, &params, "exercise")?,
        id_of(&auth, &params, "student")?,
    );
    let reason = Form::parse(&body).text("reason");
    if !reason_ok(&reason) {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
    progress::hand_in(
        &req,
        uuid_v7((config.now_ms)()),
        group,
        exercise,
        student,
        Some(&reason),
    )
    .await
    .map_err(|e| auth.internal(e))?;
    let to = format!("{}?exercise={exercise}&saved=1", base_of(&req, group));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}

async fn withdraw(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(params): Path<HashMap<String, String>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let group = group_for(&req, &auth, &params, true).await?;
    let exercise = id_of(&auth, &params, "exercise")?;
    let reason = Form::parse(&body).text("reason");
    if !reason_ok(&reason) {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    }
    if !progress::withdraw(&req, uuid_v7((config.now_ms)()), group, exercise, &reason)
        .await
        .map_err(|e| auth.internal(e))?
    {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let to = format!("{}?saved=1", base_of(&req, group));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}
