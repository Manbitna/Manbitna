//! The families' notice of a cancellation or a restoration (038 FR-055, FR-056, FR-059; research R17), from
//! the `session_cancel.notify` outbox rows, on the pattern of 039's (`crate::extra_sessions::notices`).
//!
//! A cancellation goes to every guardian with a verified link, current on the session's date, to a pupil of
//! the group, except for a pupil whose group request already reaches that guardian. A restoration goes to
//! the guardians who got the cancellation notice and are still linked. A session restored before its notice
//! left tells nobody. Idempotent on the cancellation id through `session_cancellation_notices`.

use chrono::{NaiveDate, NaiveTime};
use tokio_postgres::types::Type;
use uuid::Uuid;

use domain::notifications::Event;

use crate::Result;
use crate::context::Job;

#[derive(Clone, Debug)]
pub struct Facts {
    pub outbox_id: Uuid,
    pub cancellation_id: Uuid,
    pub restored: bool,
    pub language: String,
    pub digit_system: String,
    pub month_names: String,
    pub calendar_display: String,
    pub school_label: String,
    pub group_label: String,
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    /// The session is still in the state the row announces.
    pub current: bool,
}

/// The unprocessed rows among `ids`, oldest first.
pub async fn facts(job: &Job<'_>, ids: &[Uuid]) -> Result<Vec<Facts>> {
    let ids = ids.to_vec();
    let rows = job
        .tx
        .query_typed(
            "SELECT o.id, c.id, c.kind = 'restored', sc.default_language, sc.digit_system::text, coalesce(sc.name_ar, sc.name_latin), \
                    g.label, s.session_date, s.start_time, s.end_time, \
                    (s.status = 'cancelled') = (c.kind = 'cancelled') \
                      AND NOT EXISTS (SELECT FROM session_cancellations n WHERE n.school_id = c.school_id AND n.session_id = c.session_id \
                                         AND (n.created_at, n.id) > (c.created_at, c.id)), \
                    sc.month_names::text, sc.calendar_display::text \
               FROM attendance_outbox o \
               JOIN schools sc ON sc.id = o.school_id \
               JOIN session_cancellations c ON c.school_id = o.school_id AND c.id = (o.payload->>'cancellation_id')::uuid \
               JOIN sessions s ON s.school_id = c.school_id AND s.id = c.session_id \
               JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id \
              WHERE o.school_id = (SELECT app.current_school_id()) AND o.id = ANY ($1) AND o.kind = 'session_cancel.notify' \
                AND o.processed_at IS NULL AND (o.not_before IS NULL OR o.not_before <= now()) \
              ORDER BY o.created_at, o.id",
            &[(&ids, Type::UUID_ARRAY)],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(Facts {
                outbox_id: r.try_get(0)?,
                cancellation_id: r.try_get(1)?,
                restored: r.try_get(2)?,
                language: r.try_get(3)?,
                digit_system: r.try_get(4)?,
                school_label: r.try_get(5)?,
                group_label: r.try_get(6)?,
                date: r.try_get(7)?,
                start: r.try_get(8)?,
                end: r.try_get(9)?,
                current: r.try_get(10)?,
                month_names: r.try_get(11)?,
                calendar_display: r.try_get(12)?,
            })
        })
        .collect()
}

const SEND: &str = "\
WITH c AS (SELECT * FROM session_cancellations WHERE school_id = (SELECT app.current_school_id()) AND id = $1), \
called AS MATERIALIZED ( \
    SELECT r.person_id, p.student_id FROM c \
      JOIN presence_request_groups q ON q.school_id = c.school_id AND q.session_id = c.session_id AND q.created_at >= c.created_at \
      JOIN presence_requests pr ON pr.school_id = q.school_id AND pr.group_id = q.id \
      JOIN inbox_recipients r ON r.school_id = pr.school_id AND r.notice_id = pr.id AND r.addressed_role = 'guardian' \
      JOIN inbox_recipient_paths p ON p.school_id = r.school_id AND p.recipient_id = r.id), \
audience AS MATERIALIZED ( \
    SELECT DISTINCT g.person_id, l.student_id, l.id AS link_id, s.group_id, gr.label \
      FROM c JOIN sessions s ON s.school_id = c.school_id AND s.id = c.session_id \
      JOIN groups gr ON gr.school_id = s.school_id AND gr.id = s.group_id \
      JOIN group_enrolments e ON e.school_id = s.school_id AND e.group_id = s.group_id \
       AND e.starts_on <= s.session_date AND (e.ends_on IS NULL OR s.session_date < e.ends_on) \
      JOIN students st ON st.school_id = e.school_id AND st.id = e.student_id AND st.status = 'enrolled' \
      JOIN guardian_links l ON l.school_id = e.school_id AND l.student_id = e.student_id AND l.verified_at IS NOT NULL \
       AND daterange(l.starts_on, l.ends_on) @> s.session_date \
      JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
     WHERE c.kind = 'cancelled' AND (g.person_id, l.student_id) NOT IN (SELECT person_id, student_id FROM called) \
    UNION \
    SELECT r.person_id, p.student_id, p.guardian_link_id, p.group_id, p.class_label \
      FROM c JOIN session_cancellation_notices n ON n.school_id = c.school_id AND n.cancellation_id = c.lifts_id \
      JOIN inbox_recipients r ON r.school_id = n.school_id AND r.notice_id = n.notice_id AND r.addressed_role = 'guardian' \
      JOIN inbox_recipient_paths p ON p.school_id = r.school_id AND p.recipient_id = r.id \
      JOIN guardian_links l ON l.school_id = p.school_id AND l.id = p.guardian_link_id AND l.verified_at IS NOT NULL \
      JOIN schools sc ON sc.id = l.school_id \
     WHERE c.kind = 'restored' AND daterange(l.starts_on, l.ends_on) @> (now() AT TIME ZONE sc.timezone)::date), \
notice AS ( \
    INSERT INTO inbox_notices (id, school_id, author_id, attribution_kind, attribution_label, audience_kind) \
    SELECT $2, c.school_id, c.actor, 'office', $4, 'pupils' FROM c \
     WHERE NOT EXISTS (SELECT FROM session_cancellation_notices n WHERE n.school_id = c.school_id AND n.cancellation_id = c.id) \
       AND EXISTS (SELECT FROM audience) \
    RETURNING id, school_id, author_id), \
revision AS ( \
    INSERT INTO inbox_notice_revisions (id, school_id, notice_id, sequence, kind, body, important, request_acknowledgement, \
        pin_until, ack_epoch, actor_id) \
    SELECT app.uuid_v7(), n.school_id, n.id, 1, 'published', $3, false, false, NULL, 1, n.author_id FROM notice n \
    RETURNING school_id, notice_id), \
recipients AS ( \
    INSERT INTO inbox_recipients (id, school_id, notice_id, person_id, addressed_role) \
    SELECT app.uuid_v7(), n.school_id, n.id, a.person_id, 'guardian' FROM notice n \
      CROSS JOIN (SELECT DISTINCT person_id FROM audience) a \
    RETURNING id, school_id, person_id), \
paths AS ( \
    INSERT INTO inbox_recipient_paths (id, school_id, recipient_id, staff_membership_id, student_id, guardian_link_id, group_id, class_label) \
    SELECT app.uuid_v7(), r.school_id, r.id, NULL, a.student_id, a.link_id, a.group_id, a.label \
      FROM recipients r JOIN audience a ON a.person_id = r.person_id \
    ON CONFLICT DO NOTHING), \
intent AS ( \
    INSERT INTO inbox_alert_intents (id, school_id, notice_id, revision, kind, event, category) \
    SELECT app.uuid_v7(), r.school_id, r.notice_id, 1, 'publication', $5, 'school_notices' FROM revision r \
    RETURNING id), \
link AS ( \
    INSERT INTO session_cancellation_notices (school_id, cancellation_id, notice_id) SELECT n.school_id, $1, n.id FROM notice n) \
SELECT (SELECT id FROM intent)";

/// Sends one notice with `body` (rendered by the caller in the school's language). Returns the alert intent
/// to announce; writes nothing when it was already sent or nobody is in its audience.
pub async fn send(job: &Job<'_>, f: &Facts, notice_id: Uuid, body: &str) -> Result<Option<Uuid>> {
    let event = if f.restored { Event::SessionRestored } else { Event::SessionCancelled }.code();
    let rows = job
        .tx
        .query_typed(
            SEND,
            &[(&f.cancellation_id, Type::UUID), (&notice_id, Type::UUID), (&body, Type::TEXT), (&f.school_label, Type::TEXT), (&event, Type::TEXT)],
        )
        .await?;
    Ok(rows.first().and_then(|r| r.get::<_, Option<Uuid>>(0)))
}

/// Marks the `session_cancel.notify` rows among `ids` processed.
pub async fn processed(job: &Job<'_>, ids: &[Uuid]) -> Result<()> {
    let ids = ids.to_vec();
    job.tx
        .execute_typed(
            "UPDATE attendance_outbox SET processed_at = now() \
              WHERE school_id = (SELECT app.current_school_id()) AND id = ANY ($1) AND kind = 'session_cancel.notify' AND processed_at IS NULL AND (not_before IS NULL OR not_before <= now())",
            &[(&ids, Type::UUID_ARRAY)],
        )
        .await?;
    Ok(())
}
