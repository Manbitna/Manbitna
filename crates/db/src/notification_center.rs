//! Membership projections for feature 041. Producers supply an audience from their source policy.

use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

#[derive(Clone, Copy)]
pub enum Kind {
    PresenceEscalation,
    CoverWork,
    BehaviourNote,
    Suggestion,
    ExtraSession,
    ActivityReply,
    /// An operator opened or ended an access to the school (053 FR-003); written by the database.
    OperatorAccess,
    /// A guardian's report of an absence, its change or its cancellation (059 FR-011). The target is the pupil.
    PupilAbsence,
}

impl Kind {
    pub const fn code(self) -> &'static str {
        match self {
            Self::PresenceEscalation => "presence_escalation",
            Self::CoverWork => "cover_work",
            Self::BehaviourNote => "behaviour_note",
            Self::Suggestion => "suggestion_submitted",
            Self::ExtraSession => "extra_session",
            Self::ActivityReply => "activity_reply",
            Self::OperatorAccess => "operator_access",
            Self::PupilAbsence => "pupil_absence",
        }
    }
}

/// Project an immutable occurrence to eligible direction memberships in the current school.
/// A grouped behaviour send gives each note its own occurrence. No entries are returned to producers.
pub async fn project(
    tx: &impl GenericClient,
    audience: &[Uuid],
    kind: Kind,
    occurrence: Uuid,
    targets: &[Uuid],
) -> crate::Result<()> {
    if audience.is_empty() || targets.is_empty() {
        return Ok(());
    }
    tx.execute_typed(
        "INSERT INTO notification_center_entries
             (school_id, recipient_membership_id, event_kind, occurrence_id, target_id, occurred_at)
         SELECT m.school_id, m.id, $2, CASE WHEN $2 = 'behaviour_note' THEN target.id ELSE $3 END,
                target.id, now()
           FROM memberships m JOIN schools s ON s.id = m.school_id
           CROSS JOIN unnest($4::uuid[]) AS target(id)
          WHERE m.school_id = app.current_school_id() AND m.id = ANY ($1)
            AND m.role IN ('director', 'administrator') AND m.status = 'active'
            AND daterange(m.starts_on, m.ends_on) @> (now() AT TIME ZONE s.timezone)::date
         ON CONFLICT DO NOTHING",
        &[(&audience, Type::UUID_ARRAY), (&kind.code(), Type::TEXT), (&occurrence, Type::UUID), (&targets, Type::UUID_ARRAY)],
    ).await?;
    Ok(())
}

const VISIBLE: &str = include_str!("notification_center_scope.sql");
/// Joined to `visible v` where an entry is shown or opened, never for the badge.
const SUBJECT: &str = include_str!("notification_center_subject.sql");

#[derive(Clone, Copy)]
pub enum Filter {
    All,
    Unread,
    FollowUp,
}

impl Filter {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "all" => Some(Self::All),
            "unread" => Some(Self::Unread),
            "needs_follow_up" => Some(Self::FollowUp),
            _ => None,
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Unread => "unread",
            Self::FollowUp => "needs_follow_up",
        }
    }
}

pub struct Entry {
    pub id: Uuid,
    pub kind: Kind,
    pub target_id: Uuid,
    pub cover_session_id: Option<Uuid>,
    pub occurred_at: chrono::DateTime<chrono::Utc>,
    pub unread: bool,
    pub pending: bool,
    pub subject: Subject,
}

/// Who and what an entry is about (FR-006). Empty for a suggestion (FR-010) and for a source that is gone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Subject {
    /// The pupil, the absent teacher, the group, the activity or the operator's address.
    pub name: Option<String>,
    /// The teacher of an extra session.
    pub other: Option<String>,
    /// The day of the absence or of the session.
    pub day: Option<chrono::NaiveDate>,
    pub starts: Option<chrono::NaiveTime>,
}

impl Entry {
    fn from_row(row: &tokio_postgres::Row) -> crate::Result<Self> {
        let kind = match row.try_get::<_, &str>("event_kind")? {
            "presence_escalation" => Kind::PresenceEscalation,
            "cover_work" => Kind::CoverWork,
            "behaviour_note" => Kind::BehaviourNote,
            "suggestion_submitted" => Kind::Suggestion,
            "extra_session" => Kind::ExtraSession,
            "activity_reply" => Kind::ActivityReply,
            "operator_access" => Kind::OperatorAccess,
            "pupil_absence" => Kind::PupilAbsence,
            _ => return Err(crate::Error::Data("unknown notification center event".into())),
        };
        Ok(Self {
            id: row.try_get("id")?,
            kind,
            target_id: row.try_get("target_id")?,
            cover_session_id: row.try_get("cover_session_id")?,
            occurred_at: row.try_get("occurred_at")?,
            unread: row.try_get("unread")?,
            pending: row.try_get("pending")?,
            subject: Subject { name: row.try_get("name")?, other: row.try_get("other")?, day: row.try_get("day")?, starts: row.try_get("starts")? },
        })
    }
}

pub async fn page(req: &crate::context::Request<'_>, filter: Filter, cursor: Option<Uuid>) -> crate::Result<Vec<Entry>> {
    entries(req, filter, cursor, 26).await
}

/// The entries of `filter` older than `cursor`, newest first, at most `limit`.
pub async fn entries(req: &crate::context::Request<'_>, filter: Filter, cursor: Option<Uuid>, limit: i64) -> crate::Result<Vec<Entry>> {
    let rows = req.tx.query_typed(&format!("{VISIBLE}
        SELECT v.*, about.* FROM (SELECT * FROM visible v
        WHERE ($1 = 'all' OR ($1 = 'unread' AND unread) OR ($1 = 'needs_follow_up' AND pending))
          AND ($2 IS NULL OR (v.occurred_at, v.id) < (SELECT c.occurred_at, c.id FROM visible c WHERE c.id = $2))
        ORDER BY occurred_at DESC, id DESC LIMIT $3) v {SUBJECT} ORDER BY v.occurred_at DESC, v.id DESC"),
        &[(&filter.code(), Type::TEXT), (&cursor, Type::UUID), (&limit, Type::INT8)],
    ).await?;
    rows.iter().map(Entry::from_row).collect()
}

pub async fn badge(req: &crate::context::Request<'_>) -> crate::Result<i64> {
    let rows = req.tx.query_typed(&format!("{VISIBLE}
        SELECT count(*) FROM visible WHERE unread AND event_kind <> 'suggestion_submitted'"), &[]).await?;
    Ok(rows[0].try_get(0)?)
}

/// Authorise the alert and record the first read in the same statement.
pub async fn read(
    req: &crate::context::Request<'_>, id: Uuid, key: Uuid, operation: ReadOperation,
) -> Result<Option<(Entry, bool)>, crate::inbox::Refusal> {
    // 053: an operator opening an alert leaves the member's unread marks alone (a GET under an access
    // writes nothing, whatever its level).
    if matches!(operation, ReadOperation::Open) && req.actor.operator.is_some() {
        let rows = req.tx.query_typed(&format!("{VISIBLE} SELECT v.*, about.* FROM visible v {SUBJECT} WHERE v.id = $1"), &[(&id, Type::UUID)])
            .await.map_err(crate::Error::from)?;
        return Ok(rows.first().map(Entry::from_row).transpose()?.map(|entry| (entry, false)));
    }
    let operation = match operation {
        ReadOperation::Open => "notification_center.open",
        ReadOperation::Mark => "notification_center.read",
    };
    let receipt = crate::inbox::commands::reserve(req, operation, key, &serde_json::json!(id), Some(id), 1).await?;
    let rows = req.tx.query_typed(&format!("{VISIBLE}, opened AS (
        INSERT INTO notification_center_reads (school_id, recipient_membership_id, alert_id)
        SELECT school_id, recipient_membership_id, id FROM visible WHERE id = $1 AND unread AND NOT $2
        ON CONFLICT DO NOTHING RETURNING alert_id
    ) SELECT v.*, about.*, EXISTS(SELECT FROM opened) AS changed FROM visible v {SUBJECT} WHERE v.id = $1"),
        &[(&id, Type::UUID), (&receipt.replay, Type::BOOL)],
    ).await.map_err(crate::Error::from)?;
    rows.first().map(|row| -> crate::Result<_> { Ok((Entry::from_row(row)?, row.try_get("changed")?)) })
        .transpose().map_err(Into::into)
}

pub enum ReadOperation {
    Open,
    Mark,
}

pub async fn read_all(req: &crate::context::Request<'_>, key: Uuid) -> Result<bool, crate::inbox::Refusal> {
    let receipt = crate::inbox::commands::reserve(
        req, "notification_center.read_all", key, &serde_json::Value::Null, None, 1,
    ).await?;
    if receipt.replay {
        return Ok(false);
    }
    let changed = req.tx.execute_typed(&format!("{VISIBLE}
            INSERT INTO notification_center_reads (school_id, recipient_membership_id, alert_id)
            SELECT school_id, recipient_membership_id, id FROM visible WHERE unread
            ON CONFLICT DO NOTHING"), &[]).await?;
    Ok(changed > 0)
}
