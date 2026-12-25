//! The family's side of an activity (047 US2): the cards on Home and the child's page, the activity
//! page and the answer. Who may read an invitation is decided by `db::activities::invitations`.

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::activities::{self, FamilyAnswer, Invitation};
use db::context::Request;
use domain::activities::{self as rules, Answer, Channel};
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
        .route("/s/{slug}/{role}/activities/{notice}", get(page))
        .route("/s/{slug}/{role}/activities/{notice}/answer", post(answer))
}

/// One invitation on Home or the child's page.
pub struct Card {
    pub href: String,
    pub title: String,
    pub child: String,
    pub when: String,
    pub place: String,
    pub chip_kind: &'static str,
    pub chip_label: String,
    pub until: String,
    /// The two answer buttons: nothing is answered yet and it still can be.
    pub ask: bool,
    pub client_id: Uuid,
}

fn chip(tr: Translator, i: &Invitation) -> (&'static str, String) {
    let (kind, key) = match i.answer {
        _ if !i.consent_required => ("neutral", "activities-family-information"),
        Some(Answer::Agree) => ("present", "activities-family-agreed"),
        Some(Answer::Decline) => ("absent", "activities-family-declined"),
        None => ("unmarked", "activities-family-waiting"),
    };
    (kind, tr.t(key))
}

/// What the family can still do about the answer.
fn until(tr: Translator, fmt: &SchoolFormat, i: &Invitation) -> String {
    if let Some(reason) = &i.cancel_reason {
        return tr.t_args("activities-cancelled-banner", &Args::new().str("reason", reason.clone()));
    }
    match i.reply_by {
        _ if !i.consent_required => String::new(),
        _ if !i.can_answer => tr.t("activities-family-closed"),
        Some(by) => tr.t_args("activities-family-deadline", &Args::new().str("day", fmt.date(by))),
        None => tr.t("activities-family-open-until"),
    }
}

fn when(fmt: &SchoolFormat, i: &Invitation) -> String {
    format!("{} · {}", fmt.date(i.day), fmt.digits(&format!("{} – {}", i.starts.format("%H:%M"), i.ends.format("%H:%M"))))
}

/// Home (`home`) keeps what is today or later; the child's page also lists the past. `names` labels
/// each card with its child.
pub async fn cards(req: &Request<'_>, tr: Translator, student: Option<Uuid>, names: &[(Uuid, String)], home: bool, now_ms: u64) -> db::Result<Vec<Card>> {
    if req.actor.role != domain::Role::Guardian {
        return Ok(Vec::new());
    }
    let found = match activities::invitations(req, student, home).await {
        Ok(found) => found,
        Err(activities::Refusal::Db(e)) => return Err(e),
        Err(_) => return Ok(Vec::new()),
    };
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let root = school_path(&req.actor.school.slug, format_args!("/{}/activities", req.actor.role.as_str()));
    Ok(found
        .iter()
        .map(|i| {
            let (chip_kind, chip_label) = chip(tr, i);
            Card {
                href: format!("{root}/{}", i.notice_id),
                title: tr.t_args("activities-invitation-title", &Args::new().str("name", i.name.clone())),
                child: names.iter().find(|(id, _)| *id == i.student_id).map(|(_, n)| n.clone()).unwrap_or_default(),
                when: when(&fmt, i),
                place: i.place.clone(),
                chip_kind,
                chip_label,
                until: if i.can_answer { until(tr, &fmt, i) } else { String::new() },
                ask: i.can_answer && i.answer.is_none(),
                client_id: uuid_v7(now_ms),
            }
        })
        .collect())
}

#[derive(Template)]
#[template(path = "activities/family.html")]
#[allow(dead_code)]
struct FamilyPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    subtitle: String,
    actions: Vec<HeaderAction>,
    back_href: String,
    action: String,
    facts: Vec<Detail>,
    chip_kind: &'static str,
    chip_label: String,
    question: String,
    until: String,
    note: String,
    error: String,
    can_answer: bool,
    client_id: Uuid,
    answered: bool,
}

async fn found(req: &Request<'_>, auth: &Auth, notice: Uuid) -> Result<Invitation, Problem> {
    match activities::invitations(req, None, false).await {
        Ok(list) => list.into_iter().find(|i| i.notice_id == notice).ok_or_else(|| auth.problem(ProblemCode::NotFound)),
        Err(activities::Refusal::Db(e)) => Err(auth.internal(e)),
        Err(_) => Err(auth.problem(ProblemCode::NotFound)),
    }
}

async fn show(req: Request<'_>, auth: &Auth, i: Invitation, error: Option<&str>, answered: bool, now_ms: u64) -> Result<Response, Problem> {
    let title = i.name.clone();
    let (tr, layout, shell) = chrome(&req, auth, &title).await?;
    let fmt = SchoolFormat::new(&req.actor.school, tr);
    let child = crate::family::load_child(&req, i.student_id)
        .await
        .map_err(|e| auth.internal(e))?
        .map(|c| crate::page::display_name(c.record.name_ar.as_deref(), c.record.name_latin.as_deref()))
        .unwrap_or_default();
    let fact = |key: &str, value: String| Detail { label: tr.t(key), value, ltr: false };
    let mut facts = vec![
        fact("activities-family-child", child.clone()),
        fact("activities-day", fmt.date(i.day)),
        fact("activities-time", fmt.digits(&format!("{} – {}", i.starts.format("%H:%M"), i.ends.format("%H:%M")))),
        fact("activities-place", i.place.clone()),
    ];
    facts.extend(i.description.clone().map(|v| fact("activities-description", v)));
    facts.extend(i.bring.clone().map(|v| fact("activities-bring", v)));
    let (chip_kind, chip_label) = chip(tr, &i);
    let page = FamilyPage {
        action: school_path(&req.actor.school.slug, format_args!("/{}/activities/{}", req.actor.role.as_str(), i.notice_id)),
        back_href: school_path(&req.actor.school.slug, format_args!("/{}/", req.actor.role.as_str())),
        layout,
        tr,
        shell,
        title,
        subtitle: when(&fmt, &i),
        actions: Vec::new(),
        facts,
        chip_kind,
        chip_label,
        question: tr.t_args("activities-family-question", &Args::new().str("name", child)),
        until: until(tr, &fmt, &i),
        note: i.note.clone().unwrap_or_default(),
        error: error.map(|key| tr.t(key)).unwrap_or_default(),
        can_answer: i.can_answer,
        client_id: uuid_v7(now_ms),
        answered,
    };
    let status = if error.is_some() { StatusCode::UNPROCESSABLE_ENTITY } else { StatusCode::OK };
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn page(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Path((_, _, notice)): Path<(String, String, Uuid)>, Query(query): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let i = found(&req, &auth, notice).await?;
    let answered = query.get("notice").map(String::as_str) == Some("answered");
    show(req, &auth, i, None, answered, (config.now_ms)()).await
}

async fn answer(auth: Auth, State(config): State<Config>, Extension(db): Extension<Db>, Path((_, _, notice)): Path<(String, String, Uuid)>, body: Bytes) -> Result<Response, Problem> {
    let form = Form::parse(&body);
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let req = auth.begin(&mut conn).await?;
    let i = found(&req, &auth, notice).await?;
    let now_ms = (config.now_ms)();
    let (said, note) = match (Answer::parse(&form.text("answer")), rules::note(&form.text("note")), form.text("client_id").parse::<Uuid>()) {
        (Some(said), Ok(note), Ok(id)) => (FamilyAnswer { id, answer: said, note: None, channel: Channel::Web }, note),
        (_, note, _) => {
            let key = note.err().unwrap_or("activities-error-answer");
            return show(req, &auth, i, Some(key), false, now_ms).await;
        }
    };
    // A card's buttons carry no note field: the note already written stays.
    let note = if form.get("note").is_none() { i.note.clone() } else { note };
    match activities::answer_as_guardian(&req, i.activity_id, i.student_id, &FamilyAnswer { note, ..said }).await {
        Ok(()) => {}
        // The page says why: the deadline has passed.
        Err(activities::Refusal::Closed) => return show(req, &auth, Invitation { can_answer: false, ..i }, None, false, now_ms).await,
        Err(activities::Refusal::Db(e)) => return Err(auth.internal(e)),
        Err(_) => return Err(auth.problem(ProblemCode::NotFound)),
    }
    let to = school_path(&req.actor.school.slug, format_args!("/{}/activities/{notice}?notice=answered", req.actor.role.as_str()));
    req.commit().await.map_err(|e| auth.internal(e))?;
    Ok(see_other(&to))
}
