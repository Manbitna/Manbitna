//! Behaviour notes, JSON API (feature 040; `specs/040-behaviour-notes/contracts/openapi.yaml`).
//!
//! Staff side: compose, preview, send, the feed and «ملاحظاتي», a note with its history, the
//! direction's actions, corrections and withdrawals, a pupil's timeline and the director's CSV
//! export. Family side: only the item-type payload behind a 005 child-specific item
//! (`getFamilyBehaviourNote`; `{itemId}` is the item's notice id). Every label is worded by the
//! school's translator for the pupil's sex (research §5). Pushes to families leave through 005's
//! alert intents, announced to the queue after the commit (FR-043).
//!
//! Known limit of the shared layer: `familyThreadId` is always null (the detail does not carry the
//! 005 private thread).

use std::collections::HashMap;

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::header::{self, HeaderValue};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{DateTime, NaiveDate, Utc};
use db::behaviour::{self as bn, Audience, Kind, NoteRow, Refusal, direction, read, send, versions};
use db::context::Request;
use i18n::Translator;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::Config;
use crate::api::reply;
use crate::auth::Auth;
use crate::behaviour::{family_motives, kind_word, motive_choices, motive_word};
use crate::http::{Db, Problem, ProblemCode, uuid_v7};
use crate::jobs::EventsQueue;
use crate::page::{display_name, translator_for_actor};

const M: &str = "/api/v1/m/{membershipId}";

pub fn routes() -> Router<Config> {
    Router::new()
        .route(&format!("{M}/students/{{studentId}}/behaviour-notes/compose"), get(compose))
        .route(&format!("{M}/students/{{studentId}}/behaviour-notes"), get(timeline))
        .route(&format!("{M}/behaviour-notes/preview"), post(preview))
        .route(&format!("{M}/behaviour-notes"), get(list).post(send_notes))
        .route(&format!("{M}/behaviour-notes/print"), post(print_notes))
        .route(&format!("{M}/behaviour-notes/export"), get(export))
        .route(&format!("{M}/behaviour-notes/{{noteId}}"), get(note))
        .route(&format!("{M}/behaviour-notes/{{noteId}}/corrections"), post(correct))
        .route(&format!("{M}/behaviour-notes/{{noteId}}/withdraw"), post(withdraw))
        .route(&format!("{M}/behaviour-notes/{{noteId}}/acknowledge"), post(acknowledge))
        .route(&format!("{M}/behaviour-notes/{{noteId}}/forward"), get(forward_preview).post(forward))
        .route(&format!("{M}/behaviour-notes/{{noteId}}/follow-up"), axum::routing::put(follow_up))
        .route(&format!("{M}/behaviour-notes/{{noteId}}/contact-outcome"), post(contact_outcome))
        .route(&format!("{M}/behaviour-notes/{{noteId}}/staff-messages"), get(staff_messages).post(staff_message))
        .route(&format!("{M}/sessions/{{sessionId}}/behaviour-note-counts"), get(lesson_counts))
        .route(&format!("{M}/family/items/{{itemId}}/behaviour-note"), get(family_note))
}

// ---------------------------------------------------------------------------------------------
// Problems: every one carries the contract's `message`.

fn with_message(mut p: Problem, key: Option<&str>) -> Problem {
    let text = key.map_or_else(|| p.title(), |k| p.translator.t(k));
    p.details.insert("message".into(), Value::String(text));
    p
}

fn fail(auth: &Auth, tr: Translator, code: ProblemCode) -> Problem {
    with_message(Problem::new(code, auth.surface, tr), None)
}

fn refused(auth: &Auth, tr: Translator, r: Refusal) -> Problem {
    if let Refusal::Db(e) = r {
        return with_message(auth.internal(e), None);
    }
    let (mut code, key) = crate::behaviour::refusal(&r);
    // The contract answers a forward of a note already with the family as a conflict.
    if matches!(r, Refusal::Invalid("already_sent")) {
        code = ProblemCode::StaleRevision;
    }
    let mut p = with_message(Problem::new(code, auth.surface, tr), key);
    if let Refusal::Invalid(field) = r {
        let text = p.details["message"].as_str().unwrap_or_default().to_owned();
        p.errors.insert(field.to_owned(), text);
    }
    p
}

fn internal(auth: &Auth, e: impl std::fmt::Display) -> Problem {
    with_message(auth.internal(e), None)
}

fn body<T: DeserializeOwned>(auth: &Auth, bytes: &[u8]) -> Result<T, Problem> {
    serde_json::from_slice(bytes).map_err(|_| fail(auth, auth.translator, ProblemCode::ValidationFailed))
}

fn path_id(auth: &Auth, p: &HashMap<String, String>, name: &str) -> Result<Uuid, Problem> {
    p.get(name)
        .and_then(|v| Uuid::parse_str(v).ok())
        .ok_or_else(|| fail(auth, auth.translator, ProblemCode::NotFound))
}

fn query_id(auth: &Auth, q: &HashMap<String, String>, name: &str) -> Result<Option<Uuid>, Problem> {
    q.get(name)
        .map(|v| Uuid::parse_str(v).map_err(|_| fail(auth, auth.translator, ProblemCode::ValidationFailed)))
        .transpose()
}

fn query_bool(auth: &Auth, q: &HashMap<String, String>, name: &str) -> Result<bool, Problem> {
    match q.get(name).map(String::as_str) {
        None | Some("false") => Ok(false),
        Some("true") => Ok(true),
        _ => Err(fail(auth, auth.translator, ProblemCode::ValidationFailed)),
    }
}

fn kind_of(auth: &Auth, code: Option<&str>) -> Result<Option<Kind>, Problem> {
    code.map(|c| Kind::parse(c).ok_or_else(|| fail(auth, auth.translator, ProblemCode::ValidationFailed)))
        .transpose()
}

/// The feed's keyset cursor: `<sent_at in µs>.<id>`.
fn cursor_text((at, id): (DateTime<Utc>, Uuid)) -> String {
    format!("{}.{id}", at.timestamp_micros())
}

fn cursor_of(text: &str) -> Option<(DateTime<Utc>, Uuid)> {
    let (at, id) = text.split_once('.')?;
    Some((DateTime::from_timestamp_micros(at.parse().ok()?)?, Uuid::parse_str(id).ok()?))
}

// ---------------------------------------------------------------------------------------------
// JSON shapes of the contract.

fn caller_name(req: &Request<'_>) -> String {
    display_name(req.actor.person_name_ar.as_deref(), req.actor.person_name_latin.as_deref())
}

/// openapi `Note.status`, the furthest state reached.
fn status(row: &NoteRow) -> &'static str {
    if row.withdrawn {
        "withdrawn"
    } else if row.family.replies > 0 {
        "replied"
    } else if row.family.acknowledged > 0 {
        "acknowledged"
    } else if row.family.opened > 0 {
        "opened"
    } else if row.forwarded {
        "forwarded"
    } else if row.direction_acknowledged {
        "acknowledged_by_direction"
    } else if row.read_by_direction {
        "read_by_direction"
    } else if row.version > 1 {
        "corrected"
    } else {
        "sent"
    }
}

/// openapi `authorGender` / `actorGender` from a person's form of address (`f`, `m`, unset).
fn gender(form: Option<&str>) -> Value {
    match form {
        Some("f") => json!("female"),
        Some("m") => json!("male"),
        _ => Value::Null,
    }
}

fn labels(tr: Translator, motives: &[String], sex: &str) -> Vec<String> {
    motives.iter().map(|m| motive_word(tr, m, sex)).collect()
}

/// openapi `Note`: at most two motives in lists (FR-019).
fn note_json(tr: Translator, row: &NoteRow) -> Value {
    let mut motives = labels(tr, &row.motives, &row.pupil.sex);
    motives.truncate(2);
    json!({
        "id": row.id,
        "studentId": row.pupil.id,
        "studentName": row.pupil.name,
        "authorName": row.author_name,
        "authorGender": gender(row.author_form.as_deref()),
        "authorRole": row.author_role,
        "kind": row.kind.code(),
        "motiveLabels": motives,
        "audience": row.audience.code(),
        "sentAt": ts(row.sent_at),
        "unread": row.unread,
        "followUpOn": row.follow_up_on.map(|d| d.to_string()),
        "status": status(row),
    })
}

/// openapi `NoteDetail`.
fn detail_json(tr: Translator, d: &direction::Detail) -> Value {
    let sex = &d.row.pupil.sex;
    let versions: Vec<Value> = d
        .versions
        .iter()
        .map(|v| {
            json!({
                "version": v.version, "kind": v.kind.code(), "motiveLabels": labels(tr, &v.motives, sex),
                "text": v.body, "reason": v.reason, "at": ts(v.at),
            })
        })
        .collect();
    // The send and each correction are versions; the db's events are the rest of the history.
    let mut events: Vec<(DateTime<Utc>, Value)> = d
        .versions
        .iter()
        .map(|v| {
            let kind = if v.version == 1 { "sent" } else { "corrected" };
            // Versions are written by the author only.
            (v.at, json!({
                "kind": kind, "actorName": v.actor_name, "actorGender": gender(d.row.author_form.as_deref()),
                "at": ts(v.at), "detail": v.reason,
            }))
        })
        .collect();
    for e in &d.events {
        let detail = match e.kind.as_str() {
            "called" => e.call_outcome.as_ref().map(|o| {
                let outcome = tr.t(&format!("contact-outcome-{o}"));
                let outcome = if outcome.starts_with("contact-outcome-") { o.clone() } else { outcome };
                match &e.call_note {
                    Some(n) => format!("{outcome} · {n}"),
                    None => outcome,
                }
            }),
            "follow_up_set" => e.follow_up_on.map(|d| d.to_string()),
            "forwarded" => e.direction_word.clone(),
            _ => e.reason.clone(),
        };
        // Installed iPhone apps refuse a kind they do not know (038 R18): a finished follow-up is a cleared one with
        // `followUpDone` (FR-045).
        let done = e.kind == "follow_up_done";
        events.push((e.at, json!({
            "kind": if done { "follow_up_cleared" } else { &e.kind }, "followUpDone": done, "actorName": e.actor_name, "actorGender": gender(e.actor_form.as_deref()),
            "at": ts(e.at), "detail": detail,
        })));
    }
    events.sort_by_key(|(at, _)| *at);
    let mut out = note_json(tr, &d.row);
    out["versions"] = json!(versions);
    out["events"] = json!(events.into_iter().map(|(_, e)| e).collect::<Vec<_>>());
    out["canCorrect"] = json!(d.may_correct);
    out["canWithdraw"] = json!(d.may_withdraw);
    out["familyThreadId"] = Value::Null;
    out
}

/// openapi `FamilyCopy` of a note's current version (preview and forward preview).
#[allow(clippy::too_many_arguments)]
fn family_copy(
    tr: Translator,
    student_name: &str,
    sex: &str,
    kind: Kind,
    motives: &[String],
    text: Option<&str>,
    author: (&str, Option<&str>, &str),
    sent_at: DateTime<Utc>,
    corrected: bool,
) -> Value {
    json!({
        "studentName": student_name,
        "kind": kind.code(),
        "kindLabel": kind_word(tr, kind),
        "motiveLabels": family_motives(tr, motives, sex),
        "text": text,
        "authorName": author.0,
        "authorGender": gender(author.1),
        "authorRole": author.2,
        "sentAt": ts(sent_at),
        "corrected": corrected,
    })
}

/// Announces the alert intents of one action after the commit (`delivery::announce_all`, one batched
/// queue call, FR-043); the sweep still picks up any the queue misses.
async fn announce(queue: Option<&EventsQueue>, school_id: Uuid, intents: Vec<Uuid>) {
    crate::behaviour::announce(queue, school_id, intents, Vec::new()).await;
}

fn now(config: &Config) -> DateTime<Utc> {
    DateTime::from_timestamp_millis(i64::try_from((config.now_ms)()).unwrap_or(0)).unwrap_or_default()
}

/// RFC 3339 in UTC, as the other APIs write times.
fn ts(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

fn ok(body: &Value) -> Response {
    reply(StatusCode::OK, body)
}

// ---------------------------------------------------------------------------------------------
// US1: compose, preview, send.

async fn compose(auth: Auth, Extension(db): Extension<Db>, Path(p): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let student = path_id(&auth, &p, "studentId")?;
    let mut conn = db.lease().await.map_err(|e| internal(&auth, e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let pupils = read::compose(&req, &[student]).await.map_err(|r| match r {
        // The contract answers "may not write about the pupil" as not found.
        Refusal::Forbidden => fail(&auth, tr, ProblemCode::NotFound),
        r => refused(&auth, tr, r),
    })?;
    req.commit().await.map_err(|e| internal(&auth, e))?;
    let Some(pupil) = pupils.first() else { return Err(fail(&auth, tr, ProblemCode::NotFound)) };
    let sex = &pupil.pupil.sex;
    let kinds: Vec<Value> = Kind::ALL
        .iter()
        .map(|k| {
            let motives: Vec<Value> = motive_choices(tr, *k, sex)
                .into_iter()
                .map(|(key, label)| json!({ "key": key, "label": label, "other": key.ends_with(".other") }))
                .collect();
            json!({ "kind": k.code(), "label": kind_word(tr, *k), "motives": motives })
        })
        .collect();
    Ok(ok(&json!({
        "studentName": pupil.pupil.name,
        "guardianRecipients": pupil.guardian_recipients,
        "kinds": kinds,
    })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewPupilBody {
    client_note_id: Uuid,
    student_id: Uuid,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewNotesBody {
    notes: Vec<NewPupilBody>,
    kind: String,
    motives: Vec<String>,
    #[serde(default)]
    text: Option<String>,
    audience: String,
    #[serde(default)]
    group_id: Option<Uuid>,
    #[serde(default)]
    session_ref: Option<Uuid>,
}

fn new_notes(auth: &Auth, bytes: &[u8]) -> Result<send::NewNotes, Problem> {
    let b: NewNotesBody = body(auth, bytes)?;
    let invalid = || fail(auth, auth.translator, ProblemCode::ValidationFailed);
    Ok(send::NewNotes {
        pupils: b
            .notes
            .iter()
            .map(|n| send::NewPupil { client_note_id: n.client_note_id, student_id: n.student_id })
            .collect(),
        kind: Kind::parse(&b.kind).ok_or_else(invalid)?,
        motives: b.motives,
        body: b.text,
        audience: Audience::parse(&b.audience).ok_or_else(invalid)?,
        group_id: b.group_id,
        session_ref: b.session_ref,
        // A slip is typed on the web only for now (061 T029).
        written_by: None,
    })
}

fn students_of(notes: &send::NewNotes) -> Vec<Uuid> {
    notes.pupils.iter().map(|p| p.student_id).collect()
}

/// The family's copy per pupil, worded for each child; writes nothing (FR-011).
async fn preview(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    bytes: Bytes,
) -> Result<Response, Problem> {
    let notes = new_notes(&auth, &bytes)?;
    let mut conn = db.lease().await.map_err(|e| internal(&auth, e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let (motives, text) = send::check(&req, &notes).await.map_err(|r| refused(&auth, tr, r))?;
    let pupils = read::compose(&req, &students_of(&notes)).await.map_err(|r| refused(&auth, tr, r))?;
    let author = caller_name(&req);
    let form = req.actor.form_of_address.clone();
    let role = req.actor.role.as_str();
    req.commit().await.map_err(|e| internal(&auth, e))?;
    let at = now(&config);
    // In the request's order: the copy has no pupil id, so position says whose it is.
    let copies: Vec<Value> = notes
        .pupils
        .iter()
        .filter_map(|n| pupils.iter().find(|p| p.pupil.id == n.student_id))
        .map(|p| family_copy(tr, &p.pupil.name, &p.pupil.sex, notes.kind, &motives, text.as_deref(), (&author, form.as_deref(), role), at, false))
        .collect();
    Ok(ok(&json!(copies)))
}

/// One note per pupil (FR-009), idempotent per `clientNoteId`. The answer is built from the input
/// and one read of the pupils, so its query count does not grow with them (FR-043); `sentAt` is
/// this request's time, also for a replayed note.
async fn send_notes(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    bytes: Bytes,
) -> Result<Response, Problem> {
    let notes = new_notes(&auth, &bytes)?;
    let mut conn = db.lease().await.map_err(|e| internal(&auth, e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let item_body = crate::behaviour::item_body(&req.actor);
    let sent = send::send(&req, &notes, crate::behaviour::keys((config.now_ms)()), &item_body)
        .await
        .map_err(|r| refused(&auth, tr, r))?;
    let pupils = read::compose(&req, &students_of(&notes)).await.map_err(|r| refused(&auth, tr, r))?;
    let author = caller_name(&req);
    let author_gender = gender(req.actor.form_of_address.as_deref());
    let role = req.actor.role.as_str();
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| internal(&auth, e))?;
    crate::behaviour::announce(queue.as_ref().map(|q| &q.0), school, sent.alert_intents, sent.staff_alerts.clone()).await;
    let at = now(&config);
    let mut motives = notes.motives.clone();
    motives.truncate(2);
    let out: Vec<Value> = sent
        .notes
        .iter()
        .map(|n| {
            let pupil = pupils.iter().find(|p| p.pupil.id == n.student_id);
            let (name, sex) = pupil.map_or(("", "male"), |p| (p.pupil.name.as_str(), p.pupil.sex.as_str()));
            json!({
                "id": n.id,
                "studentId": n.student_id,
                "studentName": name,
                "authorName": author,
                "authorGender": author_gender,
                "authorRole": role,
                "kind": notes.kind.code(),
                "motiveLabels": labels(tr, &motives, sex),
                "audience": notes.audience.code(),
                "sentAt": ts(at),
                "unread": false,
                "followUpOn": Value::Null,
                "status": "sent",
            })
        })
        .collect();
    Ok(reply(StatusCode::CREATED, &json!(out)))
}

/// FR-002's row counter: notes per pupil written in this lesson that the caller can read.
async fn lesson_counts(auth: Auth, Extension(db): Extension<Db>, Path(p): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let session = path_id(&auth, &p, "sessionId")?;
    let mut conn = db.lease().await.map_err(|e| internal(&auth, e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    if !matches!(req.actor.role, domain::Role::Teacher | domain::Role::Director) {
        return Err(fail(&auth, tr, ProblemCode::Forbidden));
    }
    let counts = read::lesson_counts(&req, session).await.map_err(|r| refused(&auth, tr, r))?;
    req.commit().await.map_err(|e| internal(&auth, e))?;
    Ok(ok(&json!(counts.iter().map(|(student, n)| json!({ "studentId": student, "count": n })).collect::<Vec<_>>())))
}

// ---------------------------------------------------------------------------------------------
// US3: the feed, a note, the direction's actions.

async fn list(auth: Auth, Extension(db): Extension<Db>, Query(q): Query<HashMap<String, String>>) -> Result<Response, Problem> {
    let filter = read::Filter {
        unread: query_bool(&auth, &q, "unread")?,
        kind: kind_of(&auth, q.get("kind").map(String::as_str))?,
        follow_up: query_bool(&auth, &q, "followUp")?,
        group: query_id(&auth, &q, "groupId")?,
        author: query_id(&auth, &q, "authorId")?,
        student: None,
        limit: None,
        before: match q.get("cursor") {
            None => None,
            Some(c) => Some(cursor_of(c).ok_or_else(|| fail(&auth, auth.translator, ProblemCode::ValidationFailed))?),
        },
    };
    let mut conn = db.lease().await.map_err(|e| internal(&auth, e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let feed = read::list(&req, &filter).await.map_err(|r| refused(&auth, tr, r))?;
    req.commit().await.map_err(|e| internal(&auth, e))?;
    Ok(ok(&json!({
        "items": feed.rows.iter().map(|r| note_json(tr, r)).collect::<Vec<_>>(),
        "next": feed.next.map(cursor_text),
        "summary": {
            "unread": feed.summary.unread,
            "incidents": feed.summary.incidents_open,
            "followUpsDue": feed.summary.follow_ups_due,
        },
    })))
}

/// Opens a note (records a staff read, FR-030).
async fn note(auth: Auth, Extension(db): Extension<Db>, Path(p): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = path_id(&auth, &p, "noteId")?;
    let mut conn = db.lease().await.map_err(|e| internal(&auth, e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let d = direction::detail(&req, id, true).await.map_err(|r| refused(&auth, tr, r))?;
    req.commit().await.map_err(|e| internal(&auth, e))?;
    Ok(ok(&detail_json(tr, &d)))
}

/// Runs one action on a note, then answers its `NoteDetail` and announces the alert intents the
/// action returned, after the commit.
async fn act<F>(
    auth: &Auth,
    db: &Db,
    queue: Option<Extension<EventsQueue>>,
    id: Uuid,
    action: F,
) -> Result<Response, Problem>
where
    F: for<'r> AsyncFnOnce(&'r Request<'_>) -> Result<Vec<Uuid>, Refusal>,
{
    let mut conn = db.lease().await.map_err(|e| internal(auth, e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let intents = action(&req).await.map_err(|r| refused(auth, tr, r))?;
    let d = direction::detail(&req, id, false).await.map_err(|r| refused(auth, tr, r))?;
    let school = req.actor.school_id;
    req.commit().await.map_err(|e| internal(auth, e))?;
    announce(queue.as_ref().map(|q| &q.0), school, intents).await;
    Ok(ok(&detail_json(tr, &d)))
}

async fn acknowledge(auth: Auth, Extension(db): Extension<Db>, Path(p): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = path_id(&auth, &p, "noteId")?;
    // The author's push on a fresh acknowledgement is the staff push, not sent from here.
    act(&auth, &db, None, id, async |req| direction::acknowledge(req, id).await.map(|_| Vec::new())).await
}

#[derive(Deserialize)]
struct FollowUpBody {
    #[serde(default)]
    on: Option<String>,
    /// FR-045: the follow-up happened.
    #[serde(default)]
    done: bool,
}

async fn follow_up(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    bytes: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&auth, &p, "noteId")?;
    let b: FollowUpBody = body(&auth, &bytes)?;
    let invalid = || fail(&auth, auth.translator, ProblemCode::ValidationFailed);
    let change = match (b.on.as_deref(), b.done) {
        (None, false) => direction::FollowUp::Clear,
        (None, true) => direction::FollowUp::Done,
        (Some(d), false) => direction::FollowUp::On(NaiveDate::parse_from_str(d, "%Y-%m-%d").map_err(|_| invalid())?),
        // A date and "it happened" together say two things.
        (Some(_), true) => return Err(invalid()),
    };
    act(&auth, &db, None, id, async |req| direction::set_follow_up(req, id, change).await.map(|_| Vec::new())).await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ContactBody {
    /// The client's id of the call: a retry records it once.
    #[serde(default)]
    id: Option<Uuid>,
    guardian_id: Uuid,
    outcome: String,
    #[serde(default)]
    note: Option<String>,
}

async fn contact_outcome(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    bytes: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&auth, &p, "noteId")?;
    let b: ContactBody = body(&auth, &bytes)?;
    if !matches!(b.outcome.as_str(), "reached" | "no_answer" | "wrong_number" | "left_message") {
        return Err(fail(&auth, auth.translator, ProblemCode::ValidationFailed));
    }
    let attempt = b.id.unwrap_or_else(|| uuid_v7((config.now_ms)()));
    let at = now(&config);
    act(&auth, &db, None, id, async |req| {
        direction::record_call(req, id, attempt, b.guardian_id, &b.outcome, b.note.as_deref(), at).await.map(|_| Vec::new())
    })
    .await
}

fn staff_message_json(m: &bn::StaffMessage) -> Value {
    json!({ "id": m.id, "senderName": m.sender_name, "text": m.body, "at": ts(m.at) })
}

async fn staff_messages(auth: Auth, Extension(db): Extension<Db>, Path(p): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = path_id(&auth, &p, "noteId")?;
    let mut conn = db.lease().await.map_err(|e| internal(&auth, e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    // The thread of a note the caller cannot read is not found (RLS narrows the messages too).
    bn::note(&req, id).await.map_err(|r| refused(&auth, tr, r))?;
    let messages = direction::staff_messages(&req, id).await.map_err(|r| refused(&auth, tr, r))?;
    req.commit().await.map_err(|e| internal(&auth, e))?;
    Ok(ok(&json!(messages.iter().map(staff_message_json).collect::<Vec<_>>())))
}

#[derive(Deserialize)]
struct StaffMessageBody {
    id: Uuid,
    text: String,
}

async fn staff_message(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    bytes: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&auth, &p, "noteId")?;
    let b: StaffMessageBody = body(&auth, &bytes)?;
    let mut conn = db.lease().await.map_err(|e| internal(&auth, e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let m = direction::send_staff_message(&req, id, b.id, &b.text).await.map_err(|r| refused(&auth, tr, r))?;
    req.commit().await.map_err(|e| internal(&auth, e))?;
    Ok(reply(StatusCode::CREATED, &staff_message_json(&m)))
}

async fn forward_preview(auth: Auth, Extension(db): Extension<Db>, Path(p): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let id = path_id(&auth, &p, "noteId")?;
    let mut conn = db.lease().await.map_err(|e| internal(&auth, e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let (row, guardians) = direction::forward_preview(&req, id).await.map_err(|r| refused(&auth, tr, r))?;
    req.commit().await.map_err(|e| internal(&auth, e))?;
    let recipients: Vec<Value> = guardians
        .iter()
        .map(|g| {
            let key = format!("relationship-{}", g.relationship.replace('_', "-"));
            json!({ "guardianId": g.guardian_id, "name": g.name, "relationship": tr.t(&key), "ticked": true })
        })
        .collect();
    let copy = family_copy(
        tr,
        &row.pupil.name,
        &row.pupil.sex,
        row.kind,
        &row.motives,
        row.body.as_deref(),
        (&row.author_name, row.author_form.as_deref(), &row.author_role),
        row.sent_at,
        row.version > 1,
    );
    Ok(ok(&json!({ "recipients": recipients, "copy": copy })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ForwardBody {
    guardian_ids: Vec<Uuid>,
    #[serde(default)]
    direction_word: Option<String>,
    ack_requested: bool,
}

async fn forward(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    Path(p): Path<HashMap<String, String>>,
    bytes: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&auth, &p, "noteId")?;
    let b: ForwardBody = body(&auth, &bytes)?;
    let (draft_key, publish_key) = (uuid_v7((config.now_ms)()), uuid_v7((config.now_ms)()));
    act(&auth, &db, queue, id, async |req| {
        let item_body = crate::behaviour::item_body(&req.actor);
        let f = direction::Forward {
            guardian_ids: &b.guardian_ids,
            direction_word: b.direction_word.as_deref(),
            ack_requested: b.ack_requested,
            draft_key,
            publish_key,
            item_body: &item_body,
        };
        direction::forward(req, id, &f).await
    })
    .await
}

// ---------------------------------------------------------------------------------------------
// US5: corrections and withdrawals.

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CorrectionBody {
    kind: String,
    motives: Vec<String>,
    #[serde(default)]
    text: Option<String>,
    reason: String,
    expected_version: i16,
}

async fn correct(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    queue: Option<Extension<EventsQueue>>,
    Path(p): Path<HashMap<String, String>>,
    bytes: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&auth, &p, "noteId")?;
    let b: CorrectionBody = body(&auth, &bytes)?;
    let kind = kind_of(&auth, Some(&b.kind))?.unwrap_or(Kind::Praise);
    let key = uuid_v7((config.now_ms)());
    act(&auth, &db, queue, id, async |req| {
        let item_body = crate::behaviour::item_body(&req.actor);
        let c = versions::Correction {
            expected_version: b.expected_version,
            kind,
            motives: &b.motives,
            body: b.text.as_deref(),
            reason: &b.reason,
            key,
            item_body: &item_body,
        };
        Ok(versions::correct(req, id, &c).await?.into_iter().collect())
    })
    .await
}

#[derive(Deserialize)]
struct WithdrawBody {
    reason: String,
}

async fn withdraw(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
    bytes: Bytes,
) -> Result<Response, Problem> {
    let id = path_id(&auth, &p, "noteId")?;
    let b: WithdrawBody = body(&auth, &bytes)?;
    act(&auth, &db, None, id, async |req| versions::withdraw(req, id, &b.reason).await.map(|_| Vec::new())).await
}

// ---------------------------------------------------------------------------------------------
// US6: a pupil's timeline and the director's export.

async fn timeline(auth: Auth, Extension(db): Extension<Db>, Path(p): Path<HashMap<String, String>>) -> Result<Response, Problem> {
    let student = path_id(&auth, &p, "studentId")?;
    let mut conn = db.lease().await.map_err(|e| internal(&auth, e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let t = read::timeline(&req, student).await.map_err(|r| match r {
        Refusal::Forbidden => fail(&auth, tr, ProblemCode::NotFound),
        r => refused(&auth, tr, r),
    })?;
    let director = req.actor.role == domain::Role::Director;
    let today = req.actor.school.today;
    req.commit().await.map_err(|e| internal(&auth, e))?;
    // The contract has one count: the current term's (the latest that has started).
    let term_counts = if director {
        t.terms
            .iter()
            .filter(|c| c.starts_on <= today)
            .max_by_key(|c| c.starts_on)
            .map_or(json!({ "praise": 0, "concern": 0, "incident": 0 }), |c| {
                json!({ "termLabel": c.label, "praise": c.praise, "concern": c.concern, "incident": c.incident })
            })
    } else {
        Value::Null
    };
    Ok(ok(&json!({
        "notes": t.rows.iter().map(|r| note_json(tr, r)).collect::<Vec<_>>(),
        "termCounts": term_counts,
    })))
}

/// The director's CSV (FR-031a): the feed's filters or a pupil, a required purpose, audited.
async fn export(
    auth: Auth,
    State(config): State<Config>,
    Extension(db): Extension<Db>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let filter = read::Filter {
        kind: kind_of(&auth, q.get("kind").map(String::as_str))?,
        group: query_id(&auth, &q, "groupId")?,
        author: query_id(&auth, &q, "authorId")?,
        student: query_id(&auth, &q, "studentId")?,
        ..read::Filter::default()
    };
    let purpose = q.get("purpose").map(String::as_str).unwrap_or_default();
    let mut conn = db.lease().await.map_err(|e| internal(&auth, e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let rows = bn::export::export(&req, &filter, purpose, uuid_v7((config.now_ms)()))
        .await
        .map_err(|r| refused(&auth, tr, r))?;
    req.commit().await.map_err(|e| internal(&auth, e))?;
    let mut response = (StatusCode::OK, crate::behaviour::export_csv(tr, &rows)).into_response();
    let h = response.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/csv; charset=utf-8"));
    h.insert(header::CONTENT_DISPOSITION, HeaderValue::from_static("attachment; filename=\"behaviour-notes.csv\""));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

// ---------------------------------------------------------------------------------------------
// US2: the family's copy behind a 005 item.

async fn family_note(
    auth: Auth,
    Extension(db): Extension<Db>,
    Path(p): Path<HashMap<String, String>>,
) -> Result<Response, Problem> {
    let notice = path_id(&auth, &p, "itemId")?;
    let mut conn = db.lease().await.map_err(|e| internal(&auth, e))?;
    let req = auth.begin(&mut conn).await?;
    let tr = translator_for_actor(&req.actor);
    let Some(copy) = read::family_note(&req, notice).await.map_err(|r| refused(&auth, tr, r))? else {
        return Err(fail(&auth, tr, ProblemCode::NotFound));
    };
    // The copy names no pupil; the guardian's own linked child does.
    let children = crate::family::children(&req, req.actor.school.today).await.map_err(|e| internal(&auth, e))?;
    req.commit().await.map_err(|e| internal(&auth, e))?;
    let name = children
        .iter()
        .find(|c| c.student_id == copy.student_id)
        .map(|c| display_name(c.name_ar.as_deref(), c.name_latin.as_deref()))
        .unwrap_or_default();
    let current = copy.current();
    let mut out = family_copy(
        tr,
        &name,
        &copy.sex,
        current.kind,
        &current.motives,
        current.body.as_deref(),
        (&copy.author_name, copy.author_form.as_deref(), &copy.author_role),
        copy.sent_at,
        copy.corrected(),
    );
    out["versions"] = json!(copy
        .versions
        .iter()
        .map(|v| json!({
            "version": v.version, "kind": v.kind.code(),
            "motiveLabels": family_motives(tr, &v.motives, &copy.sex), "text": v.body, "at": ts(v.at),
        }))
        .collect::<Vec<_>>());
    out["withdrawnReason"] = json!(copy.withdrawn_reason);
    if let Some((role, form)) = &copy.withdrawn_by {
        out["withdrawnByRole"] = json!(role);
        out["withdrawnByGender"] = gender(form.as_deref());
    }
    if let Some(word) = &copy.direction_word {
        out["directionWord"] = json!(word);
    }
    Ok(ok(&out))
}

async fn print_notes(auth: Auth, Extension(db): Extension<Db>, Extension(services): Extension<crate::services::Services>, headers: axum::http::HeaderMap, body: axum::body::Bytes) -> Result<Response, Problem> {
    let form = crate::api::read_json::<crate::api::ListPrint>(&headers, &body)?.form();
    crate::web::behaviour::print_notes(auth, &db, &services, &form).await
}
