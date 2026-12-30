//! Generating a month's charges from a fee schedule (006 T017; FR-003; research R7).
//!
//! `GET …/generate?schedule=&month=` shows the preview: each student with their payer on the first of
//! the month, the amount and the due date, marked `new`, `already_charged` or `no_payer`, and the
//! preview's hash in a hidden field. `POST …/generate` posts it; if the preview changed since, the
//! database refuses (`preview_changed`) and the page shows the new preview with a notice.

use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::Query;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use chrono::NaiveDate;
use db::context::Request;
use db::tuition::{TuitionError, reads, writes};
use domain::Action;
use i18n::Translator;
use uuid::Uuid;

use super::{Frame, Money, base, frame, guard, month_value, parse_month};
use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::tuition;
use crate::ui::{Cell, Column, TableRow};
use crate::ui_forms::Choice;
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    Router::new().route("/s/{slug}/{role}/finance/tuition/generate", get(show).post(post))
}

#[derive(Template)]
#[template(path = "finance/generate.html")]
#[allow(dead_code)]
struct GeneratePage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    f: Frame,
    action: String,
    missing: Option<crate::setup::Missing>,
    schedules: Vec<Choice>,
    schedule: String,
    month: String,
    /// Shown once a schedule and a month are chosen.
    preview: bool,
    columns: Vec<Column>,
    rows: Vec<TableRow>,
    hash: String,
    /// Empty when nothing is new: then there is nothing to post.
    confirm_label: String,
    /// How many are added and for how much, and how many are left out for want of a payer.
    sum_text: String,
    skipped_text: String,
}

async fn respond(req: &Request<'_>, auth: &Auth, schedule: Option<Uuid>, month: Option<NaiveDate>, notice: Option<String>, problem: Option<&str>, status: StatusCode) -> Result<Response, Problem> {
    let b = base(&req.actor);
    let (layout, shell, mut f) = frame(req, auth, "tuition-generate-title", "", Some(format!("{b}/schedules"))).await?;
    let tr = f.tr;
    f.notice = notice;
    f.problem = problem.map(|k| tr.t(k));
    let money = Money::of(&req.actor, tr);
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let list = reads::schedules(&req.tx).await.map_err(|e| auth.internal(e))?;
    let mut schedules = vec![Choice::new("", tr.t("tuition-schedule-pick"))];
    schedules.extend(list.iter().map(|s| Choice::new(s.id.to_string(), s.name.clone())));
    let (mut rows, mut hash, mut new_count, mut new_sum, mut skipped) = (Vec::new(), String::new(), 0, 0, 0);
    let students = crate::school_host::school_path(&req.actor.school.slug, format_args!("/{}/students", req.actor.role.as_str()));
    let preview = matches!((schedule, month), (Some(s), Some(_)) if list.iter().any(|l| l.id == s));
    if let (true, Some(s), Some(m)) = (preview, schedule, month) {
        let (list, h) = reads::preview(&req.tx, s, m).await.map_err(|e| auth.problem(tuition::problem(&e)))?;
        hash = h;
        new_count = list.iter().filter(|r| r.state == "new").count();
        new_sum = list.iter().filter(|r| r.state == "new").map(|r| r.amount).sum::<i64>();
        skipped = list.iter().filter(|r| r.state == "no_payer").count();
        rows = list
            .iter()
            .map(|r| TableRow {
                cells: vec![
                    if r.state == "no_payer" {
                        Cell::link(r.student_name.clone(), format!("{students}/{}?tab=guardians", r.student_id))
                    } else {
                        Cell::plain(r.student_name.clone())
                    },
                    Cell { text: r.payer_name.clone().unwrap_or_default(), ..Cell::default() },
                    Cell { text: money.show(r.amount), ltr: true, ..Cell::default() },
                    Cell { text: fmt.date(r.due_on), ..Cell::default() },
                    Cell {
                        chip_kind: if r.state == "new" { "present" } else { "neutral" }.into(),
                        chip_label: tr.t(&format!("tuition-preview-{}", r.state.replace('_', "-"))),
                        ..Cell::default()
                    },
                ],
                testid: format!("preview-{}", r.student_id),
                state: r.state.clone(),
                ..TableRow::default()
            })
            .collect();
    }
    let page = GeneratePage {
        layout,
        tr,
        shell,
        action: format!("{b}/generate"),
        missing: list.is_empty().then(|| crate::setup::missing(&req.actor, tr, crate::setup::Needs::FeeSchedule)),
        schedules,
        schedule: schedule.map(|s| s.to_string()).unwrap_or_default(),
        month: month.map(month_value).unwrap_or_default(),
        preview,
        columns: ["tuition-student", "tuition-payer", "tuition-amount", "tuition-due-on", "tuition-filter-status"]
            .iter()
            .enumerate()
            .map(|(i, k)| Column { label: tr.t(k), numeric: i == 2, ..Column::default() })
            .collect(),
        rows,
        hash,
        confirm_label: if new_count > 0 {
            tr.t_args("tuition-generate-confirm", &i18n::Args::new().num("count", new_count as i64))
        } else {
            String::new()
        },
        sum_text: if new_count > 0 {
            tr.t_args("tuition-generate-sum", &i18n::Args::new().num("count", new_count as i64).str("amount", money.show(new_sum)))
        } else {
            String::new()
        },
        skipped_text: if skipped > 0 { tr.t_args("tuition-generate-skipped", &i18n::Args::new().num("count", skipped as i64)) } else { String::new() },
        f,
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn show(auth: Auth, Extension(db): Extension<Db>, Query(q): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    let schedule = q.get("schedule").and_then(|s| s.parse().ok());
    let today = req.actor.school.today;
    let month = q.get("month").and_then(|m| parse_month(m)).or_else(|| chrono::Datelike::with_day(&today, 1));
    let tr = crate::page::translator_for_actor(&req.actor);
    let number = |k: &str| q.get(k).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
    let notice = (q.get("notice").map(String::as_str) == Some("posted"))
        .then(|| tr.t_args("tuition-notice-posted", &i18n::Args::new().num("count", number("count")).str("amount", Money::of(&req.actor, tr).show(number("total")))));
    respond(&req, &auth, schedule, month, notice, None, StatusCode::OK).await
}

async fn post(auth: Auth, Extension(db): Extension<Db>, body: Bytes) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    guard(&auth, &req.actor, Action::RecordTuition)?;
    let form = Form::parse(&body);
    let (Some(schedule), Some(month)) = (form.text("schedule").parse::<Uuid>().ok(), parse_month(&form.text("month"))) else {
        return respond(&req, &auth, None, None, None, Some("problem-validation-failed"), StatusCode::UNPROCESSABLE_ENTITY).await;
    };
    // The hash ties these rows to what is posted: a changed preview is refused below.
    let total: i64 = reads::preview(&req.tx, schedule, month).await.map_err(|e| auth.problem(tuition::problem(&e)))?.0.iter().filter(|r| r.state == "new").map(|r| r.amount).sum();
    match writes::post_charges(&req, schedule, month, &form.text("hash")).await {
        Ok(count) => {
            let to = format!("{}/generate?schedule={schedule}&month={}&notice=posted&count={count}&total={total}", base(&req.actor), month_value(month));
            req.commit().await.map_err(|e| auth.internal(e))?;
            Ok(see_other(&to))
        }
        Err(TuitionError::Rule(code)) if code == "preview_changed" => {
            // The failed call aborted the transaction: read the new preview in a fresh one.
            req.rollback().await.map_err(|e| auth.internal(e))?;
            let req = auth.begin(&mut conn).await?;
            respond(&req, &auth, Some(schedule), Some(month), None, Some("problem-preview-changed"), StatusCode::CONFLICT).await
        }
        Err(e) => Err(auth.problem(tuition::problem(&e))),
    }
}
