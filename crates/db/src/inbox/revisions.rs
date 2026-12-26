//! Published notices and their audiences stay immutable across corrections.

use chrono::{DateTime, Utc};
use domain::inbox::MAX_BODY;
use serde_json::json;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, audit};
use crate::context::Request;
use crate::inbox::{
    NoticeRef, Refusal, access::PUBLISH_SCOPE, commands::reserve, notices::NOTICE_SCOPE,
};

pub enum Change<'a> {
    Correct {
        /// `None` keeps the current title (old apps), blank removes it.
        title: Option<&'a str>,
        body: &'a str,
        significant: bool,
        fresh_acknowledgement: bool,
    },
    Archive,
}

pub struct Version {
    pub sequence: i32,
    pub kind: String,
    pub body: Option<String>,
    pub at: DateTime<Utc>,
}

pub async fn change_notice(
    req: &Request<'_>,
    id: Uuid,
    expected: i32,
    key: Uuid,
    reason: &str,
    change: Change<'_>,
) -> Result<NoticeRef, Refusal> {
    if reason.trim().is_empty() || reason.contains('\0') || reason.chars().count() > 500 {
        return Err(Refusal::Invalid);
    }
    let next = expected
        .checked_add(1)
        .filter(|n| *n > 1)
        .ok_or(Refusal::Invalid)?;
    let (kind, title, body, fresh, operation) = match change {
        Change::Correct {
            title,
            body,
            significant,
            fresh_acknowledgement,
        } => {
            if (fresh_acknowledgement && !significant)
                || body.trim().is_empty()
                || body.contains('\0')
                || body.chars().count() > MAX_BODY
            {
                return Err(Refusal::Invalid);
            }
            let kind = if significant {
                "significant_correction"
            } else {
                "minor_correction"
            };
            let title = match title {
                Some(t) => Some(domain::inbox::title(Some(t)).map_err(|()| Refusal::Invalid)?.unwrap_or_default()),
                None => None,
            };
            (kind, title, Some(body), fresh_acknowledgement, "inbox.correct")
        }
        Change::Archive => ("archived", None, None, false, "inbox.archive"),
    };
    let receipt = reserve(
        req,
        operation,
        key,
        &json!([id, expected, kind, body, reason, fresh, title]),
        Some(id),
        next,
    )
    .await?;
    super::notices::lock_revision(req, id).await?;
    let sql = format!("{PUBLISH_SCOPE},
        allowed AS (
            SELECT n.school_id, n.id, r.sequence, r.kind, r.important, r.request_acknowledgement,
                   r.pin_until, r.ack_epoch, ctx.membership_id, r.title
            FROM context ctx JOIN inbox_notices n ON n.school_id = ctx.school_id AND n.id = $1
            CROSS JOIN LATERAL (
                SELECT * FROM inbox_notice_revisions r WHERE r.school_id = n.school_id AND r.notice_id = n.id
                ORDER BY sequence DESC LIMIT 1
            ) r
            WHERE (ctx.actor_role IN ('director', 'administrator') AND ($3 = 'archived' OR n.author_id IS NOT NULL))
               OR ($3 <> 'archived' AND ctx.actor_role = 'teacher' AND n.author_id = ctx.membership_id
                   AND coalesce((SELECT s.sender_corrections FROM inbox_settings s WHERE s.school_id = n.school_id), true)
                   AND (EXISTS (SELECT FROM inbox_drafts d WHERE d.school_id = n.school_id AND d.published_notice_id = n.id
                               AND d.mode <> 'pupils' AND cardinality(d.group_ids) =
                                   (SELECT count(*) FROM publishable_groups g WHERE g.id = ANY (d.group_ids)))
                        OR EXISTS (SELECT FROM teacher_pupil_notices t WHERE t.notice_id = n.id AND t.all_in_reach)))
        ), written AS (
            INSERT INTO inbox_notice_revisions (id, school_id, notice_id, sequence, kind, body, important,
                request_acknowledgement, pin_until, ack_epoch, actor_id, reason, title)
            SELECT app.uuid_v7(), a.school_id, a.id, a.sequence + 1, $3, $4, a.important,
                   (a.request_acknowledgement OR $5), a.pin_until, a.ack_epoch + CASE WHEN $5 THEN 1 ELSE 0 END,
                   a.membership_id, $6, CASE WHEN $8::text IS NULL THEN a.title ELSE nullif($8, '') END
            FROM allowed a WHERE NOT $7 AND a.sequence = $2 AND a.kind <> 'archived'
            RETURNING school_id, notice_id, sequence, kind
        ), intent AS (
            INSERT INTO inbox_alert_intents (id, school_id, notice_id, revision, kind)
            SELECT app.uuid_v7(), school_id, notice_id, sequence, kind
            FROM written WHERE kind = 'significant_correction'
        )
        SELECT EXISTS (SELECT FROM written) FROM allowed");
    let rows = req
        .tx
        .query_typed(
            &sql,
            &[
                (&id, Type::UUID),
                (&expected, Type::INT4),
                (&kind, Type::TEXT),
                (&body, Type::TEXT),
                (&fresh, Type::BOOL),
                (&reason, Type::TEXT),
                (&receipt.replay, Type::BOOL),
                (&title, Type::TEXT),
            ],
        )
        .await?;
    let row = rows.first().ok_or(Refusal::Missing)?;
    if !receipt.replay {
        if !row.get::<_, bool>(0) {
            return Err(Refusal::Revision);
        }
        let action = if kind == "archived" {
            "notice.archived"
        } else {
            "notice.corrected"
        };
        audit(
            &req.tx,
            req,
            req.request_id,
            &AuditEvent::new(action, "notice", id)
                .reason(reason)
                .change("sequence", json!(expected), json!(next))
                .change(
                    "fresh_acknowledgement",
                    serde_json::Value::Null,
                    json!(fresh),
                ),
        )
        .await?;
    }
    Ok(NoticeRef {
        id,
        sequence: receipt.revision,
    })
}

pub async fn history(
    req: &Request<'_>,
    id: Uuid,
    after: Option<i32>,
    limit: i64,
) -> Result<Vec<Version>, Refusal> {
    let sql = format!("{PUBLISH_SCOPE}{NOTICE_SCOPE}
        SELECT version.sequence, version.kind, version.body, version.recorded_at
        FROM readable n LEFT JOIN LATERAL (
            SELECT r.sequence, r.kind, r.body, r.recorded_at FROM inbox_notice_revisions r
            WHERE r.school_id = app.current_school_id() AND r.notice_id = n.id AND ($2::int IS NULL OR r.sequence < $2)
            ORDER BY r.sequence DESC LIMIT $3
        ) version ON true
        WHERE n.id = $1 AND (n.is_recipient OR n.is_sender) ORDER BY version.sequence DESC");
    let rows = req
        .tx
        .query_typed(
            &sql,
            &[
                (&id, Type::UUID),
                (&after, Type::INT4),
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
            row.get::<_, Option<i32>>("sequence")
                .map(|sequence| Version {
                    sequence,
                    kind: row.get("kind"),
                    body: row.get("body"),
                    at: row.get("recorded_at"),
                })
        })
        .collect())
}
