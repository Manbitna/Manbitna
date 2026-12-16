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
use domain::{Action, Resource};
use i18n::{Args, Translator};
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::ui::{HeaderAction, Tab};
use crate::web::attendance_ui::{allow_action, now_utc, private_no_store, school_today};
use crate::web::students::common::chrome;
use crate::web::{render, see_other};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/registers/outstanding", get(show))
        .route(
            "/s/{slug}/{role}/sessions/{sessionId}/register/remind",
            post(remind),
        )
}

struct OutstandingRow {
    session_id: String,
    group_label: String,
    date_label: String,
    time_label: String,
    teacher_name: String,
    teacher_href: Option<String>,
    cover: bool,
    status_label: String,
    register_href: String,
    /// "تم التذكير" and when, once a reminder was accepted for this register (FR-004).
    reminded: String,
    dialog_id: String,
    remind_href: String,
    /// What the review shows before sending: the register the message is about.
    message: String,
}

/// A range chip above the list: today, the last seven days, or a chosen period.
struct RangeChip {
    label: String,
    href: String,
    current: bool,
}

#[derive(Template)]
#[template(path = "attendance/office/outstanding.html")]
struct OutstandingPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    no_actions: Vec<HeaderAction>,
    sub: String,
    tabs: Vec<Tab>,
    notice: Option<String>,
    problem: Option<String>,
    action: String,
    from_input: String,
    through_input: String,
    chips: Vec<RangeChip>,
    range_label: String,
    total_line: String,
    reminded_line: String,
    all_done: bool,
    group_value: String,
    teacher_value: String,
    items: Vec<OutstandingRow>,
}

/// The longest period the list reads in one request.
const MAX_DAYS: i64 = 62;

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
    let tr = crate::page::translator_for_actor(&req.actor);
    let date = |key: &str| {
        query
            .get(key)
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
    };
    // The period (FR-004): `range=today`, a chosen `from` with `through` (inclusive) or `to` (exclusive), or
    // by default the window the home and Today count in (`schedule::overdue_window`).
    let (default_from, default_to) = crate::schedule::overdue_window(today);
    let custom = date("from").is_some();
    let (from, to, bad_range) = if query.get("range").is_some_and(|r| r == "today") {
        (today, today + Duration::days(1), false)
    } else if let Some(from) = date("from") {
        let to = date("through")
            .map(|t| t + Duration::days(1))
            .or_else(|| date("to"))
            .unwrap_or(from + Duration::days(1));
        if to > from && (to - from).num_days() <= MAX_DAYS {
            (from, to, false)
        } else {
            (default_from, default_to, true)
        }
    } else {
        (default_from, default_to, false)
    };
    let group_id = query.get("group").and_then(|s| Uuid::parse_str(s).ok());
    let staff_id = query.get("teacher").and_then(|s| Uuid::parse_str(s).ok());

    let title = tr.t("outstanding-title");
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let root = school_path(
        &req.actor.school.slug,
        format_args!("/{}", req.actor.role.as_str()),
    );
    let page_data = registers::overdue(&req.tx, from, to, group_id, staff_id, now, 100, 0)
        .await
        .map_err(|e| auth.internal(e))?;
    let through = to - Duration::days(1);
    let here = format!(
        "{root}/registers/outstanding?from={from}&to={to}{}{}",
        group_id.map(|g| format!("&group={g}")).unwrap_or_default(),
        staff_id
            .map(|t| format!("&teacher={t}"))
            .unwrap_or_default()
    );
    let ret = crate::forms::url_encode(&here);

    let items = page_data
        .items
        .iter()
        .map(|i| {
            let reminded = i
                .last_reminded_at
                .map(|at| {
                    tr.t_args(
                        "outstanding-reminded-at",
                        &Args::new().str("when", fmt.datetime(at)),
                    )
                })
                .unwrap_or_default();
            OutstandingRow {
                session_id: i.session.id.to_string(),
                group_label: i.session.group_label.clone(),
                date_label: fmt.date(i.session.session_date),
                time_label: fmt.digits(&format!(
                    "{}-{}",
                    i.session.start_time.format("%H:%M"),
                    i.session.end_time.format("%H:%M")
                )),
                teacher_name: i.teacher_name.clone(),
                teacher_href: i
                    .teacher_id
                    .map(|id| crate::web::office::staff::profile_path(&req.actor, id)),
                cover: i.cover,
                status_label: tr.t(i.status.message_key()),
                register_href: crate::page::with_return(
                    &format!("{root}/sessions/{}/register", i.session.id),
                    &here,
                ),
                reminded,
                dialog_id: format!("remind-{}", i.session.id),
                remind_href: format!("{root}/sessions/{}/register/remind?ret={ret}", i.session.id),
                message: tr.t_args(
                    "inbox-att-register-reminder",
                    &Args::new()
                        .str("group", i.session.group_label.clone())
                        .str("date", fmt.date(i.session.session_date)),
                ),
            }
        })
        .collect();

    let n = |v: i64| fmt.digits(&v.to_string());
    let range_label = if from == through {
        tr.t_args(
            "outstanding-range-day",
            &Args::new().str("date", fmt.date(from)),
        )
    } else {
        tr.t_args(
            "outstanding-range",
            &Args::new()
                .str("from", fmt.date(from))
                .str("to", fmt.date(through)),
        )
    };
    let days = n(db::registers::OVERDUE_LOOKBACK_DAYS + 1);
    let chip = |key: &str, href: String, current: bool| RangeChip {
        label: tr.t_args(key, &Args::new().str("days", days.clone())),
        href,
        current,
    };
    let is_today = !custom && query.get("range").is_some_and(|r| r == "today");
    let chips = vec![
        chip(
            "outstanding-range-today",
            format!("{root}/registers/outstanding?range=today"),
            is_today,
        ),
        chip(
            "outstanding-range-week",
            format!("{root}/registers/outstanding"),
            !is_today && !custom,
        ),
    ];
    let notice = query
        .get("notice")
        .filter(|k| k.starts_with("outstanding-"))
        .map(|k| tr.t(k));
    let problem = query
        .get("problem")
        .filter(|k| k.starts_with("problem-"))
        .map(|k| tr.t(k))
        .or_else(|| {
            bad_range.then(|| {
                tr.t_args(
                    "outstanding-range-invalid",
                    &Args::new()
                        .str("max", n(MAX_DAYS))
                        .str("days", n(db::registers::OVERDUE_LOOKBACK_DAYS + 1)),
                )
            })
        });
    let page = OutstandingPage {
        layout,
        tr,
        shell,
        title,
        no_actions: vec![HeaderAction {
            icon: "sun".into(),
            label: tr.t("today-title"),
            href: format!("{root}/office/today"),
        }],
        sub: tr.t("outstanding-sub"),
        tabs: crate::web::office::daily_ops_tabs(&req.actor, tr, "outstanding"),
        notice,
        problem,
        action: format!("{root}/registers/outstanding"),
        from_input: from.to_string(),
        through_input: through.to_string(),
        chips,
        range_label,
        total_line: tr.t_args(
            "outstanding-total",
            &Args::new().str("count", n(page_data.overdue_total)),
        ),
        reminded_line: tr.t_args(
            "outstanding-reminded-total",
            &Args::new().str("count", n(page_data.reminded_total)),
        ),
        all_done: page_data.overdue_total == 0,
        group_value: group_id.map(|g| g.to_string()).unwrap_or_default(),
        teacher_value: staff_id.map(|t| t.to_string()).unwrap_or_default(),
        items,
    };
    Ok(private_no_store(render(StatusCode::OK, &page, &headers)?))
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
    if !allow_action(
        &req,
        Action::RemindTeacher,
        &Resource::Session {
            school_id: req.actor.school_id,
            session_id,
        },
        today,
    )
    .await
    {
        return Err(auth.problem(ProblemCode::Forbidden));
    }
    let root = school_path(
        &req.actor.school.slug,
        format_args!("/{}", req.actor.role.as_str()),
    );
    // The list the reminder was sent from, with its period and filters (027 FR-004); a bad `ret` is ignored.
    let back = crate::page::return_to(query.get("ret").map(String::as_str), &req.actor.school.slug)
        .map(|r| r.href)
        .filter(|h| h.contains("/registers/outstanding"))
        .unwrap_or_else(|| format!("{root}/registers/outstanding"));
    let back_with = |key: &str, value: &str| {
        format!(
            "{back}{}{key}={value}",
            if back.contains('?') { '&' } else { '?' }
        )
    };
    // The director home posts with htmx and stays where it is (012 FR-048): same reminder and audit,
    // answered by a toast instead of a redirect.
    let in_place = headers.contains_key("hx-request") && !headers.contains_key("hx-boosted");
    let tr = crate::page::translator_for_actor(&req.actor);
    let toast = |key: &str| {
        let mut reply = StatusCode::NO_CONTENT.into_response();
        reply.headers_mut().insert(
            "hx-trigger",
            crate::web::office::timetable::toast(&tr.t(key)),
        );
        Ok(private_no_store(reply))
    };
    match registers::remind(&req, session_id, uuid_v7((config.now_ms)()), now).await {
        Ok(_) => {
            req.commit().await.map_err(|e| auth.internal(e))?;
            if in_place {
                return toast("outstanding-reminded-toast");
            }
            Ok(private_no_store(see_other(&back_with(
                "notice",
                "outstanding-reminded-toast",
            ))))
        }
        Err(Refusal::RateLimited(_)) if in_place => toast("problem-rate-limited"),
        // The register arrived after the home was loaded.
        Err(Refusal::RegisterSubmitted(_)) if in_place => toast("home-remind-submitted"),
        Err(Refusal::RateLimited(_)) => Ok(private_no_store(see_other(&back_with(
            "problem",
            "problem-rate-limited",
        )))),
        Err(r) => Err(crate::api::registers::map_register_refusal(r, &auth)),
    }
}
