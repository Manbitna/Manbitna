//! Reading the audit trail (feature 001 T073; FR-020; data-model.md `Audit event`).
//!
//! The writes are [`crate::audit`]'s. This is the read the director and the administrator see:
//! newest first, filtered by person, action and date, with the actor's and the subject's names. Row
//! level security limits every table to the request's school, so nothing of another school can
//! appear; the person filter only narrows what the school's own rows say.

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use serde_json::Value;
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;

/// The actions a school can filter by, in the order the filter lists them: every action the
/// application writes today (features 001 and 002 add theirs as they write them).
pub const KNOWN_ACTIONS: &[&str] = &[
    "person.created",
    "invitation.created",
    "invitation.resent",
    "invitation.revoked",
    "invitation.accepted",
    "membership.ended",
    "sessions.revoked",
    "grant.created",
    "grant.revoked",
    "settings.updated",
    "campus.created",
    "campus.archived",
    "support_grant.created",
    "support_grant.revoked",
    "support.access",
    "student.created",
    "student.updated",
    "student.status_changed",
    "guardian.created",
    "guardian.updated",
    "guardian.verified",
    "guardian_link.created",
    "guardian_link.changed",
    "guardian_link.ended",
    "guardian_link.reordered",
    "contact_number.added",
    "contact_number.changed",
    "duplicate.resolved",
    "import.started",
    "import.confirmed",
    "import.completed",
    "import.cancelled",
    "staff.created",
    "staff.updated",
    "staff.ended",
    "staff.availability_replaced",
    "group.created",
    "group.updated",
    "group.archived",
    "teaching_assignment.created",
    "teaching_assignment.ended",
    "group_enrolment.created",
    "group_enrolment.ended",
    "group_enrolment.transferred",
    "group_enrolment.capacity_overridden",
    "academic_year.created",
    "academic_year.updated",
    "term.created",
    "term.updated",
    "programme.created",
    "programme.updated",
    "room.created",
    "room.updated",
    "room.archived",
    "inventory_item.created",
    "inventory_item.updated",
    "inventory_item.retired",
    "inventory_item.restored",
    "suggestion.participation_changed",
    "conversation.settings_updated",
    "conversation.room_created",
    "conversation.moderated",
    "conversation.corrected",
    "conversation.reviewed",
    "calendar_exception.drafted",
    "calendar_exception.updated",
    "calendar_exception.discarded",
    "calendar_exception.published",
    "calendar_exception.withdrawn",
    "timetable.cloned",
    "timetable.discarded",
    "timetable.published",
    "timetable.withdrawn",
    "timetable.materialised",
    "session_change.published",
    "session.cancelled",
    "session.reinstated",
    "absence.reported",
    "absence.updated",
    "absence.confirmed",
    "absence.withdrawn",
    "absence.amended",
    "cover.decided",
    "cover.changed",
    "register.submitted",
    "register.submitted_late",
    "register.released",
    "register.reminded",
    "attendance.corrected",
    "contact.attempted",
    "attendance_settings.updated",
    "cover_coordinator.designated",
    "cover_coordinator.ended",
    "notice.published",
    "notice.corrected",
    "notice.archived",
    "notice.reminded",
    "thread.opened",
    "thread.reviewed",
    "inbox.settings_updated",
    "student.enrolled",
    "student.withdrawn",
    "school.provisioned",
];

/// The filters of the audit page and `GET .../admin/audit`.
#[derive(Clone, Debug, Default)]
pub struct AuditQuery {
    /// Events done by this person or to them: their roles, invitations and sessions.
    pub person_id: Option<Uuid>,
    /// Exact action, e.g. `membership.ended`.
    pub action: Option<String>,
    /// Inclusive, in the school's time zone.
    pub from: Option<NaiveDate>,
    /// Inclusive, in the school's time zone.
    pub to: Option<NaiveDate>,
    /// Only these events: a selection to print (046).
    pub ids: Option<Vec<Uuid>>,
    pub limit: i64,
    pub offset: i64,
}

/// One event, with the names a reader needs.
#[derive(Clone, Debug)]
pub struct AuditRow {
    pub id: Uuid,
    pub occurred_at: DateTime<Utc>,
    /// The same instant on the school's clock.
    pub occurred_local: NaiveDateTime,
    /// `user`, `operator` or `system`.
    pub actor_kind: String,
    pub actor_name_ar: Option<String>,
    pub actor_name_latin: Option<String>,
    /// The operator was acting as this member (053 FR-016); the actor names are then the member's.
    pub acted_as_member: bool,
    pub action: String,
    pub entity_type: String,
    pub entity_id: Uuid,
    pub reason: Option<String>,
    pub changes: Value,
    /// The person the event is about, when it is about one (a role, an invitation, a person, an
    /// account's sessions).
    pub subject_name_ar: Option<String>,
    pub subject_name_latin: Option<String>,
}

/// The events of a query and the names it reads: `$1` action, `$2` from, `$3` time zone, `$4` to, `$5` person, `$6` ids.
const MATCHING: &str = "FROM audit_events a \
               LEFT JOIN memberships am ON am.school_id = a.school_id AND am.id = a.actor_membership_id \
               LEFT JOIN persons ap ON ap.school_id = am.school_id AND ap.id = am.person_id \
               LEFT JOIN LATERAL ( \
                    SELECT p.name_ar, p.name_latin, p.id AS person_id FROM persons p \
                     WHERE p.school_id = a.school_id AND p.id = CASE a.entity_type \
                        WHEN 'person' THEN a.entity_id \
                        WHEN 'membership' THEN (SELECT m.person_id FROM memberships m WHERE m.school_id = a.school_id AND m.id = a.entity_id) \
                        WHEN 'invitation' THEN (SELECT m.person_id FROM invitations i JOIN memberships m \
                                                  ON m.school_id = i.school_id AND m.id = i.membership_id \
                                                 WHERE i.school_id = a.school_id AND i.id = a.entity_id) \
                        WHEN 'permission_grant' THEN (SELECT m.person_id FROM permission_grants pg JOIN memberships m \
                                                        ON m.school_id = pg.school_id AND m.id = pg.membership_id \
                                                       WHERE pg.school_id = a.school_id AND pg.id = a.entity_id) \
                        WHEN 'account' THEN (SELECT m.person_id FROM memberships m WHERE m.school_id = a.school_id \
                                                AND m.account_id = a.entity_id ORDER BY m.starts_on, m.id LIMIT 1) \
                     END) sp ON true \
              WHERE ($1::text IS NULL OR a.action = $1) \
                AND ($2::date IS NULL OR (a.occurred_at AT TIME ZONE $3)::date >= $2) \
                AND ($4::date IS NULL OR (a.occurred_at AT TIME ZONE $3)::date <= $4) \
                AND ($5::uuid IS NULL OR am.person_id = $5 OR sp.person_id = $5) \
                AND ($6::uuid[] IS NULL OR a.id = ANY($6))";

/// How many events match `query`, whatever its page.
pub async fn count(tx: &impl GenericClient, timezone: &str, query: &AuditQuery) -> Result<i64> {
    let action = query.action.as_deref().filter(|a| !a.is_empty());
    let row = tx
        .query_typed(
            &format!("SELECT count(*) {MATCHING}"),
            &[(&action, Type::TEXT), (&query.from, Type::DATE), (&timezone, Type::TEXT), (&query.to, Type::DATE), (&query.person_id, Type::UUID), (&query.ids, Type::UUID_ARRAY)],
        )
        .await?;
    Ok(row[0].try_get(0)?)
}

/// The events matching `query`, newest first. Request context only.
pub async fn list(tx: &impl GenericClient, timezone: &str, query: &AuditQuery) -> Result<Vec<AuditRow>> {
    let action = query.action.as_deref().filter(|a| !a.is_empty());
    let rows = tx
        .query_typed(
            &format!("SELECT a.id, a.occurred_at, a.actor_kind::text, ap.name_ar, ap.name_latin, \
                    a.action, a.entity_type, a.entity_id, a.reason, a.changes, sp.name_ar, sp.name_latin, \
                    (a.occurred_at AT TIME ZONE $3), \
                    coalesce(a.actor_kind = 'operator' AND am.role <> 'support', false) \
{MATCHING}               ORDER BY a.occurred_at DESC, a.id DESC LIMIT $7 OFFSET $8"),
            &[
                (&action, Type::TEXT),
                (&query.from, Type::DATE),
                (&timezone, Type::TEXT),
                (&query.to, Type::DATE),
                (&query.person_id, Type::UUID),
                (&query.ids, Type::UUID_ARRAY),
                (&query.limit, Type::INT8),
                (&query.offset, Type::INT8),
            ],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(AuditRow {
                id: r.try_get(0)?,
                occurred_at: r.try_get(1)?,
                actor_kind: r.try_get(2)?,
                actor_name_ar: r.try_get(3)?,
                actor_name_latin: r.try_get(4)?,
                action: r.try_get(5)?,
                entity_type: r.try_get(6)?,
                entity_id: r.try_get(7)?,
                reason: r.try_get(8)?,
                changes: r.try_get(9)?,
                subject_name_ar: r.try_get(10)?,
                subject_name_latin: r.try_get(11)?,
                occurred_local: r.try_get(12)?,
                acted_as_member: r.try_get(13)?,
            })
        })
        .collect()
}
