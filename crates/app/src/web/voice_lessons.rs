use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use db::context::{Actor, Request};
use db::voice_lessons::{self, Action, Audience, Refusal, Room};
use domain::Role;
use i18n::Translator;
use uuid::Uuid;

use crate::Config;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::layout::Layout;
use crate::page::{Shell, translator_for_actor};
use crate::render::SchoolFormat;
use crate::school_host::school_path;
use crate::web::students::common::chrome;
use crate::web::{no_store, render, see_other};

pub fn routes() -> Router<Config> {
    Router::new()
        .route(
            "/s/{slug}/{role}/voice-lessons/settings",
            get(policy).post(save_policy),
        )
        .route(
            "/s/{slug}/{role}/groups/{groupId}/voice-lesson",
            get(setup).post(start),
        )
        .route(
            "/s/{slug}/{role}/voice-lessons/{lessonId}",
            get(call).post(act),
        )
}

pub const fn available() -> bool {
    cfg!(feature = "demo")
}

pub fn notification_available(category: domain::notifications::Category, role: Role) -> bool {
    category.in_settings(role)
        && (category != domain::notifications::Category::VoiceLessons || available())
}

fn require_simulation(auth: &Auth) -> Result<(), Problem> {
    if available() {
        Ok(())
    } else {
        Err(auth.problem(ProblemCode::NotFound))
    }
}

fn root(actor: &Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()))
}

pub fn setup_href(actor: &Actor, group: Uuid) -> String {
    format!("{}/groups/{group}/voice-lesson", root(actor))
}

pub fn policy_href(actor: &Actor) -> String {
    format!("{}/voice-lessons/settings", root(actor))
}

fn lesson_href(actor: &Actor, lesson: Uuid, child: Option<Uuid>) -> String {
    let path = format!("{}/voice-lessons/{lesson}", root(actor));
    match child {
        Some(child) => format!("{path}?child={child}"),
        None => path,
    }
}

fn id(auth: &Auth, value: Option<&str>) -> Result<Uuid, Problem> {
    value
        .and_then(|value| Uuid::parse_str(value).ok())
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))
}

fn child_of(auth: &Auth, value: Option<&str>) -> Result<Option<Uuid>, Problem> {
    value
        .filter(|value| !value.is_empty())
        .map(|value| id(auth, Some(value)))
        .transpose()
}

fn problem(auth: &Auth, refusal: Refusal) -> Problem {
    match refusal {
        Refusal::Db(error) => auth.internal(error),
        Refusal::Unavailable | Refusal::NotFound => auth.problem(ProblemCode::NotFound),
        Refusal::Forbidden => auth.problem(ProblemCode::Forbidden),
        Refusal::Stale | Refusal::Conflict | Refusal::TakeoverRequired(_) => {
            auth.problem(ProblemCode::InboxRevisionConflict)
        }
        Refusal::InvalidSelection => auth.problem(ProblemCode::ValidationFailed),
        Refusal::RateLimited(_) => auth.problem(ProblemCode::RateLimited),
    }
}

#[derive(Template)]
#[template(path = "voice_lessons/policy.html")]
struct PolicyPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    action: String,
    enabled: bool,
}

async fn policy(auth: Auth, Extension(db): Extension<Db>) -> Result<Response, Problem> {
    require_simulation(&auth)?;
    let mut conn = db.lease().await.map_err(|error| auth.internal(error))?;
    let request = auth.begin(&mut conn).await?;
    if request.actor.role != Role::Director {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let enabled = voice_lessons::enabled(&request)
        .await
        .map_err(|error| auth.internal(error))?;
    let title = translator_for_actor(&request.actor).t("voice-policy-title");
    let (tr, layout, shell) = chrome(&request, &auth, &title).await?;
    let action = policy_href(&request.actor);
    request
        .commit()
        .await
        .map_err(|error| auth.internal(error))?;
    Ok(no_store(render(
        StatusCode::OK,
        &PolicyPage {
            layout,
            tr,
            shell,
            action,
            enabled,
        },
        &HeaderMap::new(),
    )?))
}

async fn save_policy(
    auth: Auth,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    require_simulation(&auth)?;
    let mut conn = db.lease().await.map_err(|error| auth.internal(error))?;
    let request = auth.begin(&mut conn).await?;
    let form = Form::parse(&body);
    voice_lessons::set_enabled(&request, form.get("enabled") == Some("1"))
        .await
        .map_err(|error| problem(&auth, error))?;
    let action = policy_href(&request.actor);
    request
        .commit()
        .await
        .map_err(|error| auth.internal(error))?;
    Ok(no_store(see_other(&action)))
}

#[derive(Template)]
#[template(path = "voice_lessons/setup.html")]
struct SetupPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    subject: String,
    back_href: String,
    action: String,
    revision: String,
    client_id: Uuid,
    pupils: Vec<voice_lessons::Pupil>,
    notice: String,
}

async fn show_setup(
    request: Request<'_>,
    auth: &Auth,
    audience: Audience,
    status: StatusCode,
    message: &str,
    retry_after: Option<u32>,
) -> Result<Response, Problem> {
    let (tr, layout, shell) = chrome(&request, auth, &audience.group).await?;
    let page = SetupPage {
        layout,
        tr,
        shell,
        title: audience.group,
        subject: audience.subject,
        back_href: format!("{}/groups/{}", root(&request.actor), audience.group_id),
        action: setup_href(&request.actor, audience.group_id),
        revision: audience.revision,
        client_id: auth.request_id,
        pupils: audience.pupils,
        notice: if message.is_empty() {
            String::new()
        } else {
            tr.t(message)
        },
    };
    request
        .commit()
        .await
        .map_err(|error| auth.internal(error))?;
    let mut response = no_store(render(status, &page, &HeaderMap::new())?);
    if let Some(seconds) = retry_after {
        response
            .headers_mut()
            .insert(header::RETRY_AFTER, HeaderValue::from(seconds));
    }
    Ok(response)
}

async fn setup(
    auth: Auth,
    Path(path): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    require_simulation(&auth)?;
    let group = id(&auth, path.get("groupId").map(String::as_str))?;
    let mut conn = db.lease().await.map_err(|error| auth.internal(error))?;
    let request = auth.begin(&mut conn).await?;
    let audience = voice_lessons::audience(&request, group)
        .await
        .map_err(|error| problem(&auth, error))?;
    show_setup(request, &auth, audience, StatusCode::OK, "", None).await
}

async fn start(
    auth: Auth,
    Path(path): Path<HashMap<String, String>>,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    require_simulation(&auth)?;
    let group = id(&auth, path.get("groupId").map(String::as_str))?;
    let form = Form::parse(&body);
    let operation = id(&auth, form.get("client_id"))?;
    let selected = match form.get("audience") {
        Some("whole") => None,
        Some("selected") => Some(
            form.all("pupil")
                .into_iter()
                .map(Uuid::parse_str)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| auth.problem(ProblemCode::ValidationFailed))?,
        ),
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };
    let mut conn = db.lease().await.map_err(|error| auth.internal(error))?;
    let request = auth.begin(&mut conn).await?;
    let started = voice_lessons::start(
        &request,
        group,
        operation,
        &form.text("revision"),
        selected.as_deref(),
    )
    .await;
    let (status, message, retry_after) = match started {
        Ok(started) => {
            let href = lesson_href(&request.actor, started.id, None);
            let school = request.actor.school_id;
            request
                .commit()
                .await
                .map_err(|error| auth.internal(error))?;
            drop(conn);
            #[cfg(feature = "demo")]
            crate::voice_alerts::deliver(&db, school, started.id, (config.now_ms)())
                .await
                .map_err(|error| auth.internal(error))?;
            #[cfg(not(feature = "demo"))]
            let _ = (config, school);
            return Ok(no_store(see_other(&href)));
        }
        Err(Refusal::RateLimited(seconds)) => (
            StatusCode::TOO_MANY_REQUESTS,
            "voice-error-limit",
            Some(seconds),
        ),
        Err(Refusal::Stale) => (StatusCode::CONFLICT, "voice-error-roster", None),
        Err(Refusal::Conflict) => (StatusCode::CONFLICT, "voice-error-conflict", None),
        Err(Refusal::InvalidSelection) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            "voice-error-selection",
            None,
        ),
        Err(error) => return Err(problem(&auth, error)),
    };
    let audience = voice_lessons::audience(&request, group)
        .await
        .map_err(|error| problem(&auth, error))?;
    show_setup(request, &auth, audience, status, message, retry_after).await
}

struct CallPupil {
    id: Uuid,
    name: String,
    hand: bool,
    offered: bool,
    speaking: bool,
}

#[derive(Template)]
#[template(path = "voice_lessons/call.html")]
struct CallPage {
    layout: Layout,
    tr: Translator,
    shell: Shell,
    title: String,
    back_href: String,
    action: String,
    lesson_href: String,
    mode: &'static str,
    child_id: String,
    child_name: String,
    teacher: String,
    deadline: String,
    state: &'static str,
    ended: bool,
    host: bool,
    joined: bool,
    hand: bool,
    granted: bool,
    speaking: bool,
    active_sound: bool,
    host_muted: bool,
    takeover: bool,
    generation: i64,
    roster: Vec<CallPupil>,
    notice: String,
}

async fn show_call(
    request: Request<'_>,
    auth: &Auth,
    room: Room,
    message: &str,
    takeover: Option<i64>,
) -> Result<Response, Problem> {
    let title = format!("{} · {}", room.card.subject, room.card.group);
    let (tr, layout, shell) = chrome(&request, auth, &title).await?;
    let child = room.card.pupil.as_ref();
    let lesson_href = lesson_href(&request.actor, room.card.id, child.map(|pupil| pupil.id));
    let back_href = match (request.actor.role, child) {
        (Role::Guardian, Some(pupil)) => format!("{}/?child={}", root(&request.actor), pupil.id),
        _ => format!("{}/", root(&request.actor)),
    };
    let page = CallPage {
        layout,
        tr,
        shell,
        title,
        back_href,
        action: lesson_href.clone(),
        lesson_href,
        mode: "demo",
        child_id: child.map(|pupil| pupil.id.to_string()).unwrap_or_default(),
        child_name: child.map(|pupil| pupil.name.clone()).unwrap_or_default(),
        teacher: room.card.teacher,
        deadline: SchoolFormat::new(&request.actor.school, tr).time(room.card.deadline),
        state: if room.ended {
            "closed"
        } else if room.suspended {
            "suspended"
        } else {
            "live"
        },
        host: room.host,
        ended: room.ended,
        joined: room.joined,
        hand: room.hand,
        granted: room.offered,
        speaking: room.speaking,
        active_sound: room.active_sound,
        host_muted: room.host_muted,
        takeover: takeover.is_some(),
        generation: takeover.unwrap_or(room.generation),
        roster: room
            .pupils
            .into_iter()
            .map(|seat| CallPupil {
                id: seat.pupil.id,
                name: seat.pupil.name,
                hand: seat.hand,
                offered: seat.offered,
                speaking: seat.speaking,
            })
            .collect(),
        notice: if message.is_empty() {
            String::new()
        } else {
            tr.t(message)
        },
    };
    request
        .commit()
        .await
        .map_err(|error| auth.internal(error))?;
    let status = if message.is_empty() && takeover.is_none() {
        StatusCode::OK
    } else {
        StatusCode::CONFLICT
    };
    Ok(no_store(render(status, &page, &HeaderMap::new())?))
}

async fn call(
    auth: Auth,
    Path(path): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    require_simulation(&auth)?;
    let lesson = id(&auth, path.get("lessonId").map(String::as_str))?;
    let child = child_of(&auth, query.get("child").map(String::as_str))?;
    let mut conn = db.lease().await.map_err(|error| auth.internal(error))?;
    let request = auth.begin(&mut conn).await?;
    let room = voice_lessons::room(&request, lesson, child)
        .await
        .map_err(|error| problem(&auth, error))?;
    show_call(request, &auth, room, "", None).await
}

async fn act(
    auth: Auth,
    Path(path): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    require_simulation(&auth)?;
    let lesson = id(&auth, path.get("lessonId").map(String::as_str))?;
    let form = Form::parse(&body);
    let child = child_of(&auth, form.get("child"))?;
    let generation = form
        .get("generation")
        .and_then(|value| value.parse::<i64>().ok());
    let target = || id(&auth, form.get("pupil"));
    let action = match form.get("command") {
        Some("join") => Action::Join,
        Some("takeover") => {
            Action::Takeover(generation.ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?)
        }
        Some("raise") => Action::Raise,
        Some("lower") => Action::Lower,
        Some("offer") => Action::Offer(target()?),
        Some("accept") => Action::Accept,
        Some("mute") => Action::Mute,
        Some("host_mute") => Action::ToggleHostMute,
        Some("end_turn") => Action::EndTurn(target()?),
        Some("remove") => Action::Remove(target()?),
        Some("leave") => Action::Leave,
        Some("end") if form.get("confirmed") == Some("1") => Action::End,
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };

    let mut conn = db.lease().await.map_err(|error| auth.internal(error))?;
    let request = auth.begin(&mut conn).await?;
    let (notice, takeover) =
        match voice_lessons::act(&request, lesson, child, action, generation).await {
            Ok(()) => {
                let href = if form.get("command") == Some("leave") {
                    match (request.actor.role, child) {
                        (Role::Guardian, Some(child)) => {
                            format!("{}/?child={child}", root(&request.actor))
                        }
                        _ => format!("{}/", root(&request.actor)),
                    }
                } else {
                    lesson_href(&request.actor, lesson, child)
                };
                request
                    .commit()
                    .await
                    .map_err(|error| auth.internal(error))?;
                return Ok(no_store(see_other(&href)));
            }
            Err(Refusal::TakeoverRequired(generation)) => ("", Some(generation)),
            Err(Refusal::Conflict | Refusal::Stale) => ("voice-error-conflict", None),
            Err(error) => return Err(problem(&auth, error)),
        };
    let room = voice_lessons::room(&request, lesson, child)
        .await
        .map_err(|error| problem(&auth, error))?;
    show_call(request, &auth, room, notice, takeover).await
}

pub struct HomeCard {
    pub title: String,
    pub teacher: String,
    pub href: String,
}

pub async fn cards(
    request: &Request<'_>,
    auth: &Auth,
    child: Option<Uuid>,
) -> Result<Vec<HomeCard>, Problem> {
    if !available() || (request.actor.role == Role::Guardian && child.is_none()) {
        return Ok(Vec::new());
    }
    let cards = voice_lessons::cards(request, child)
        .await
        .map_err(|error| problem(auth, error))?;
    Ok(cards
        .into_iter()
        .map(|card| HomeCard {
            title: format!("{} · {}", card.subject, card.group),
            teacher: card.teacher,
            href: lesson_href(&request.actor, card.id, card.pupil.map(|pupil| pupil.id)),
        })
        .collect())
}

pub async fn teacher_links(request: &Request<'_>, auth: &Auth) -> Result<Vec<HomeCard>, Problem> {
    if !available()
        || !voice_lessons::enabled(request)
            .await
            .map_err(|error| auth.internal(error))?
    {
        return Ok(Vec::new());
    }
    let groups = voice_lessons::teacher_groups(request)
        .await
        .map_err(|error| problem(auth, error))?;
    Ok(groups
        .into_iter()
        .map(|group| HomeCard {
            title: group.name,
            teacher: String::new(),
            href: setup_href(&request.actor, group.id),
        })
        .collect())
}
