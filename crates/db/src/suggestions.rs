//! The suggestion box (feature 030; data-model.md). Callers check [`access`] first; the queries
//! narrow to the author's own rows, and row-level security does so again.
//! After a [`Refusal`] the caller drops the transaction and begins another one.

use chrono::{DateTime, Utc};
use domain::suggestions::{self as rules, Access, Facts, Invalid, State};
use serde_json::json;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, audit};
use crate::context::{Actor, Request};
use crate::{Error, Result};

/// Needs a reason (`audit::REASON_REQUIRED`).
pub const PARTICIPATION_CHANGED: &str = "suggestion.participation_changed";

#[derive(Clone, Debug)]
pub struct Suggestion {
    pub id: Uuid,
    pub title: Option<String>,
    pub body: String,
    pub sent_at: DateTime<Utc>,
    /// The day of `sent_at` in the school's timezone.
    pub sent_on: chrono::NaiveDate,
    pub state: State,
    pub version: i32,
    /// A decision the author has not opened.
    pub unseen: bool,
    pub author_role: String,
    pub author_name: String,
}

#[derive(Clone, Debug)]
pub struct Event {
    pub state: State,
    pub explanation: Option<String>,
    pub correction_reason: Option<String>,
    pub at: DateTime<Utc>,
    pub on: chrono::NaiveDate,
}

#[derive(Debug)]
pub enum Refusal {
    /// No relationship, or the school has not opened the box to this role.
    NotAllowed,
    NotFound,
    /// Someone else acted since the version the person saw, or the id belongs to another send.
    Stale,
    Invalid(Invalid),
    Db(Error),
}

impl From<Error> for Refusal {
    fn from(e: Error) -> Self {
        Refusal::Db(e)
    }
}

impl From<tokio_postgres::Error> for Refusal {
    fn from(e: tokio_postgres::Error) -> Self {
        Refusal::Db(Error::Postgres(e))
    }
}

const SELECT: &str = "SELECT s.id, s.body, s.sent_at, (s.sent_at AT TIME ZONE c.timezone)::date, s.state, s.version, \
    coalesce(s.decided_version > s.seen_version, false), s.author_role::text, coalesce(p.name_ar, p.name_latin, ''), s.title \
    FROM suggestions s JOIN persons p ON p.school_id = s.school_id AND p.id = s.author_person_id \
    JOIN schools c ON c.id = s.school_id";

/// Anyone but the director reads only what they sent in this role (FR-004).
const MINE: &str = "($1::text = 'director' OR (s.author_person_id = $2 AND s.author_role::text = $1))";

fn state(text: &str) -> Result<State> {
    State::parse(text).ok_or_else(|| Error::Data(format!("unknown suggestion state `{text}`")))
}

fn from_row(r: &tokio_postgres::Row) -> Result<Suggestion> {
    Ok(Suggestion {
        id: r.try_get(0)?,
        body: r.try_get(1)?,
        sent_at: r.try_get(2)?,
        sent_on: r.try_get(3)?,
        state: state(r.try_get(4)?)?,
        version: r.try_get(5)?,
        unseen: r.try_get(6)?,
        author_role: r.try_get(7)?,
        author_name: r.try_get(8)?,
        title: r.try_get(9)?,
    })
}

/// The columns of `app.suggestion_facts()`, in [`facts`]'s order.
pub(crate) const FACTS: &str = "f.teaching, f.guardian, f.staff_enabled, f.guardians_enabled, f.history";

pub(crate) fn facts(r: &tokio_postgres::Row) -> Result<Facts> {
    Ok(Facts {
        teaching: r.try_get("teaching")?,
        guardian: r.try_get("guardian")?,
        staff_enabled: r.try_get("staff_enabled")?,
        guardians_enabled: r.try_get("guardians_enabled")?,
        history: r.try_get("history")?,
    })
}

/// What this person may do, from the records as they are now ([`domain::suggestions::access`]).
pub async fn access(tx: &impl GenericClient, a: &Actor) -> Result<Access> {
    let rows = tx.query_typed(&format!("SELECT {FACTS} FROM app.suggestion_facts() f"), &[]).await?;
    Ok(rules::access(a.role, rows.first().map(facts).transpose()?.unwrap_or_default()))
}

/// The person's own entries in this role, newest activity first.
pub async fn mine(req: &Request<'_>, limit: i64, offset: i64) -> Result<Vec<Suggestion>> {
    let a = &req.actor;
    let rows = req
        .tx
        .query_typed(
            &format!("{SELECT} WHERE {MINE} ORDER BY s.activity_at DESC, s.id DESC LIMIT $3 OFFSET $4"),
            &[(&a.role.as_str(), Type::TEXT), (&a.person_id, Type::UUID), (&limit, Type::INT8), (&offset, Type::INT8)],
        )
        .await?;
    rows.iter().map(from_row).collect()
}

/// The director's queue: open ones oldest first, answered ones most recently answered first (FR-005).
pub async fn queue(tx: &impl GenericClient, answered: bool, limit: i64, offset: i64) -> Result<Vec<Suggestion>> {
    let order = if answered { "s.activity_at DESC, s.id DESC" } else { "s.sent_at, s.id" };
    let rows = tx
        .query_typed(
            &format!("{SELECT} WHERE (s.decided_version IS NOT NULL) = $1 ORDER BY {order} LIMIT $2 OFFSET $3"),
            &[(&answered, Type::BOOL), (&limit, Type::INT8), (&offset, Type::INT8)],
        )
        .await?;
    rows.iter().map(from_row).collect()
}

pub async fn get(req: &Request<'_>, id: Uuid) -> Result<Option<Suggestion>> {
    let a = &req.actor;
    let rows = req
        .tx
        .query_typed(
            &format!("{SELECT} WHERE {MINE} AND s.id = $3"),
            &[(&a.role.as_str(), Type::TEXT), (&a.person_id, Type::UUID), (&id, Type::UUID)],
        )
        .await?;
    rows.first().map(from_row).transpose()
}

/// Every dated action on these suggestions, oldest first.
pub async fn events(tx: &impl GenericClient, ids: &[Uuid]) -> Result<Vec<(Uuid, Event)>> {
    let rows = tx
        .query_typed(
            "SELECT e.suggestion_id, e.state, e.explanation, e.correction_reason, e.at, (e.at AT TIME ZONE c.timezone)::date \
               FROM suggestion_events e JOIN schools c ON c.id = e.school_id \
              WHERE e.suggestion_id = ANY($1) ORDER BY e.suggestion_id, e.version",
            &[(&ids, Type::UUID_ARRAY)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            let event = Event {
                state: state(r.try_get(1)?)?,
                explanation: r.try_get(2)?,
                correction_reason: r.try_get(3)?,
                at: r.try_get(4)?,
                on: r.try_get(5)?,
            };
            Ok((r.try_get(0)?, event))
        })
        .collect()
}

/// Records a suggestion under the form's id. Sending the same id again returns the first receipt;
/// eligibility is checked every time (FR-003).
/// `title` is already in its stored form ([`domain::inbox::title`]).
pub async fn send(req: &Request<'_>, id: Uuid, body: &str, title: Option<&str>) -> std::result::Result<Suggestion, Refusal> {
    if !access(&req.tx, &req.actor).await?.can_send {
        return Err(Refusal::NotAllowed);
    }
    let a = &req.actor;
    let inserted = req.tx
        .execute_typed(
            "INSERT INTO suggestions (id, school_id, author_person_id, author_role, body, title) \
             VALUES ($1, $2, $3, $4::role, $5, $6) ON CONFLICT (id) DO NOTHING",
            &[
                (&id, Type::UUID),
                (&a.school_id, Type::UUID),
                (&a.person_id, Type::UUID),
                (&a.role.as_str(), Type::TEXT),
                (&body, Type::TEXT),
                (&title, Type::TEXT),
            ],
        )
        .await?;
    if inserted == 1 {
        let directors = req.tx.query_typed(
            "SELECT id FROM memberships WHERE school_id = app.current_school_id() AND role = 'director'",
            &[],
        ).await?;
        let members: Vec<Uuid> = directors.iter().map(|row| row.get(0)).collect();
        crate::notification_center::project(
            &req.tx, &members, crate::notification_center::Kind::Suggestion, id, &[id],
        ).await?;
    }
    get(req, id).await?.ok_or(Refusal::Stale)
}

/// Marks the author's answer as read. A director's read writes nothing (FR-005).
pub async fn mark_seen(req: &Request<'_>, id: Uuid) -> Result<()> {
    let a = &req.actor;
    req.tx
        .execute_typed(
            "UPDATE suggestions SET seen_version = version \
              WHERE id = $1 AND author_person_id = $2 AND author_role::text = $3 AND seen_version < version",
            &[(&id, Type::UUID), (&a.person_id, Type::UUID), (&a.role.as_str(), Type::TEXT)],
        )
        .await?;
    Ok(())
}

/// The director's action on the version they saw (FR-006).
pub async fn act(
    req: &Request<'_>,
    id: Uuid,
    seen: i32,
    to: State,
    explanation: &str,
    reason: &str,
) -> std::result::Result<(), Refusal> {
    let current = get(req, id).await?.ok_or(Refusal::NotFound)?;
    if current.version != seen {
        return Err(Refusal::Stale);
    }
    let action = rules::act(current.state, to, explanation, reason).map_err(Refusal::Invalid)?;
    let decision = action.state.decided();
    let moved = req
        .tx
        .execute_typed(
            "UPDATE suggestions SET state = $3, version = version + 1, activity_at = now(), \
                    decided_version = CASE WHEN $4 THEN version + 1 ELSE decided_version END \
              WHERE id = $1 AND version = $2",
            &[(&id, Type::UUID), (&seen, Type::INT4), (&action.state.as_str(), Type::TEXT), (&decision, Type::BOOL)],
        )
        .await?;
    if moved == 0 {
        return Err(Refusal::Stale);
    }
    req.tx
        .execute_typed(
            "INSERT INTO suggestion_events (school_id, suggestion_id, version, state, explanation, correction_reason, actor_membership_id) \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
            &[
                (&req.actor.school_id, Type::UUID),
                (&id, Type::UUID),
                (&(seen + 1), Type::INT4),
                (&action.state.as_str(), Type::TEXT),
                (&action.explanation, Type::TEXT),
                (&action.correction_reason, Type::TEXT),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await?;
    Ok(())
}

/// Which optional audiences may send: (office staff, guardians). Both off until a director says so.
pub async fn participation(tx: &impl GenericClient) -> Result<(bool, bool)> {
    let rows = tx.query_typed("SELECT staff_enabled, guardians_enabled FROM suggestion_participation", &[]).await?;
    Ok(match rows.first() {
        Some(r) => (r.try_get(0)?, r.try_get(1)?),
        None => (false, false),
    })
}

/// Changes who may send, with the director's reason (FR-001). An unchanged choice records nothing.
pub async fn set_participation(req: &Request<'_>, staff: bool, guardians: bool, reason: &str) -> std::result::Result<(), Refusal> {
    let reason = rules::text(reason).ok_or(Refusal::Invalid(Invalid::Reason))?;
    let (was_staff, was_guardians) = participation(&req.tx).await?;
    if (was_staff, was_guardians) == (staff, guardians) {
        return Ok(());
    }
    req.tx
        .execute_typed(
            "INSERT INTO suggestion_participation (school_id, staff_enabled, guardians_enabled) VALUES ($1, $2, $3) \
             ON CONFLICT (school_id) DO UPDATE SET staff_enabled = $2, guardians_enabled = $3",
            &[(&req.actor.school_id, Type::UUID), (&staff, Type::BOOL), (&guardians, Type::BOOL)],
        )
        .await?;
    let event = AuditEvent::new(PARTICIPATION_CHANGED, "suggestion_participation", req.actor.school_id)
        .reason(&reason)
        .change("staff", json!(was_staff), json!(staff))
        .change("guardians", json!(was_guardians), json!(guardians));
    audit(&req.tx, req, req.request_id, &event).await?;
    Ok(())
}
