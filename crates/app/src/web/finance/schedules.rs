//! Fee schedules (006 T016; FR-003; web-routes.md): list, add and archive. A schedule targets one
//! programme or one group (data-model.md `fee_schedules.programme_id`/`fee_schedules.group_id`), with
//! its monthly amount (`fee_schedules.amount`) and day of the month it falls due (`fee_schedules.due_day`).

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::context::Request;
use db::tuition::{reads, writes};
use domain::Action;
use i18n::Translator;
use uuid::Uuid;

use super::{Frame, Money, base, frame, guard};
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::tuition::{self, FieldErrors};
use crate::ui::{Cell, Column, TableRow};
use crate::ui_forms::Choice;
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    Router::new()
        .route(
            "/s/{slug}/{role}/finance/tuition/schedules",
            get(list).post(add),
        )
        .route(
            "/s/{slug}/{role}/finance/tuition/schedules/{id}/archive",
            post(archive),
        )
}

#[derive(Template)]
#[template(path = "finance/schedules.html")]
#[allow(dead_code)]
struct SchedulesPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    f: Frame,
    columns: Vec<Column>,
    rows: Vec<TableRow>,
    archives: Vec<(String, String, String)>,
    can_write: bool,
    action: String,
    targets: Vec<Choice>,
    form: Values,
    errors: HashMap<&'static str, String>,
    open: bool,
}

#[derive(Default)]
struct Values {
    name: String,
    amount: String,
    due_day: String,
    target: String,
}

async fn respond(
    req: &Request<'_>,
    auth: &Auth,
    notice: Option<&str>,
    form: Values,
    errors: FieldErrors,
    status: StatusCode,
) -> Result<Response, Problem> {
    let (layout, shell, mut f) =
        frame(req, auth, "tuition-schedules-title", "schedules", None).await?;
    let tr = f.tr;
    let money = Money::of(&req.actor, tr);
    let list = reads::schedules(&req.tx)
        .await
        .map_err(|e| auth.internal(e))?;
    let targets = reads::schedule_targets(&req.tx)
        .await
        .map_err(|e| auth.internal(e))?;
    let target_name = |id: Option<Uuid>| {
        targets
            .iter()
            .find(|t| Some(t.id) == id)
            .map(|t| t.name.clone())
            .unwrap_or_default()
    };
    let b = base(&req.actor);
    let can_write = crate::page::may(&req.actor, Action::RecordTuition);
    let rows = list
        .iter()
        .map(|s| TableRow {
            cells: vec![
                Cell {
                    text: s.name.clone(),
                    ..Cell::default()
                },
                Cell {
                    text: target_name(s.group_id.or(s.programme_id)),
                    ..Cell::default()
                },
                Cell {
                    text: money.show(s.amount),
                    ltr: true,
                    ..Cell::default()
                },
                Cell {
                    text: tr.t_args(
                        "tuition-due-day",
                        &i18n::Args::new().num("day", i64::from(s.due_day)),
                    ),
                    ..Cell::default()
                },
                Cell {
                    text: tr.t("tuition-generate-title"),
                    href: if can_write {
                        format!("{b}/generate?schedule={}", s.id)
                    } else {
                        String::new()
                    },
                    ..Cell::default()
                },
            ],
            testid: format!("schedule-{}", s.id),
            ..TableRow::default()
        })
        .collect();
    let archives = list
        .iter()
        .map(|s| {
            (
                format!("archive-{}", s.id),
                format!("{b}/schedules/{}/archive", s.id),
                s.name.clone(),
            )
        })
        .collect();
    f.notice = notice.map(|k| tr.t(k));
    if !errors.is_empty() {
        f.problem = Some(tr.t("problem-validation-failed"));
    }
    let mut choices = vec![Choice::new("", tr.t("tuition-schedule-target-pick"))];
    choices.extend(targets.iter().map(|t| {
        let kind = if t.is_group { "g" } else { "p" };
        let label = tr.t(if t.is_group {
            "tuition-schedule-target-group"
        } else {
            "tuition-schedule-target-programme"
        });
        Choice::new(format!("{kind}:{}", t.id), format!("{label}: {}", t.name))
    }));
    let page = SchedulesPage {
        layout,
        tr,
        shell,
        columns: [
            "tuition-schedule-name",
            "tuition-schedule-target",
            "tuition-amount",
            "tuition-due-day-label",
            "",
        ]
        .iter()
        .enumerate()
        .map(|(i, k)| Column {
            label: if k.is_empty() { String::new() } else { tr.t(k) },
            numeric: i == 2,
            ..Column::default()
        })
        .collect(),
        rows,
        archives,
        can_write,
        action: format!("{b}/schedules"),
        targets: choices,
        open: !errors.is_empty(),
        errors: errors.0.iter().map(|(k, v)| (*k, tr.t(v))).collect(),
        form,
        f,
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn list(
    auth: Auth,
    Extension(db): Extension<Db>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::ViewTuition)?;
    let notice = match q.get("notice").map(String::as_str) {
        Some("saved") => Some("tuition-notice-schedule-saved"),
        Some("archived") => Some("tuition-notice-schedule-archived"),
        _ => None,
    };
    respond(
        &req,
        &auth,
        notice,
        Values::default(),
        FieldErrors::default(),
        StatusCode::OK,
    )
    .await
}

async fn add(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    let form = Form::parse(&body);
    let values = Values {
        name: form.text("name"),
        amount: form.text("amount"),
        due_day: form.text("due_day"),
        target: form.text("target"),
    };
    let mut errors = FieldErrors::default();
    let money = Money::of(&req.actor, crate::page::translator_for_actor(&req.actor));
    let amount = tuition::amount(&values.amount, money.minor_units, "amount", &mut errors);
    let name_len = values.name.chars().count();
    if !(1..=80).contains(&name_len) {
        errors.put("name", "tuition-error-name");
    }
    let due_day = values
        .due_day
        .parse::<i16>()
        .ok()
        .filter(|d| (1..=28).contains(d));
    if due_day.is_none() {
        errors.put("due_day", "tuition-error-due-day");
    }
    let target = values
        .target
        .split_once(':')
        .and_then(|(k, id)| Some((k == "g", id.parse::<Uuid>().ok()?)));
    if target.is_none() {
        errors.put("target", "tuition-error-target");
    }
    let (Some(amount), Some(due_day), Some((is_group, target)), true) =
        (amount, due_day, target, errors.is_empty())
    else {
        return respond(
            &req,
            &auth,
            None,
            values,
            errors,
            StatusCode::UNPROCESSABLE_ENTITY,
        )
        .await;
    };
    let new = writes::NewSchedule {
        id: uuid_v7((config.now_ms)()),
        name: &values.name,
        amount,
        due_day,
        programme_id: (!is_group).then_some(target),
        group_id: is_group.then_some(target),
    };
    match writes::create_schedule(&req, &new).await {
        Ok(()) => {
            let to = format!("{}/schedules?notice=saved", base(&req.actor));
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&to))
        }
        Err(e) => match tuition::field_of(&e) {
            // A target outside the school fails the foreign key: the picker's value was not one of ours.
            Some(_) => {
                errors.put("target", "tuition-error-target");
                respond(
                    &req,
                    &auth,
                    None,
                    values,
                    errors,
                    StatusCode::UNPROCESSABLE_ENTITY,
                )
                .await
            }
            None => Err(auth.problem(tuition::problem(&e))),
        },
    }
}

async fn archive(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path((_, _, id)): Path<(String, String, Uuid)>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    writes::archive_schedule(&req, id)
        .await
        .map_err(|e| auth.problem(tuition::problem(&e)))?;
    let to = format!("{}/schedules?notice=archived", base(&req.actor));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}
