//! Transactional live wakes (031 FR-007). Mobile push uses the shared inbox dispatcher.

use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::conversations::Refusal;

pub struct DeliveryRow {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub cursor_membership_id: Option<Uuid>,
}

pub(crate) async fn enqueue_in_tx(
    tx: &impl GenericClient,
    conversation_id: Uuid,
    change_pos: i64,
) -> Result<(), Refusal> {
    tx.execute_typed(
        "INSERT INTO conversation_delivery_outbox (id, school_id, conversation_id, change_pos, channel)
         VALUES (app.uuid_v7(), app.current_school_id(), $1, $2, 'live')
         ON CONFLICT (school_id, conversation_id, change_pos, channel) DO NOTHING",
        &[(&conversation_id, Type::UUID), (&change_pos, Type::INT8)],
    ).await?;
    Ok(())
}

/// Lists incomplete delivery rows for the current school (bounded sweep).
pub async fn pending_for_school(
    tx: &impl GenericClient,
    max_attempts: i16,
    limit: i64,
) -> Result<Vec<DeliveryRow>, Refusal> {
    let rows = tx
        .query_typed(
            "SELECT id, conversation_id, cursor_membership_id
             FROM conversation_delivery_outbox
             WHERE school_id = app.current_school_id()
               AND channel = 'live' AND NOT complete
               AND attempts < $1
             ORDER BY created_at, id
             LIMIT $2",
            &[(&max_attempts, Type::INT2), (&limit, Type::INT8)],
        )
        .await?;
    Ok(rows
        .into_iter()
        .map(|r| DeliveryRow {
            id: r.get(0),
            conversation_id: r.get(1),
            cursor_membership_id: r.get(2),
        })
        .collect())
}

pub async fn mark_attempt(
    tx: &impl GenericClient,
    outbox_id: Uuid,
    cursor: Option<Uuid>,
    complete: bool,
) -> Result<(), Refusal> {
    tx.query_typed(
        "UPDATE conversation_delivery_outbox
         SET cursor_membership_id = $2,
             attempts = attempts + 1,
             complete = $3,
             last_enqueued_at = now()
         WHERE school_id = app.current_school_id() AND id = $1",
        &[
            (&outbox_id, Type::UUID),
            (&cursor, Type::UUID),
            (&complete, Type::BOOL),
        ],
    )
    .await?;
    Ok(())
}

/// Resolves a bounded chunk of currently eligible adult membership IDs after `after_membership_id`.
pub async fn next_dispatch_batch(
    tx: &impl GenericClient,
    conversation_id: Uuid,
    after_membership_id: Option<Uuid>,
    limit: i64,
) -> Result<Vec<Uuid>, Refusal> {
    let all = crate::conversations::access::eligible_membership_ids(
        tx,
        conversation_id,
        false,
        None,
        500,
    )
    .await?;
    Ok(all
        .into_iter()
        .filter(|id| after_membership_id.is_none_or(|after| *id > after))
        .take(limit.max(0) as usize)
        .collect())
}
