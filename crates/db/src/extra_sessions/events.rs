//! The history of an extra session (FR-035; data-model.md `ExtraSessionEvent`). Insert-only: the table
//! grants `SELECT` and `INSERT` only.

use chrono::{DateTime, Utc};
use domain::extra_sessions::Channel;
use serde_json::Value;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;
use crate::timetable::name_of;

/// One history row to write.
#[derive(Clone, Debug)]
pub struct NewEvent<'a> {
    pub session_id: Uuid,
    /// `extra_session_event_kind`.
    pub kind: &'a str,
    /// `None` for the system (queue, holiday).
    pub actor: Option<Uuid>,
    pub channel: Channel,
    pub reason: Option<&'a str>,
    pub before: Option<Value>,
    pub after: Option<Value>,
    pub change_id: Option<Uuid>,
}

/// Writes one history row in the caller's transaction.
pub async fn insert(tx: &impl GenericClient, e: &NewEvent<'_>) -> Result<Uuid> {
    let channel = e.channel.as_str();
    let rows = tx.query_typed(
        "INSERT INTO extra_session_events (id, school_id, session_id, kind, actor, channel, reason, before, after, change_id) \
         VALUES (app.uuid_v7(), (SELECT app.current_school_id()), $1, $2::text::extra_session_event_kind, $3, \
                 $4::text::extra_session_channel, $5, $6, $7, $8) RETURNING id",
        &[
            (&e.session_id, Type::UUID),
            (&e.kind, Type::TEXT),
            (&e.actor, Type::UUID),
            (&channel, Type::TEXT),
            (&e.reason, Type::TEXT),
            (&e.before, Type::JSONB),
            (&e.after, Type::JSONB),
            (&e.change_id, Type::UUID),
        ],
    )
    .await?;
    Ok(rows[0].try_get(0)?)
}

/// A history row as the pages show it.
#[derive(Clone, Debug)]
pub struct Event {
    pub kind: String,
    pub actor_name: Option<String>,
    pub channel: Channel,
    pub reason: Option<String>,
    pub at: DateTime<Utc>,
}

/// The history of one session, oldest first.
pub async fn history(tx: &impl GenericClient, session_id: Uuid) -> Result<Vec<Event>> {
    let rows = tx
        .query_typed(
            "SELECT e.kind::text, pn.name_ar, pn.name_latin, e.actor IS NOT NULL, e.channel::text, e.reason, e.at \
               FROM extra_session_events e \
               LEFT JOIN memberships m ON m.school_id = e.school_id AND m.id = e.actor \
               LEFT JOIN persons pn ON pn.school_id = m.school_id AND pn.id = m.person_id \
              WHERE e.session_id = $1 ORDER BY e.at, e.id",
            &[(&session_id, Type::UUID)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            let has_actor: bool = r.try_get(3)?;
            let channel: String = r.try_get(4)?;
            Ok(Event {
                kind: r.try_get(0)?,
                actor_name: has_actor.then(|| name_of(r.get(1), r.get(2))),
                channel: Channel::parse(&channel).unwrap_or(Channel::System),
                reason: r.try_get(5)?,
                at: r.try_get(6)?,
            })
        })
        .collect()
}
