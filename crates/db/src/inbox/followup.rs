//! Sender status follows current announcement scope and each recipient's live paths.

use serde_json::json;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, audit};
use crate::context::Request;
use crate::inbox::{Refusal, access::PUBLISH_SCOPE, commands::reserve};

const FOLLOWUP: &str = include_str!("followup.sql");

pub struct RecipientStatus {
    pub id: Uuid,
    pub label: String,
    pub role: String,
    pub state: String,
    pub active: bool,
}

pub async fn recipient_status(
    req: &Request<'_>,
    notice: Uuid,
    after: Option<Uuid>,
    limit: i64,
) -> Result<Vec<RecipientStatus>, Refusal> {
    let sql = format!("{PUBLISH_SCOPE}{FOLLOWUP},
        page AS (
            SELECT r.id, coalesce(p.name_ar, p.name_latin) AS name, r.addressed_role::text AS role, r.state,
                   EXISTS (SELECT FROM memberships m WHERE m.school_id = r.school_id AND m.person_id = r.person_id
                     AND m.role = r.addressed_role AND m.status = 'active'
                     AND daterange(m.starts_on, m.ends_on) @> r.school_day) AS active
            FROM followup_recipients r JOIN persons p ON p.school_id = r.school_id AND p.id = r.person_id
            WHERE $2::uuid IS NULL OR r.id > $2 ORDER BY r.id LIMIT $3
        )
        SELECT page.* FROM followup_notice LEFT JOIN page ON true ORDER BY page.id");
    let rows = req
        .tx
        .query_typed(
            &sql,
            &[
                (&notice, Type::UUID),
                (&after, Type::UUID),
                (&limit, Type::INT8),
            ],
        )
        .await?;
    if rows.is_empty() {
        return Err(Refusal::Missing);
    }
    Ok(rows
        .iter()
        .filter_map(|row| {
            row.get::<_, Option<Uuid>>("id").map(|id| RecipientStatus {
                id,
                label: row.get("name"),
                role: row.get("role"),
                state: row.get("state"),
                active: row.get("active"),
            })
        })
        .collect())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Reminder {
    pub id: Uuid,
    pub target_count: i64,
    pub intent_id: Option<Uuid>,
}

pub async fn remind(
    req: &Request<'_>,
    notice: Uuid,
    sequence: i32,
    key: Uuid,
) -> Result<Reminder, Refusal> {
    if sequence < 1 {
        return Err(Refusal::Invalid);
    }
    let receipt = reserve(
        req,
        "inbox.remind",
        key,
        &json!([notice, sequence]),
        None,
        sequence,
    )
    .await?;
    super::notices::lock_revision(req, notice).await?;

    if receipt.replay {
        let sql = format!("{PUBLISH_SCOPE}{FOLLOWUP}
            SELECT (SELECT count(*) FROM inbox_reminder_targets t WHERE t.school_id = n.school_id AND t.reminder_id = r.id),
                   (SELECT i.id FROM inbox_alert_intents i WHERE i.school_id = n.school_id AND i.reminder_id = r.id)
            FROM followup_notice n JOIN inbox_reminders r ON r.school_id = n.school_id AND r.notice_id = n.id
            WHERE r.id = $2 AND r.actor_id = app.current_membership_id()");
        let rows = req
            .tx
            .query_typed(&sql, &[(&notice, Type::UUID), (&receipt.id, Type::UUID)])
            .await?;
        let row = rows.first().ok_or(Refusal::Missing)?;
        return Ok(Reminder {
            id: receipt.id,
            target_count: row.get(0),
            intent_id: row.get(1),
        });
    }

    let sql = format!(
        "{PUBLISH_SCOPE}{FOLLOWUP},
        written AS (
            INSERT INTO inbox_reminders (id, school_id, notice_id, ack_epoch, actor_id)
            SELECT $3, school_id, id, ack_epoch, app.current_membership_id() FROM followup_notice
            WHERE sequence = $2 AND request_acknowledgement AND NOT archived
            RETURNING id, school_id, notice_id
        ), targets AS (
            INSERT INTO inbox_reminder_targets (id, school_id, reminder_id, recipient_id, notice_id)
            SELECT app.uuid_v7(), w.school_id, w.id, r.id, w.notice_id FROM written w
            JOIN followup_recipients r ON r.school_id = w.school_id AND r.state <> 'acknowledged'
            RETURNING id
        ), alert AS (
            INSERT INTO inbox_alert_intents (id, school_id, notice_id, revision, kind, reminder_id)
            SELECT app.uuid_v7(), school_id, notice_id, $2, 'reminder', id FROM written
            WHERE EXISTS (SELECT FROM targets) RETURNING id
        )
        SELECT sequence, request_acknowledgement AND NOT archived, (SELECT count(*) FROM targets),
               (SELECT id FROM alert) FROM followup_notice"
    );
    let rows = req
        .tx
        .query_typed(
            &sql,
            &[
                (&notice, Type::UUID),
                (&sequence, Type::INT4),
                (&receipt.id, Type::UUID),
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
    let target_count: i64 = row.get(2);
    audit(
        &req.tx,
        req,
        req.request_id,
        &AuditEvent::new("notice.reminded", "notice", notice).change(
            "recipient_count",
            serde_json::Value::Null,
            json!(target_count),
        ),
    )
    .await?;
    Ok(Reminder {
        id: receipt.id,
        target_count,
        intent_id: row.get(3),
    })
}
