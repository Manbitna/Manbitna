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
                   ($3 = 'opened' OR (r.request_acknowledgement AND r.state <> 'not_opened')) AS allowed
            FROM readable r WHERE r.id = $1 AND r.is_recipient
        ), inserted AS (
            INSERT INTO inbox_recipient_receipts (id, school_id, recipient_id, ack_epoch, event_kind, actor_id)
            SELECT app.uuid_v7(), app.current_school_id(), recipient_id, ack_epoch, $3, app.current_membership_id()
            FROM target WHERE allowed AND NOT $4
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
