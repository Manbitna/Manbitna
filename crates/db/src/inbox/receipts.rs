use serde_json::json;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::context::Request;
use crate::inbox::{Refusal, access::PUBLISH_SCOPE, commands::reserve, notices::NOTICE_SCOPE};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReceiptEvent {
    Opened,
    Acknowledged,
}

impl ReceiptEvent {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Opened => "opened",
            Self::Acknowledged => "acknowledged",
        }
    }
}

/// Records an opening or an acknowledgement of the current revision for the signed-in recipient.
///
/// The two are separate immutable facts (005 FR-011, FR-012), one per kind, version (`ack_epoch`) and
/// recipient. Opening never acknowledges. One explicit acknowledgement also records the opening that
/// is missing, in the same statement, so a reader who acts on a notice they have really read is never
/// asked to "open" it first (015 FR-026); an opening that is already there is kept, not repeated.
/// Access is read again here, through the same scope as the notice page: a notice that is not the
/// caller's, an archived one and a stale revision record nothing.
pub async fn record_receipt(
    req: &Request<'_>,
    notice: Uuid,
    sequence: i32,
    key: Uuid,
    event: ReceiptEvent,
) -> Result<ReceiptEvent, Refusal> {
    if sequence < 1 {
        return Err(Refusal::Invalid);
    }
    let kind = event.as_str();
    let command = reserve(
        req,
        kind,
        key,
        &json!([notice, sequence]),
        Some(notice),
        sequence,
    )
    .await?;
    super::notices::lock_revision(req, notice).await?;
    let sql = format!("{PUBLISH_SCOPE}{NOTICE_SCOPE}
        , target AS (
            SELECT r.*, r.sequence = $2 AND (NOT r.archived) AND
                   ($3 = 'opened' OR r.request_acknowledgement) AS allowed
            FROM readable r WHERE r.id = $1 AND r.is_recipient
        ), inserted AS (
            INSERT INTO inbox_recipient_receipts (id, school_id, recipient_id, ack_epoch, event_kind, actor_id)
            SELECT app.uuid_v7(), app.current_school_id(), t.recipient_id, t.ack_epoch, k.kind, app.current_membership_id()
            FROM target t
            CROSS JOIN LATERAL unnest(CASE WHEN $3 = 'acknowledged'
                THEN ARRAY['opened', 'acknowledged'] ELSE ARRAY['opened'] END) AS k(kind)
            WHERE t.allowed AND NOT $4
            ON CONFLICT (school_id, recipient_id, ack_epoch, event_kind) DO NOTHING
        )
        SELECT sequence, allowed, state FROM target");
    let rows = req
        .tx
        .query_typed(
            &sql,
            &[
                (&notice, Type::UUID),
                (&sequence, Type::INT4),
                (&kind, Type::TEXT),
                (&command.replay, Type::BOOL),
            ],
        )
        .await?;
    let row = rows.first().ok_or(Refusal::Missing)?;
    if row.get::<_, i32>(0) != sequence {
        return Err(Refusal::Revision);
    }
    if !row.get::<_, bool>(1) {
        return Err(Refusal::AcknowledgementUnavailable);
    }
    if event == ReceiptEvent::Acknowledged || row.get::<_, &str>(2) == "acknowledged" {
        Ok(ReceiptEvent::Acknowledged)
    } else {
        Ok(ReceiptEvent::Opened)
    }
}
