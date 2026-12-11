//! Office outstanding registers & remind handler (feature 004 US4 T116, US7 T148; web-routes.md).

use std::collections::HashMap;

use askama::Template;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{Duration, NaiveDate};
use db::registers::{self, Refusal};
use domain::attendance::Scope;
use domain::{Action, Resource};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::school_host::school_path;
use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::ui::{HeaderAction, Tab};
use crate::web::attendance_ui::{allow_action, now_utc, private_no_store, school_today};
use crate::web::students::common::{chrome, home_path};
use crate::web::{render, see_other};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/registers/outstanding", get(show))
        .route("/s/{slug}/{role}/sessions/{sessionId}/register/remind", post(remind))
}

struct OutstandingRow {
    group_label: String,
    scope_label: String,
    date_label: String,
    time_label: String,
    teacher_name: String,
    teacher_href: Option<String>,
    cover: bool,
    overdue: bool,
    status_label: String,
    register_href: String,
    remind_href: String,
}

#[derive(Template)]
#[template(path = "attendance/office/outstanding.html")]
struct OutstandingPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    tabs: Vec<Tab>,
    back_href: String,
    notice: Option<String>,
    problem: Option<String>,
    action: String,
    from_input: String,
    to_input: String,
    prev_days_href: String,
    prev_days_label: String,
    totals_line: String,
    items: Vec<OutstandingRow>,
}

async fn show(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(query): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    if !req.actor.role.is_office() {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let now = now_utc(&config);
    let today = school_today(&req.actor, now);
    let from = query
        .get("from")
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        .unwrap_or(today);
    let to = query
        .get("to")
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        .filter(|t| *t > from)
        .unwrap_or_else(|| from + Duration::days(1));
    let group_id = query.get("group").and_then(|s| Uuid::parse_str(s).ok());
    let staff_id = query.get("teacher").and_then(|s| Uuid::parse_str(s).ok());

    let tr = crate::page::translator_for_actor(&req.actor);
    let title = tr.t("outstanding-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
    let page_data = registers::outstanding(&req.tx, from, to, group_id, staff_id, now, 100, 0)
        .await
        .map_err(|e| auth.internal(e))?;

    let items = page_data
        .items
        .iter()
        .map(|i| OutstandingRow {
            group_label: i.session.group_label.clone(),
            scope_label: tr.t(if i.scope == Scope::Day { "register-scope-day" } else { "register-scope-session" }),
            date_label: fmt.date(i.session.session_date),
            time_label: format!("{}-{}", i.session.start_time.format("%H:%M"), i.session.end_time.format("%H:%M")),
            teacher_name: i.teacher_name.clone(),
            teacher_href: i.teacher_id.map(|id| crate::web::office::staff::profile_path(&req.actor, id)),
            cover: i.cover,
            overdue: i.overdue,
            status_label: tr.t(i.status.message_key()),
            register_href: format!("{root}/sessions/{}/register", i.session.id),
            remind_href: format!("{root}/sessions/{}/register/remind", i.session.id),
        })
        .collect();

    let prev_from = today - Duration::days(10);
    let prev_to = today + Duration::days(1);
    let totals_line = tr.t_args(
        "outstanding-totals",
        &Args::new()
            .str("on_time", fmt.digits(&page_data.submitted_on_time_total.to_string()))
            .str("expected", fmt.digits(&page_data.expected_total.to_string())),
    );
    let notice = query.get("notice").map(|k| tr.t(k));
    let problem = query.get("problem").map(|k| tr.t(k));
    let page = OutstandingPage {
        layout,
        tr,
        shell,
        title,
        no_actions: Vec::new(),
        tabs: crate::web::office::daily_ops_tabs(&req.actor, tr, "outstanding"),
        back_href: home_path(&req.actor),
        notice,
        problem,
        action: format!("{root}/registers/outstanding"),
        from_input: from.to_string(),
        to_input: to.to_string(),
        prev_days_href: format!("{root}/registers/outstanding?from={prev_from}&to={prev_to}"),
        prev_days_label: fmt.date(prev_from),
        totals_line,
        items,
    };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
}

async fn remind(
    auth: Auth,
    State(config): State<Config>,
    Path(params): Path<HashMap<String, String>>,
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
    if !allow_action(&req, Action::RemindTeacher, &Resource::Session { school_id: req.actor.school_id, session_id }, today).await {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let root = school_path(&req.actor.school.slug, format_args!("/{}", req.actor.role.as_str()));
    // The director home posts with htmx and stays where it is (012 FR-048): same reminder and audit,
    // answered by a toast instead of a redirect.
    let in_place = headers.contains_key("hx-request") && !headers.contains_key("hx-boosted");
    let tr = crate::page::translator_for_actor(&req.actor);
    let toast = |key: &str| {
        let mut reply = StatusCode::NO_CONTENT.into_response();
        reply.headers_mut().insert("hx-trigger", crate::web::office::timetable::toast(&tr.t(key)));
        Ok(private_no_store(reply))
    };
    match registers::remind(&req, session_id, uuid_v7((config.now_ms)()), now).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            if in_place {
                return toast("outstanding-reminded-toast");
            }
            Ok(private_no_store(see_other(&format!("{root}/registers/outstanding?notice=outstanding-reminded-toast"))))
        }
        Err(Refusal::RateLimited(_)) if in_place => toast("problem-rate-limited"),
        // The register arrived after the home was loaded.
        Err(Refusal::RegisterSubmitted(_)) if in_place => toast("home-remind-submitted"),
        Err(Refusal::RateLimited(_)) => Ok(private_no_store(see_other(&format!(
            "{root}/registers/outstanding?problem=problem-rate-limited"
        )))),
        Err(r) => Err(crate::api::registers::map_register_refusal(r, &auth)),
    }
}
