use std::collections::HashMap;

use askama::Template;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::IntoResponse;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use db::context::{Actor, Request};
use db::voice_lessons::{self, Action, Audience, Refusal, Room};
use domain::Role;
use i18n::Translator;
use serde_json::json;
use uuid::Uuid;

use crate::Config;
use crate::release::Release;
use crate::auth::Auth;
use crate::forms::Form;
use crate::http::{Db, Problem, ProblemCode};
use crate::jobs::EventsQueue;
use crate::layout::Layout;
use crate::page::{Shell, translator_for_actor};
use crate::realtimekit::{RealtimeKit, VoiceRole};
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
            "/s/{slug}/{role}/sessions/{sessionId}/voice-lesson",
            get(setup).post(start),
        )
        .route(
            "/s/{slug}/{role}/voice-lessons/{lessonId}",
            get(call).post(act),
        )
        .route(
            "/s/{slug}/{role}/voice-lessons/{lessonId}/admit",
            post(admit),
        )
        .route(
            "/s/{slug}/{role}/voice-lessons/{lessonId}/connected",
            post(connected),
        )
        .route(
            "/s/{slug}/{role}/voice-lessons/{lessonId}/presence",
            post(presence),
        )
}

pub const fn available(live: bool) -> bool {
    cfg!(feature = "demo") || live
}

/// The provider is configured and the school is released: the director's setting and the
/// notification category follow this, whatever teachers are narrowed to (055 FR-003).
pub(crate) async fn offered(config: &Config, school: Uuid) -> bool {
    available(config.voice_live) && config.releases.school(school).await == Release::On
}

pub fn notification_available(
    category: domain::notifications::Category,
    role: Role,
    offered: bool,
) -> bool {
    category.in_settings(role)
        && (category != domain::notifications::Category::VoiceLessons || offered)
}

/// A teacher may be offered a lesson, or start one.
pub(crate) async fn releases_host(config: &Config, actor: &Actor) -> bool {
    available(config.voice_live)
        && config.releases.lesson(actor.school_id, actor.membership_id).await == Release::On
}

/// A new join is refused only by an explicit off (055 FR-007).
async fn refuse_withdrawn(auth: &Auth, config: &Config, school: Uuid, host: Uuid) -> Result<(), Problem> {
    if config.releases.lesson(school, host).await == Release::Off {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    Ok(())
}

fn require_voice(auth: &Auth, config: &Config) -> Result<(), Problem> {
    if available(config.voice_live) {
        Ok(())
    } else {
        Err(auth.problem(ProblemCode::NotFound))
    }
}

fn root(actor: &Actor) -> String {
    school_path(&actor.school.slug, format_args!("/{}", actor.role.as_str()))
}

pub fn setup_href(actor: &Actor, session: Uuid) -> String {
    format!("{}/sessions/{session}/voice-lesson", root(actor))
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

async fn policy(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    require_voice(&auth, &config)?;
    let mut conn = db.lease().await.map_err(|error| auth.internal(error))?;
    let request = auth.begin(&mut conn).await?;
    if request.actor.role != Role::Director || !offered(&config, request.actor.school_id).await {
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
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    require_voice(&auth, &config)?;
    let mut conn = db.lease().await.map_err(|error| auth.internal(error))?;
    let request = auth.begin(&mut conn).await?;
    if !offered(&config, request.actor.school_id).await {
        return Err(auth.problem(ProblemCode::NotFound));
    }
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
    ends: String,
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
    let ends = SchoolFormat::new(&request.actor.school, tr).local(audience.ends_at).format("%H:%M").to_string();
    let page = SetupPage {
        ends: arabic::digits::localise_digits(&ends, tr.digits),
        layout,
        tr,
        shell,
        title: audience.group,
        subject: audience.subject,
        back_href: format!("{}/sessions/{}/register", root(&request.actor), audience.session_id),
        action: setup_href(&request.actor, audience.session_id),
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
    State(config): State<Config>,
    Path(path): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    require_voice(&auth, &config)?;
    let session = id(&auth, path.get("sessionId").map(String::as_str))?;
    let mut conn = db.lease().await.map_err(|error| auth.internal(error))?;
    let request = auth.begin(&mut conn).await?;
    if !releases_host(&config, &request.actor).await {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let audience = voice_lessons::audience(&request, session)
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
    require_voice(&auth, &config)?;
    let session = id(&auth, path.get("sessionId").map(String::as_str))?;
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
    if !releases_host(&config, &request.actor).await {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    let revision = form.text("revision");
    let started = if cfg!(feature = "demo") {
        voice_lessons::start(&request, session, operation, &revision, selected.as_deref()).await
    } else {
        voice_lessons::start_real(&request, session, operation, &revision, selected.as_deref()).await
    };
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
    let audience = voice_lessons::audience(&request, session)
        .await
        .map_err(|error| problem(&auth, error))?;
    show_setup(request, &auth, audience, status, message, retry_after).await
}

struct CallPupil {
    id: Uuid,
    name: String,
    initial: String,
    joined: bool,
    hand: bool,
    /// "Hand raised · 2", empty without a raised hand.
    hand_label: String,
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
    preparing: bool,
    admit_href: String,
    connected_href: String,
    presence_href: String,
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
    other_speaking: bool,
    participants: String,
    requests: String,
    teacher_initial: String,
    child_initial: String,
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
    let endpoints = lesson_href.split('?').next().unwrap_or(&lesson_href);
    let admit_href = format!("{endpoints}/admit");
    let connected_href = format!("{endpoints}/connected");
    let presence_href = format!("{endpoints}/presence");
    let realtime = room.realtime;
    let format = SchoolFormat::new(&request.actor.school, tr);
    let initial = |name: &str| name.chars().next().map(String::from).unwrap_or_default();
    let counted = |key: &str, count: usize| {
        tr.t_args(key, &i18n::Args::new().str("count", format.digits(&count.to_string())))
    };
    let participants = counted("voice-participants", room.pupils.iter().filter(|seat| seat.joined).count() + 1);
    let requests = counted("voice-requests", room.pupils.iter().filter(|seat| seat.hand).count());
    let teacher_initial = initial(&room.card.teacher);
    let child_initial = child.map(|pupil| initial(&pupil.name)).unwrap_or_default();
    // Seats arrive in hand order.
    let mut order = 0;
    let roster: Vec<CallPupil> = room
        .pupils
        .into_iter()
        .map(|seat| {
            let hand_label = if seat.hand {
                order += 1;
                tr.t_args("voice-hand-order", &i18n::Args::new().str("order", format.digits(&order.to_string())))
            } else {
                String::new()
            };
            CallPupil {
                id: seat.pupil.id,
                initial: initial(&seat.pupil.name),
                name: seat.pupil.name,
                joined: seat.joined,
                hand: seat.hand,
                hand_label,
                offered: seat.offered,
                speaking: seat.speaking,
            }
        })
        .collect();
    let page = CallPage {
        layout,
        tr,
        shell,
        title,
        back_href,
        action: lesson_href.clone(),
        lesson_href,
        mode: if realtime { "realtimekit" } else { "demo" },
        preparing: room.preparing,
        admit_href,
        connected_href,
        presence_href,
        child_id: child.map(|pupil| pupil.id.to_string()).unwrap_or_default(),
        child_name: child.map(|pupil| pupil.name.clone()).unwrap_or_default(),
        teacher: room.card.teacher,
        deadline: SchoolFormat::new(&request.actor.school, tr).time(room.card.deadline),
        state: if room.ended {
            "closed"
        } else if room.preparing {
            "preparing"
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
        roster,
        other_speaking: room.other_speaking,
        participants,
        requests,
        teacher_initial,
        child_initial,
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
    let mut response = no_store(render(status, &page, &HeaderMap::new())?);
    if realtime {
        response
            .extensions_mut()
            .insert(crate::http::VoiceMediaPage);
    }
    Ok(response)
}

async fn call(
    auth: Auth,
    State(config): State<Config>,
    Path(path): Path<HashMap<String, String>>,
    Query(query): Query<HashMap<String, String>>,
    Extension(db): Extension<Db>,
) -> Result<Response, Problem> {
    require_voice(&auth, &config)?;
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
    State(config): State<Config>,
    provider: Option<Extension<RealtimeKit>>,
    Path(path): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    require_voice(&auth, &config)?;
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
        Some("decline") => Action::Decline,
        Some("mute") => Action::Mute,
        Some("host_mute") => Action::ToggleHostMute,
        Some("end_turn") => Action::EndTurn(target()?),
        Some("remove") => Action::Remove(target()?),
        Some("leave") => Action::Leave,
        Some("end") if form.get("confirmed") == Some("1") => Action::End,
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };

    if !cfg!(feature = "demo") {
        let Extension(provider) = provider.ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
        return live_action(&auth, &db, &provider, lesson, child, action, generation).await;
    }
    let mut conn = db.lease().await.map_err(|error| auth.internal(error))?;
    let request = auth.begin(&mut conn).await?;
    let outcome = voice_lessons::act(&request, lesson, child, action, generation).await;
    let (notice, takeover) = match outcome {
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

/// The register's audio action: start, restart or return to the running broadcast.
pub async fn session_action(
    request: &Request<'_>,
    auth: &Auth,
    config: &Config,
    tr: Translator,
    session: Uuid,
) -> Result<Option<(String, String)>, Problem> {
    let school = request.actor.school_id;
    if !available(config.voice_live)
        || config.releases.lesson(school, request.actor.membership_id).await == Release::Off
    {
        return Ok(None);
    }
    // Only an environment with voice available can turn the school policy on.
    let audio = voice_lessons::session_audio(request, session)
        .await
        .map_err(|error| problem(auth, error))?;
    // A running lesson stays reachable unless switched off; starting needs a release (055).
    let may_start = releases_host(config, &request.actor).await;
    Ok(audio.filter(|audio| audio.open.is_some() || may_start).map(|audio| match audio.open {
        Some(lesson) => (lesson_href(&request.actor, lesson, None), tr.t("voice-open")),
        None => (
            setup_href(&request.actor, session),
            tr.t(if audio.restart { "voice-restart" } else { "voice-start" }),
        ),
    }))
}

pub struct HomeCard {
    pub session: Uuid,
    pub title: String,
    pub detail: String,
    pub href: String,
}

pub async fn cards(
    request: &Request<'_>,
    auth: &Auth,
    child: Option<Uuid>,
    config: &Config,
) -> Result<Vec<HomeCard>, Problem> {
    if !available(config.voice_live) || (request.actor.role == Role::Guardian && child.is_none()) {
        return Ok(Vec::new());
    }
    let cards = voice_lessons::cards(request, child)
        .await
        .map_err(|error| problem(auth, error))?;
    let mut released = Vec::with_capacity(cards.len());
    for card in cards {
        // A live lesson stays visible unless the release is explicitly off.
        if config.releases.lesson(request.actor.school_id, card.host_membership).await != Release::Off {
            released.push(card);
        }
    }
    let tr = translator_for_actor(&request.actor);
    Ok(released
        .into_iter()
        .map(|card| {
            let time = card.starts.zip(card.ends).map(|(from, to)| {
                arabic::digits::localise_digits(&format!("{}–{}", domain::timetable::format_time(from), domain::timetable::format_time(to)), tr.digits)
            });
            let child = card.pupil.as_ref().map(|pupil| pupil.name.clone());
            HomeCard {
                session: card.session_id,
                title: format!("{} · {}", card.subject, card.group),
                detail: [time, card.room, Some(card.teacher), child].into_iter().flatten().collect::<Vec<_>>().join(" · "),
                href: lesson_href(&request.actor, card.id, card.pupil.map(|pupil| pupil.id)),
            }
        })
        .collect())
}

use db::voice_lessons::media;

fn wire_response(status: StatusCode, data: serde_json::Value) -> Response {
    no_store((status, axum::Json(data)).into_response())
}

fn media_refused(auth: &Auth, error: Refusal) -> Result<Response, Problem> {
    match error {
        Refusal::TakeoverRequired(generation) => Ok(wire_response(
            StatusCode::CONFLICT,
            json!({"code": "takeover_required", "generation": generation}),
        )),
        Refusal::Stale | Refusal::Conflict => Ok(wire_response(
            StatusCode::CONFLICT,
            json!({"code": "admission_changed"}),
        )),
        error => Err(problem(auth, error)),
    }
}

#[derive(Clone, Copy)]
pub struct VoiceProviderFailure {
    pub operation: &'static str,
    pub error: crate::realtimekit::Error,
}

fn provider_unavailable(operation: &'static str, error: crate::realtimekit::Error) -> Response {
    let mut response = wire_response(
        StatusCode::SERVICE_UNAVAILABLE,
        json!({"code": "voice_provider_unavailable"}),
    );
    response
        .extensions_mut()
        .insert(VoiceProviderFailure { operation, error });
    response
}

async fn admit(
    auth: Auth,
    State(config): State<Config>,
    Path(path): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    provider: Option<Extension<RealtimeKit>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let Extension(provider) = provider
        .filter(|_| config.voice_live && !cfg!(feature = "demo"))
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let lesson = id(&auth, path.get("lessonId").map(String::as_str))?;
    let form = Form::parse(&body);
    let child = child_of(&auth, form.get("child"))?;
    let generation = form
        .get("generation")
        .and_then(|value| value.parse::<i64>().ok());
    let command = form.get("command");
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let request = auth.begin(&mut conn).await?;
    let room = voice_lessons::room(&request, lesson, child)
        .await
        .map_err(|e| problem(&auth, e))?;
    if room.ended || !room.realtime {
        return Err(auth.problem(ProblemCode::NotFound));
    }
    refuse_withdrawn(&auth, &config, request.actor.school_id, room.card.host_membership).await?;
    let action = match command {
        Some("join") => Action::Join,
        Some("takeover") => {
            Action::Takeover(generation.ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?)
        }
        Some("reconnect") if room.joined && generation == Some(room.generation) => {
            Action::Takeover(room.generation)
        }
        Some("reconnect") => Action::Join,
        Some("accept") => Action::Accept,
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };
    if room.host
        && media::host_meeting(&request, lesson)
            .await
            .map_err(|e| problem(&auth, e))?
            .is_none()
    {
        request.commit().await.map_err(|e| auth.internal(e))?;
        drop(conn);
        let meeting = match provider.create_meeting(lesson).await {
            Ok(meeting) => meeting,
            Err(error) => return Ok(provider_unavailable("voice_create_meeting", error)),
        };
        let persisted = async {
            let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
            let request = auth.begin(&mut conn).await?;
            let stored = media::record_meeting(&request, lesson, meeting)
                .await
                .map_err(|e| problem(&auth, e))?;
            request.commit().await.map_err(|e| auth.internal(e))?;
            Ok::<_, Problem>(stored)
        }
        .await;
        match persisted {
            Ok(stored) if stored == meeting => {}
            other => {
                let _ = provider.end(meeting).await;
                other?;
            }
        }
        conn = db.lease().await.map_err(|e| auth.internal(e))?;
    } else {
        request.commit().await.map_err(|e| auth.internal(e))?;
    }
    let request = auth.begin(&mut conn).await?;
    let reservation =
        match media::reserve_admission(&request, lesson, child, action, generation).await {
            Ok(value) => value,
            Err(error) => return media_refused(&auth, error),
        };
    request.commit().await.map_err(|e| auth.internal(e))?;
    drop(conn);
    let preset = match reservation.preset {
        media::Preset::Host => VoiceRole::Host,
        media::Preset::Listener => VoiceRole::Listener,
        media::Preset::Speaker => VoiceRole::Speaker,
    };
    let issued = async {
        if let Some(old) = reservation.old_participant {
            provider.revoke(reservation.meeting, old).await?;
        }
        let expires = (crate::web::attendance_ui::now_utc(&config)
            + chrono::TimeDelta::seconds(30))
        .min(room.card.deadline);
        provider
            .admit(reservation.meeting, reservation.alias, preset, expires)
            .await
    }
    .await;
    let issued = match issued {
        Ok(issued) => issued,
        Err(error) => {
            if let Ok(mut conn) = db.lease().await
                && let Ok(request) = auth.begin(&mut conn).await
                && media::abort_admission(&request, lesson, &reservation)
                    .await
                    .is_ok()
            {
                let _ = request.commit().await;
            }
            return Ok(provider_unavailable("voice_admit_participant", error));
        }
    };
    let persisted = async {
        let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
        let request = auth.begin(&mut conn).await?;
        media::finish_admission(&request, lesson, &reservation, issued.participant_id)
            .await
            .map_err(|e| problem(&auth, e))?;
        request.commit().await.map_err(|e| auth.internal(e))
    }
    .await;
    if let Err(error) = persisted {
        let _ = provider
            .revoke(reservation.meeting, issued.participant_id)
            .await;
        return Err(error);
    }
    Ok(wire_response(
        StatusCode::OK,
        json!({
            "token": issued.token, "generation": reservation.generation,
            "maySpeak": !matches!(preset, VoiceRole::Listener)
        }),
    ))
}

async fn connected(
    auth: Auth,
    State(config): State<Config>,
    Path(path): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    provider: Option<Extension<RealtimeKit>>,
    queue: Option<Extension<EventsQueue>>,
    body: Bytes,
) -> Result<Response, Problem> {
    let Extension(provider) = provider
        .filter(|_| config.voice_live && !cfg!(feature = "demo"))
        .ok_or_else(|| auth.problem(ProblemCode::NotFound))?;
    let lesson = id(&auth, path.get("lessonId").map(String::as_str))?;
    let form = Form::parse(&body);
    let child = child_of(&auth, form.get("child"))?;
    let generation: i64 = form
        .get("generation")
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))?;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let request = auth.begin(&mut conn).await?;
    let room = voice_lessons::room(&request, lesson, child)
        .await
        .map_err(|e| problem(&auth, e))?;
    if !room.realtime || !room.joined || room.ended || room.generation != generation {
        return media_refused(&auth, Refusal::Stale);
    }
    if !room.host {
        return Ok(no_store(StatusCode::NO_CONTENT.into_response()));
    }
    let (meeting, alias) = media::host_admission(&request, lesson, generation)
        .await
        .map_err(|e| problem(&auth, e))?;
    request.commit().await.map_err(|e| auth.internal(e))?;
    drop(conn);
    match provider.verify_connected(meeting, alias).await {
        Ok(true) => {}
        Ok(false) => return media_refused(&auth, Refusal::Conflict),
        Err(error) => return Ok(provider_unavailable("voice_verify_host", error)),
    }
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let request = auth.begin(&mut conn).await?;
    let activated = media::activate(&request, lesson, generation)
        .await
        .map_err(|e| problem(&auth, e))?;
    let intent = if activated {
        db::inbox::dispatch::voice_started(&request, lesson)
            .await
            .map_err(|e| auth.internal(e))?
    } else {
        None
    };
    let room = voice_lessons::room(&request, lesson, None)
        .await
        .map_err(|e| problem(&auth, e))?;
    let school = request.actor.school_id;
    request.commit().await.map_err(|e| auth.internal(e))?;
    drop(conn);
    let queue = queue.as_ref().map(|Extension(value)| value);
    crate::inbox::delivery::announce(queue, school, intent).await;
    schedule_expiry(queue, school, lesson, room.card.deadline, &config).await;
    Ok(no_store(StatusCode::NO_CONTENT.into_response()))
}

/// 052 FR-021: visible or away, from the device that holds the seat.
async fn presence(
    auth: Auth,
    State(config): State<Config>,
    Path(path): Path<HashMap<String, String>>,
    Extension(db): Extension<Db>,
    body: Bytes,
) -> Result<Response, Problem> {
    require_voice(&auth, &config)?;
    let lesson = id(&auth, path.get("lessonId").map(String::as_str))?;
    let form = Form::parse(&body);
    let child = child_of(&auth, form.get("child"))?;
    let number = |name| {
        form.get(name)
            .and_then(|value| value.parse::<i64>().ok())
            .ok_or_else(|| auth.problem(ProblemCode::ValidationFailed))
    };
    let (generation, sequence) = (number("generation")?, number("sequence")?);
    let away = match form.get("view") {
        Some("away") => true,
        Some("visible") => false,
        _ => return Err(auth.problem(ProblemCode::ValidationFailed)),
    };
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let request = auth.begin(&mut conn).await?;
    if let Err(error) = media::presence(&request, lesson, child, generation, sequence, away).await {
        return media_refused(&auth, error);
    }
    request.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(StatusCode::NO_CONTENT.into_response()))
}

async fn schedule_expiry(
    queue: Option<&EventsQueue>,
    school_id: Uuid,
    lesson_id: Uuid,
    deadline: chrono::DateTime<chrono::Utc>,
    config: &Config,
) {
    if let Some(queue) = queue {
        let millis = (deadline - crate::web::attendance_ui::now_utc(config)).num_milliseconds();
        let delay = u32::try_from(millis.max(1))
            .unwrap_or(u32::MAX)
            .div_ceil(1000);
        let _ = queue
            .send_inbox_delayed(
                &[crate::inbox::delivery::Work::VoiceExpiry {
                    school_id,
                    lesson_id,
                }],
                delay,
            )
            .await;
    }
}

async fn live_action(
    auth: &Auth,
    db: &Db,
    provider: &RealtimeKit,
    lesson: Uuid,
    child: Option<Uuid>,
    action: Action,
    generation: Option<i64>,
) -> Result<Response, Problem> {
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let request = auth.begin(&mut conn).await?;
    let moderation = media::moderation_targets(&request, lesson, child, action, generation)
        .await
        .map_err(|e| problem(auth, e))?;
    request.commit().await.map_err(|e| auth.internal(e))?;
    drop(conn);
    let changed = async {
        if moderation.close_meeting {
            provider.end(moderation.meeting).await?;
        } else {
            for participant in &moderation.participants {
                provider.revoke(moderation.meeting, *participant).await?;
            }
        }
        Ok::<(), crate::realtimekit::Error>(())
    }
    .await;
    let mut conn = db.lease().await.map_err(|e| auth.internal(e))?;
    let request = auth.begin(&mut conn).await?;
    if let Err(error) = changed {
        media::abort_moderation(&request, lesson, &moderation)
            .await
            .map_err(|e| problem(auth, e))?;
        request.commit().await.map_err(|e| auth.internal(e))?;
        return Ok(provider_unavailable("voice_moderation", error));
    }
    media::apply_moderation(&request, lesson, child, action, generation, &moderation)
        .await
        .map_err(|e| problem(auth, e))?;
    let href = lesson_href(&request.actor, lesson, child);
    request.commit().await.map_err(|e| auth.internal(e))?;
    Ok(no_store(see_other(&href)))
}
