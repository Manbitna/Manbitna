//! Transactional delivery outbox for live wakes and discreet push alerts (031 FR-007, FR-009–010).
//!
//! Never stores message bodies, author names, or private excerpts.

use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::conversations::Refusal;

#[derive(Clone, Debug)]
pub struct DeliveryRow {
    pub id: Uuid,
    pub school_id: Uuid,
    pub conversation_id: Uuid,
    pub change_pos: i64,
    pub channel: String,
    pub cursor_membership_id: Option<Uuid>,
    pub attempts: i16,
}

/// Inserts live and optional push outbox entries inside the committing transaction.
pub(crate) async fn enqueue_in_tx(
    tx: &impl GenericClient,
    conversation_id: Uuid,
    change_pos: i64,
    include_push: bool,
) -> Result<Vec<Uuid>, Refusal> {
    let mut ids = Vec::with_capacity(if include_push { 2 } else { 1 });
    let channels: &[&str] = if include_push {
        &["live", "push"]
    } else {
        &["live"]
    };
    for &channel in channels {
        let rows = tx
            .query_typed(
                "INSERT INTO conversation_delivery_outbox (
                    id, school_id, conversation_id, change_pos, channel
                 )
                 VALUES (app.uuid_v7(), app.current_school_id(), $1, $2, $3)
                 ON CONFLICT (school_id, conversation_id, change_pos, channel) DO NOTHING
                 RETURNING id",
                &[
                    (&conversation_id, Type::UUID),
                    (&change_pos, Type::INT8),
                    (&channel, Type::TEXT),
                ],
            )
            .await?;
        if let Some(row) = rows.first() {
            ids.push(row.get(0));
        }
    }
    Ok(ids)
}

/// Lists incomplete delivery rows for the current school (bounded sweep).
pub async fn pending_for_school(
    tx: &impl GenericClient,
    max_attempts: i16,
    limit: i64,
) -> Result<Vec<DeliveryRow>, Refusal> {
    let rows = tx
        .query_typed(
            "SELECT id, school_id, conversation_id, change_pos, channel, cursor_membership_id, attempts
             FROM conversation_delivery_outbox
             WHERE school_id = app.current_school_id()
               AND NOT complete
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
            school_id: r.get(1),
            conversation_id: r.get(2),
            change_pos: r.get(3),
            channel: r.get(4),
            cursor_membership_id: r.get(5),
            attempts: r.get(6),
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
/// For `push`, muted memberships are excluded (muting never affects 005 formal notices).
pub async fn next_dispatch_batch(
    tx: &impl GenericClient,
    conversation_id: Uuid,
    channel: &str,
    after_membership_id: Option<Uuid>,
    limit: i64,
) -> Result<Vec<Uuid>, Refusal> {
    let exclude_muted = channel == "push";
    let all = crate::conversations::access::eligible_membership_ids(
        tx,
        conversation_id,
        exclude_muted,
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
