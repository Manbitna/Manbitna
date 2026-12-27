//! Database layer for school conversations (feature 031, FR-001–FR-011).
//!
//! Every operation runs inside 001's [`Request`] transaction (`app.current_school_id()`,
//! `app.current_membership_id()`, `app.current_person_id()`, `app.current_actor_role()`).
//! Access is re-checked against live school relationships on every read, write, vote, search,
//! and delivery dispatch.

pub mod access;
pub mod direct;
pub mod messages;
pub mod moderation;
pub mod outbox;
pub mod posts;
pub mod rooms;
pub mod search;
pub mod settings;

use serde_json::Value;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Error;
use crate::context::Request;

pub mod actions {
    pub const SETTINGS_UPDATED: &str = "conversation.settings_updated";
    pub const ROOM_CREATED: &str = "conversation.room_created";
    pub const MODERATED: &str = "conversation.moderated";
    pub const CORRECTED: &str = "conversation.corrected";
}

#[derive(Debug)]
pub enum Refusal {
    Forbidden,
    Missing,
    Invalid,
    Closed,
    Disabled,
    PreviewChanged,
    KeyReused,
    Conflict,
    Db(Error),
}

impl From<Error> for Refusal {
    fn from(err: Error) -> Self {
        Self::Db(err)
    }
}

impl From<tokio_postgres::Error> for Refusal {
    fn from(err: tokio_postgres::Error) -> Self {
        Self::Db(Error::Postgres(err))
    }
}

pub(crate) struct Receipt {
    pub id: Uuid,
    pub replay: bool,
}

/// Idempotency reservation on `conversation_write_receipts`, scoped to `(school_id, membership_id, client_id)`.
/// A matching `client_id` with a different payload digest returns `Refusal::KeyReused` (409).
pub(crate) async fn reserve_receipt(
    req: &Request<'_>,
    client_id: Uuid,
    operation: &str,
    conversation_id: Option<Uuid>,
    payload: &Value,
    new_result_id: Uuid,
) -> Result<Receipt, Refusal> {
    let rows = req
        .tx
        .query_typed(
            "INSERT INTO conversation_write_receipts (
                school_id, membership_id, client_id, operation, conversation_id,
                payload_digest, result_id, result_pos
             )
             VALUES (
                app.current_school_id(), app.current_membership_id(), $1, $2, $3,
                sha256(convert_to($4::jsonb::text, 'UTF8')), $5, 0
             )
             ON CONFLICT (school_id, membership_id, client_id) DO NOTHING
             RETURNING result_id, result_pos",
            &[
                (&client_id, Type::UUID),
                (&operation, Type::TEXT),
                (&conversation_id, Type::UUID),
                (payload, Type::JSONB),
                (&new_result_id, Type::UUID),
            ],
        )
        .await?;
    if let Some(row) = rows.first() {
        return Ok(Receipt {
            id: row.get(0),
            replay: false,
        });
    }

    let rows = req
        .tx
        .query_typed(
            "SELECT result_id, result_pos,
                    operation = $2
                    AND conversation_id IS NOT DISTINCT FROM $3
                    AND payload_digest = sha256(convert_to($4::jsonb::text, 'UTF8'))
             FROM conversation_write_receipts
             WHERE school_id = app.current_school_id()
               AND membership_id = app.current_membership_id()
               AND client_id = $1",
            &[
                (&client_id, Type::UUID),
                (&operation, Type::TEXT),
                (&conversation_id, Type::UUID),
                (payload, Type::JSONB),
            ],
        )
        .await?;
    let row = rows.first().ok_or(Refusal::Conflict)?;
    if !row.get::<_, bool>(2) {
        return Err(Refusal::KeyReused);
    }
    Ok(Receipt {
        id: row.get(0),
        replay: true,
    })
}
