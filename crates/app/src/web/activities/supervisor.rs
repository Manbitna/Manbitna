//! The supervisor's side (047 US4): the Home card, the activity with its reply, and the pupil list
//! once accepted. `db::activities` decides who reads what, on every request.

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::activities::{self, Duty};
use db::context::Request;
use domain::activities::Answer;
use i18n::{Args, Translator};
use std::collections::HashMap;
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::layout::Layout;
use crate::page::Shell;
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::ui::{Detail, HeaderAction};
use crate::web::students::common::chrome;
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    Router::new()
        .route("/s/{slug}/{role}/activities/supervising/{id}", get(page))
        .route("/s/{slug}/{role}/activities/supervising/{id}/reply", post(reply))
}

/// One supervision on Home.
pub struct Card {
    pub href: String,
    pub title: String,
    pub when: String,
    pub place: String,
    pub chip_kind: &'static str,
    pub chip_label: String,
    /// The two reply buttons: nothing is replied yet and it still can be.
    pub ask: bool,
    pub client_id: Uuid,
}

fn chip(tr: Translator, d: &Duty) -> (&'static str, String) {
    let (kind, key) = match d.accepted {
        _ if d.state == domain::activities::State::Cancelled => ("absent", "activities-state-cancelled"),
        Some(true) => ("present", "activities-duty-accepted"),
        Some(false) => ("absent", "activities-duty-declined"),
        None => ("unmarked", "activities-duty-waiting"),
    };
    (kind, tr.t(key))
}

fn when(fmt: &SchoolFormat, d: &Duty) -> String {
    format!("{} · {}", fmt.date(d.day), fmt.digits(&format!("{} – {}", d.starts.format("%H:%M"), d.ends.format("%H:%M"))))
}

fn root(req: &Request<'_>) -> String {
    school_path(&req.actor.school.slug, format_args!("/{}/activities/supervising", req.actor.role.as_str()))
}

/// The cards of the person's own supervisions, for any role's Home.
pub async fn cards(req: &Request<'_>, tr: Translator, now_ms: u64) -> db::Result<Vec<Card>> {
    let found = match activities::duties(req, None).await {
        Ok(found) => found,
        Err(activities::Refusal::Db(e)) => return Err(e),
        Err(_) => return Ok(Vec::new()),
    };
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let root = root(req);
    Ok(found
        .iter()
        .map(|d| {
            let (chip_kind, chip_label) = chip(tr, d);
            Card {
                href: format!("{root}/{}", d.activity_id),
                title: tr.t_args("activities-duty-title", &Args::new().str("name", d.name.clone())),
                when: when(&fmt, d),
                place: d.place.clone(),
                chip_kind,
                chip_label,
                ask: d.can_reply && d.accepted.is_none(),
                client_id: uuid_v7(now_ms),
            }
        })
        .collect())
}

struct Line {
    name: String,
    detail: String,
    chip_kind: &'static str,
    chip_label: String,
}

#[derive(Template)]
#[template(path = "activities/supervisor.html")]
#[allow(dead_code)]
struct SupervisorPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    subtitle: String,
    actions: Vec<HeaderAction>,
    back_href: String,
    action: String,
    facts: Vec<Detail>,
    cancelled: Option<String>,
    chip_kind: &'static str,
    chip_label: String,
    can_reply: bool,
    accepted: bool,
    declined: bool,
    client_id: Uuid,
    answered: bool,
    reads: bool,
    pupils: Vec<Line>,
}

async fn page(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Path((_, _, id)): Path<(String, String, Uuid)>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let duty = activities::duty(&req, id).await.map_err(|r| super::problem(&auth, r))?;
    let title = duty.name.clone();
    let (tr, layout, shell) = chrome(&req, &auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let pupils = if duty.reads {
        activities::duty_pupils(&req, &duty).await.map_err(|r| super::problem(&auth, r))?
    } else {
        Vec::new()
    };
    let cancelled = duty.cancel_reason.clone().map(|reason| tr.t_args("activities-cancelled-banner", &Args::new().str("reason", reason)));
    let fact = |key: &str, value: String| Detail { label: tr.t(key), value, ltr: false };
    let mut facts = vec![
        fact("activities-day", fmt.date(duty.day)),
        fact("activities-time", fmt.digits(&format!("{} – {}", duty.starts.format("%H:%M"), duty.ends.format("%H:%M")))),
        fact("activities-place", duty.place.clone()),
    ];
    facts.extend(duty.description.clone().map(|v| fact("activities-description", v)));
    facts.extend(duty.bring.clone().map(|v| fact("activities-bring", v)));
    let lines = pupils
        .into_iter()
        .map(|p| {
            let (chip_kind, key) = match p.answer {
                _ if !duty.consent_required => ("neutral", "activities-not-asked"),
                Some(Answer::Agree) => ("present", "activities-answer-agreed"),
                Some(Answer::Decline) => ("absent", "activities-answer-declined"),
                None => ("unmarked", "activities-answer-none"),
            };
            let detail = match p.note {
                Some(note) => format!("{} · {note}", p.groups),
                None => p.groups,
            };
            Line { name: p.name, detail, chip_kind, chip_label: tr.t(key) }
        })
        .collect();
    let (chip_kind, chip_label) = chip(tr, &duty);
    let page = SupervisorPage {
        action: format!("{}/{id}", root(&req)),
        back_href: school_path(&req.actor.school.slug, format_args!("/{}/", req.actor.role.as_str())),
        layout,
        tr,
        shell,
        title,
        subtitle: when(&fmt, &duty),
        actions: Vec::new(),
        facts,
        cancelled,
        chip_kind,
        chip_label,
        can_reply: duty.can_reply,
        accepted: duty.accepted == Some(true),
        declined: duty.accepted == Some(false),
        client_id: uuid_v7((config.now_ms)()),
        answered: query.get("notice").map(String::as_str) == Some("replied"),
        reads: duty.reads,
        pupils: lines,
    };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(StatusCode::OK, &page, &HeaderMap::new())?))
}

async fn reply(auth: Auth, Extension(db): Extension<Db>, Path((_, _, id)): Path<(String, String, Uuid)>, body: Bytes) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let (Ok(client_id), "1" | "0") = (form.text("client_id").parse::<Uuid>(), form.text("accepted").as_str()) else {
        return Err(auth.problem(ProblemCode::ValidationFailed));
    };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    activities::reply(&req, id, client_id, form.text("accepted") == "1").await.map_err(|r| super::problem(&auth, r))?;
    let to = format!("{}/{id}?notice=replied", root(&req));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}
