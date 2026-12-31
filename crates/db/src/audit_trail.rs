//! Reading the audit trail (feature 001 T073; FR-020; data-model.md `Audit event`).
//!
//! The writes are [`crate::audit`]'s. This is the read the director and the administrator see:
//! newest first, filtered by person, action and date, with the actor's and the subject's names. Row
//! level security limits every table to the request's school, so nothing of another school can
//! appear; the person filter only narrows what the school's own rows say.

use std::collections::HashMap;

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
    "guardian.merged",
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
    "import.left_out_exported",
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
    "timetable_change.applied",
    "timetable_change.undone",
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
    "pupil_absence.reported",
    "pupil_absence.changed",
    "pupil_absence.cancelled",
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
    "school.created",
    "school.activated",
    "person.updated",
    "insurance.set",
    "directory.printed",
    "activity.created",
    "activity.updated",
    "activity.published",
    "activity.discarded",
    "activity.invited",
    "activity.reminded",
    "activity.answer_recorded",
    "activity.supervisors_asked",
    "activity.supervisor_replied",
    "activity.printed",
    "activity.cancelled",
    "extra_session.added",
    "extra_session.edited",
    "extra_session.cancelled",
    "extra_session.seen",
    "extra_session_type.added",
    "extra_session_type.changed",
    "behaviour_note.sent",
    "behaviour_note.corrected",
    "behaviour_note.exported",
    "thread.assigned",
    "thread.resolved",
    "notification_center.read",
    "notification_center.read_all",
    "progress_lesson.corrected",
    "progress_lesson.voided",
    "progress_practice.reversed",
    "progress_unit.changed",
    "progress_settings.changed",
    "progress_exercise.withdrawn",
    "progress_handin.reversed",
    "progress_goals.changed",
    "tuition.charges.posted",
    "tuition.charge.added",
    "tuition.charge.adjusted",
    "tuition.payment.recorded",
    "tuition.payment.allocated",
    "tuition.payment.reversed",
    "tuition.refund.recorded",
    "tuition.schedule.created",
    "tuition.schedule.archived",
    "tuition.settings.updated",
    "tuition.receipt.issued",
    "tuition.receipt.printed",
    "tuition.receipt.downloaded",
    "voice.policy_changed",
    "voice.lesson_prepared",
    "voice.lesson_started",
    "voice.lesson_action",
    "voice.lesson_ended",
    "mcp_token.created",
    "mcp_token.revoked",
    "support.opened",
    "support.entered",
    "support.impersonation_started",
    "support.members_listed",
    "support.request",
    "support.ended",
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

/// What an id in the details of an event points at.
#[derive(Clone, Debug)]
pub struct Named {
    pub name: String,
    /// The day of a session or a register, which its group alone does not tell apart.
    pub day: Option<NaiveDate>,
}

/// The names behind `ids`, in one statement for a whole page: people (as a person, a member, a member of
/// staff, a pupil or a guardian), and what the school named itself. An id of another school or of
/// anything else is simply absent. Request context only.
pub async fn names(tx: &impl GenericClient, ids: &[Uuid]) -> Result<HashMap<Uuid, Named>> {
    let ids = ids.to_vec();
    let rows = tx
        .query_typed(
            "WITH who AS ( \
                 SELECT id, id AS person_id FROM persons WHERE id = ANY($1) \
                 UNION ALL SELECT id, person_id FROM memberships WHERE id = ANY($1) \
                 UNION ALL SELECT id, person_id FROM staff WHERE id = ANY($1) \
                 UNION ALL SELECT id, person_id FROM students WHERE id = ANY($1) \
                 UNION ALL SELECT id, person_id FROM guardians WHERE id = ANY($1) \
                 UNION ALL SELECT id, person_id FROM contact_numbers WHERE id = ANY($1) \
                 UNION ALL SELECT a.id, s.person_id FROM teacher_absences a \
                      JOIN staff s ON s.school_id = a.school_id AND s.id = a.staff_id WHERE a.id = ANY($1) \
                 UNION ALL SELECT e.id, s.person_id FROM group_enrolments e \
                      JOIN students s ON s.school_id = e.school_id AND s.id = e.student_id WHERE e.id = ANY($1)) \
             SELECT who.id, coalesce(nullif(btrim(p.name_ar), ''), p.name_latin, ''), NULL::date \
               FROM who JOIN persons p ON p.id = who.person_id \
             UNION ALL SELECT id, label, NULL FROM groups WHERE id = ANY($1) \
             UNION ALL SELECT id, name, NULL FROM rooms WHERE id = ANY($1) \
             UNION ALL SELECT id, name, NULL FROM programmes WHERE id = ANY($1) \
             UNION ALL SELECT id, name, NULL FROM campuses WHERE id = ANY($1) \
             UNION ALL SELECT id, label, NULL FROM academic_years WHERE id = ANY($1) \
             UNION ALL SELECT id, label, NULL FROM terms WHERE id = ANY($1) \
             UNION ALL SELECT id, label, NULL FROM timetables WHERE id = ANY($1) \
             UNION ALL SELECT id, label, NULL FROM calendar_exceptions WHERE id = ANY($1) \
             UNION ALL SELECT id, label, NULL FROM extra_session_types WHERE id = ANY($1) \
             UNION ALL SELECT id, name, NULL FROM activities WHERE id = ANY($1) \
             UNION ALL SELECT id, name, NULL FROM fee_schedules WHERE id = ANY($1) \
             UNION ALL SELECT id, kind || ' ' || number, NULL FROM inventory_items WHERE id = ANY($1) \
             UNION ALL SELECT a.id, g.label, NULL FROM teaching_assignments a \
                  JOIN groups g ON g.school_id = a.school_id AND g.id = a.group_id WHERE a.id = ANY($1) \
             UNION ALL SELECT s.id, g.label, s.session_date FROM sessions s \
                  JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id WHERE s.id = ANY($1) \
             UNION ALL SELECT r.id, g.label, r.register_date FROM registers r \
                  JOIN groups g ON g.school_id = r.school_id AND g.id = r.group_id WHERE r.id = ANY($1)",
            &[(&ids, Type::UUID_ARRAY)],
        )
        .await?;
    let mut names = HashMap::new();
    for row in rows {
        let name: Option<String> = row.try_get(1)?;
        if let Some(name) = name.filter(|n| !n.trim().is_empty()) {
            names.insert(row.try_get(0)?, Named { name, day: row.try_get(2)? });
        }
    }
    Ok(names)
}
