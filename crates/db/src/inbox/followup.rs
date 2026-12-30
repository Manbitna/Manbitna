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
    /// The pupils a guardian received it for, within the viewer's reach.
    pub pupils: Vec<String>,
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
                   CASE WHEN r.addressed_role = 'guardian' THEN ARRAY(
                       SELECT coalesce(sp.name_ar, sp.name_latin) FROM students s
                       JOIN persons sp ON sp.school_id = s.school_id AND sp.id = s.person_id
                       WHERE s.school_id = r.school_id AND s.id = ANY (r.pupils) ORDER BY 1) ELSE ARRAY[]::text[] END AS pupils,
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
                pupils: row.get("pupils"),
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

/// FR-019: reminds whoever has not acknowledged, or not opened a notice that asks for no acknowledgement.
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
            WHERE sequence = $2 AND NOT archived
            RETURNING id, school_id, notice_id
        ), targets AS (
            INSERT INTO inbox_reminder_targets (id, school_id, reminder_id, recipient_id, notice_id)
            SELECT app.uuid_v7(), w.school_id, w.id, r.id, w.notice_id FROM written w
            CROSS JOIN followup_notice n
            JOIN followup_recipients r ON r.school_id = w.school_id
             AND CASE WHEN n.request_acknowledgement THEN r.state <> 'acknowledged' ELSE r.state = 'not_opened' END
            RETURNING id
        ), alert AS (
            INSERT INTO inbox_alert_intents (id, school_id, notice_id, revision, kind, reminder_id)
            SELECT app.uuid_v7(), school_id, notice_id, $2, 'reminder', id FROM written
            WHERE EXISTS (SELECT FROM targets) RETURNING id
        )
        SELECT sequence, NOT archived, (SELECT count(*) FROM targets),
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

/// The latest notice to all families and how many of its recipient families opened it (012 T024,
/// research R7). The CTEs end with `notice_reach`; they reuse the follow-up scope of
/// [`recipient_status`] (`followup.sql`) with the notice taken from `latest_notice`, so a role that may
/// not follow a notice up gets no row. Shared with the director home statement (`crate::homes`).
pub(crate) fn notice_reach_ctes() -> String {
    format!(
        "{PUBLISH_SCOPE}, latest_notice AS (
            SELECT n.id FROM context ctx
            JOIN inbox_notices n ON n.school_id = ctx.school_id AND n.audience_kind = 'all_guardians'
            ORDER BY n.published_at DESC, n.id DESC LIMIT 1
        ){followup}, notice_reach AS (
            SELECT n.id, i.published_at, n.archived,
                   (SELECT coalesce(v.title, v.body) FROM inbox_notice_revisions v
                     WHERE v.school_id = n.school_id AND v.notice_id = n.id AND v.body IS NOT NULL
                     ORDER BY v.sequence DESC LIMIT 1) AS body,
                   (SELECT count(DISTINCT r.person_id) FROM followup_recipients r WHERE r.addressed_role = 'guardian') AS families,
                   (SELECT count(DISTINCT r.person_id) FROM followup_recipients r
                     WHERE r.addressed_role = 'guardian' AND r.state <> 'not_opened') AS opened
            FROM followup_notice n JOIN inbox_notices i ON i.school_id = n.school_id AND i.id = n.id
        )",
        followup = FOLLOWUP.replace("$1", "(SELECT id FROM latest_notice)")
    )
}

/// How far the latest notice to all families reached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoticeReach {
    pub notice_id: Uuid,
    pub published_at: chrono::DateTime<chrono::Utc>,
    pub archived: bool,
    /// The current text (`None` once archived).
    pub body: Option<String>,
    /// Recipient families (distinct guardian persons) on a live path, and those who opened it.
    pub families: i64,
    pub opened: i64,
}

impl NoticeReach {
    pub(crate) fn from_row(r: &tokio_postgres::Row, at: usize) -> crate::Result<Option<NoticeReach>> {
        let Some(notice_id) = r.try_get::<_, Option<Uuid>>(at)? else { return Ok(None) };
        Ok(Some(NoticeReach {
            notice_id,
            published_at: r.try_get(at + 1)?,
            archived: r.try_get(at + 2)?,
            body: r.try_get(at + 3)?,
            families: r.try_get(at + 4)?,
            opened: r.try_get(at + 5)?,
        }))
    }
}

/// The reach of the latest notice to all families, or `None` when there is none or the role may
/// not follow notices up (director and administrator may; a teacher only for their own notices).
pub async fn latest_notice_reach(req: &Request<'_>) -> crate::Result<Option<NoticeReach>> {
    let sql = format!(
        "{} SELECT nr.id, nr.published_at, nr.archived, nr.body, nr.families, nr.opened \
           FROM (SELECT 1) one LEFT JOIN notice_reach nr ON true",
        notice_reach_ctes()
    );
    let rows = req.tx.query_typed(&sql, &[]).await?;
    NoticeReach::from_row(&rows[0], 0)
}

/// One reminder alert for each of these child items, to every guardian its path still reaches, set
/// based whatever the number of pupils. `event` names the 037 inventory row. Returns the intents.
pub async fn remind_items(req: &Request<'_>, notices: &[Uuid], event: domain::notifications::Event) -> crate::Result<Vec<Uuid>> {
    let rows = req
        .tx
        .query_typed(
            "WITH items AS (
                SELECT n.id AS notice_id, v.sequence, v.ack_epoch FROM unnest($1::uuid[]) AS n(id)
                CROSS JOIN LATERAL (SELECT r.sequence, r.ack_epoch FROM inbox_notice_revisions r
                    WHERE r.school_id = app.current_school_id() AND r.notice_id = n.id ORDER BY r.sequence DESC LIMIT 1) v
            ), targets AS (
                SELECT DISTINCT rc.id, rc.notice_id FROM inbox_recipients rc
                JOIN items i ON i.notice_id = rc.notice_id
                JOIN inbox_live_paths p ON p.school_id = rc.school_id AND p.recipient_id = rc.id
                WHERE rc.school_id = app.current_school_id() AND rc.addressed_role = 'guardian'
            ), reminder AS (
                INSERT INTO inbox_reminders (id, school_id, notice_id, ack_epoch, actor_id)
                SELECT app.uuid_v7(), app.current_school_id(), i.notice_id, i.ack_epoch, app.current_membership_id()
                FROM items i WHERE EXISTS (SELECT FROM targets t WHERE t.notice_id = i.notice_id)
                RETURNING id, notice_id
            ), written AS (
                INSERT INTO inbox_reminder_targets (id, school_id, reminder_id, recipient_id, notice_id)
                SELECT app.uuid_v7(), app.current_school_id(), m.id, t.id, m.notice_id
                FROM reminder m JOIN targets t ON t.notice_id = m.notice_id
            )
            INSERT INTO inbox_alert_intents (id, school_id, notice_id, revision, kind, reminder_id, event, category, actor_id)
            SELECT app.uuid_v7(), app.current_school_id(), m.notice_id, i.sequence, 'reminder', m.id, $2, $3,
                   app.current_membership_id()
            FROM reminder m JOIN items i ON i.notice_id = m.notice_id
            RETURNING id",
            &[(&notices, Type::UUID_ARRAY), (&event.code(), Type::TEXT), (&event.category().code(), Type::TEXT)],
        )
        .await?;
    rows.iter().map(|r| Ok(r.try_get(0)?)).collect()
}
