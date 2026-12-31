//! The attendance projector (feature 005 T054, FR-028; research R5): turns the events feature 004
//! writes to `attendance_outbox` into inbox notices and alert intents.
//!
//! One queue message carries at most 25 outbox ids of one school. The consumer reads their facts
//! ([`facts`]), renders each notice text in the school's language, then writes every notice, its
//! recipients, their paths and the alert intents in one statement ([`project`]), which also marks
//! every row of the message processed. Audiences are resolved here, at delivery, from the live
//! relationships: a guardian whose link ended, or whose `receives_attendance` flag is off, is not a
//! recipient. A replayed message finds `inbox_notices (school_id, attendance_event_id)` taken and
//! writes nothing twice.

use chrono::{NaiveDate, NaiveTime};
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;
use crate::context::{Job, Request};

/// The day of the absence a notice reports, for the action that opens the cover desk there (005 FR-028). The caller
/// has already read the notice and checked that the reader may open the desk.
pub async fn reported_absence_day(req: &Request<'_>, notice: Uuid) -> Result<Option<NaiveDate>> {
    let rows = req
        .tx
        .query_typed(
            "SELECT (a.starts_at AT TIME ZONE sc.timezone)::date \
               FROM inbox_notices n JOIN schools sc ON sc.id = n.school_id \
               JOIN attendance_outbox o ON o.school_id = n.school_id AND o.id = n.attendance_event_id AND o.kind::text = 'absence.reported' \
               JOIN teacher_absences a ON a.school_id = o.school_id AND a.id = (o.payload->>'absence_id')::uuid \
              WHERE n.school_id = (SELECT app.current_school_id()) AND n.id = $1",
            &[(&notice, Type::UUID)],
        )
        .await?;
    Ok(rows.first().map(|r| r.try_get(0)).transpose()?)
}

/// What a notice text needs to know about one event that is not processed yet.
#[derive(Clone, Debug, PartialEq)]
pub struct EventFacts {
    pub id: Uuid,
    /// The `outbox_kind` value, for example `attendance.visible`.
    pub kind: String,
    pub language: String,
    pub digit_system: String,
    pub month_names: String,
    pub calendar_display: String,
    pub school_label: String,
    pub child_name: Option<String>,
    pub group_label: Option<String>,
    pub on_date: Option<NaiveDate>,
    pub start_time: Option<NaiveTime>,
    /// The effective mark (`present`, `absent`, `late`, `excused`) for attendance kinds.
    pub mark: Option<String>,
}

const FACTS: &str = "\
SELECT o.id, o.kind::text, sc.default_language, sc.digit_system::text, coalesce(sc.name_ar, sc.name_latin), \
       coalesce(cp.name_ar, cp.name_latin), gr.label, \
       coalesce(r.register_date, s.session_date, (a.starts_at AT TIME ZONE sc.timezone)::date), \
       s.start_time, \
       CASE WHEN o.kind::text = 'attendance.visible' THEN e.effective_mark::text \
            WHEN o.kind::text = 'attendance.arrived' THEN 'present' END, \
       sc.month_names::text, sc.calendar_display::text \
  FROM attendance_outbox o \
  JOIN schools sc ON sc.id = o.school_id \
  LEFT JOIN registers r ON r.school_id = o.school_id AND r.id = (o.payload->>'register_id')::uuid \
  LEFT JOIN sessions s ON s.school_id = o.school_id \
       AND s.id = coalesce((o.payload->>'session_id')::uuid, r.session_id) \
  LEFT JOIN groups gr ON gr.school_id = o.school_id AND gr.id = coalesce(r.group_id, s.group_id) \
  LEFT JOIN students st ON st.school_id = o.school_id AND st.id = (o.payload->>'student_id')::uuid \
  LEFT JOIN persons cp ON cp.school_id = st.school_id AND cp.id = st.person_id \
  LEFT JOIN teacher_absences a ON a.school_id = o.school_id AND a.id = (o.payload->>'absence_id')::uuid \
  LEFT JOIN student_attendance_effective e ON e.school_id = o.school_id \
       AND e.mark_id = (o.payload->>'mark_id')::uuid \
 WHERE o.school_id = (SELECT app.current_school_id()) AND o.id = ANY($1) AND o.processed_at IS NULL \
 ORDER BY o.created_at, o.id";

/// The facts of the rows of `ids` that are not processed yet, in the order they were created.
pub async fn facts(job: &Job<'_>, ids: &[Uuid]) -> Result<Vec<EventFacts>> {
    let ids = ids.to_vec();
    let rows = job.tx.query_typed(FACTS, &[(&ids, Type::UUID_ARRAY)]).await?;
    rows.iter()
        .map(|r| {
            Ok(EventFacts {
                id: r.try_get(0)?,
                kind: r.try_get(1)?,
                language: r.try_get(2)?,
                digit_system: r.try_get(3)?,
                school_label: r.try_get(4)?,
                child_name: r.try_get(5)?,
                group_label: r.try_get(6)?,
                on_date: r.try_get(7)?,
                start_time: r.try_get(8)?,
                mark: r.try_get(9)?,
                month_names: r.try_get(10)?,
                calendar_display: r.try_get(11)?,
            })
        })
        .collect()
}

/// One notice to write: the event, the id its notice gets and its rendered text.
#[derive(Clone, Debug)]
pub struct Projection {
    pub event_id: Uuid,
    pub notice_id: Uuid,
    pub body: String,
}

// Audiences (004 research R12), resolved on the school's local day:
// - absence.reported: the cover coordinator (else the administrators) and the directors, as
//   `absences::report_audience`;
// - absence.confirmed: the absent staff member; absence.withdrawn: them and every substitute assigned
//   for that absence;
// - cover.decided: the substitute of the decision, and the one of the decision it replaced;
// - register.reminder: the teacher of record of the session;
// - attendance.visible and attendance.arrived: the guardians with a current, verified link to the
//   pupil that receives attendance updates.
// A staff member with several roles is addressed once, as a teacher when they are one.
const PROJECT: &str = "\
WITH cur AS ( \
    SELECT s.id AS school_id, (now() AT TIME ZONE s.timezone)::date AS school_day \
      FROM schools s WHERE s.id = (SELECT app.current_school_id())), \
proj AS ( \
    SELECT o.id AS event_id, o.kind::text AS kind, o.payload, t.notice_id, t.body, cur.school_day, o.created_at, o.center_eligible \
      FROM unnest($2::uuid[], $3::uuid[], $4::text[]) AS t (event_id, notice_id, body) \
      JOIN cur ON true \
      JOIN attendance_outbox o ON o.school_id = cur.school_id AND o.id = t.event_id AND o.processed_at IS NULL AND (o.not_before IS NULL OR o.not_before <= now())), \
staff_targets AS ( \
    SELECT p.event_id, a.staff_id FROM proj p \
      JOIN teacher_absences a ON a.school_id = (SELECT school_id FROM cur) AND a.id = (p.payload->>'absence_id')::uuid \
     WHERE p.kind IN ('absence.confirmed', 'absence.withdrawn') \
    UNION \
    SELECT p.event_id, ca.substitute_staff_id FROM proj p \
      JOIN cover_decisions d ON d.school_id = (SELECT school_id FROM cur) AND d.absence_id = (p.payload->>'absence_id')::uuid \
      JOIN cover_assignments ca ON ca.school_id = d.school_id AND ca.decision_id = d.id \
     WHERE p.kind = 'absence.withdrawn' \
    UNION \
    SELECT p.event_id, ca.substitute_staff_id FROM proj p \
      JOIN cover_decisions d ON d.school_id = (SELECT school_id FROM cur) AND d.id = (p.payload->>'decision_id')::uuid \
      JOIN cover_assignments ca ON ca.school_id = d.school_id AND ca.decision_id IN (d.id, d.supersedes_id) \
     WHERE p.kind = 'cover.decided' \
    UNION \
    SELECT p.event_id, a.staff_id FROM proj p \
      JOIN cover_decisions d ON d.school_id = (SELECT school_id FROM cur) AND d.id = (p.payload->>'decision_id')::uuid \
      JOIN teacher_absences a ON a.school_id = d.school_id AND a.id = d.absence_id \
     WHERE p.kind = 'cover.decided' \
    UNION \
    SELECT p.event_id, tr.staff_id FROM proj p \
      JOIN app.session_teacher_of_record tr ON tr.school_id = (SELECT school_id FROM cur) \
       AND tr.session_id = (p.payload->>'session_id')::uuid \
     WHERE p.kind = 'register.reminder' AND tr.staff_id IS NOT NULL), \
staff_members AS ( \
    SELECT DISTINCT ON (st.event_id, m.person_id) st.event_id, m.id AS membership_id, m.person_id, m.role \
      FROM staff_targets st JOIN proj p ON p.event_id = st.event_id \
      JOIN staff s ON s.school_id = (SELECT school_id FROM cur) AND s.id = st.staff_id \
      JOIN memberships m ON m.school_id = s.school_id AND m.person_id = s.person_id AND m.status = 'active' \
       AND m.role NOT IN ('guardian', 'student') AND daterange(m.starts_on, m.ends_on) @> p.school_day \
     ORDER BY st.event_id, m.person_id, m.role = 'teacher' DESC, m.id), \
reported AS ( \
    SELECT p.event_id, (a.reported_at AT TIME ZONE sc.timezone)::date AS on_day FROM proj p \
      JOIN teacher_absences a ON a.school_id = (SELECT school_id FROM cur) AND a.id = (p.payload->>'absence_id')::uuid \
      JOIN schools sc ON sc.id = a.school_id \
     WHERE p.kind = 'absence.reported'), \
office AS ( \
    SELECT r.event_id, m.id AS membership_id, m.person_id, m.role \
      FROM reported r JOIN memberships m ON m.school_id = (SELECT school_id FROM cur) AND m.status = 'active' \
       AND daterange(m.starts_on, m.ends_on) @> r.on_day \
     WHERE m.role = 'director' \
        OR m.id IN (SELECT c.membership_id FROM cover_coordinators c \
                     WHERE c.school_id = m.school_id AND c.starts_on <= r.on_day \
                       AND (c.ends_on IS NULL OR r.on_day < c.ends_on) \
                       AND m.role NOT IN ('guardian', 'student')) \
        OR (m.role = 'administrator' AND NOT EXISTS ( \
              SELECT FROM cover_coordinators c JOIN memberships cm ON cm.school_id = c.school_id AND cm.id = c.membership_id \
               WHERE c.school_id = m.school_id AND c.starts_on <= r.on_day \
                 AND (c.ends_on IS NULL OR r.on_day < c.ends_on) AND cm.status = 'active' \
                 AND cm.role NOT IN ('guardian', 'student') AND daterange(cm.starts_on, cm.ends_on) @> r.on_day))), \
audience AS ( \
    SELECT event_id, person_id, role, membership_id AS staff_membership_id, NULL::uuid AS student_id, \
           NULL::uuid AS link_id, NULL::uuid AS group_id, NULL::text AS class_label \
      FROM staff_members \
    UNION \
    SELECT event_id, person_id, role, membership_id, NULL, NULL, NULL, NULL FROM office \
    UNION \
    SELECT p.event_id, g.person_id, 'guardian'::role, NULL, l.student_id, l.id, gr.id, gr.label FROM proj p \
      JOIN guardian_links l ON l.school_id = (SELECT school_id FROM cur) \
       AND l.student_id = (p.payload->>'student_id')::uuid AND l.verified_at IS NOT NULL \
       AND l.receives_attendance AND daterange(l.starts_on, l.ends_on) @> p.school_day \
      JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
      LEFT JOIN registers r ON r.school_id = l.school_id AND r.id = (p.payload->>'register_id')::uuid \
      LEFT JOIN groups gr ON gr.school_id = r.school_id AND gr.id = r.group_id \
     WHERE p.kind IN ('attendance.visible', 'attendance.arrived')), \
notices AS ( \
    INSERT INTO inbox_notices (id, school_id, attendance_event_id, attribution_kind, attribution_label, audience_kind) \
    SELECT p.notice_id, (SELECT school_id FROM cur), p.event_id, 'office', $5, 'attendance' FROM proj p \
     WHERE EXISTS (SELECT FROM audience a WHERE a.event_id = p.event_id) \
    ON CONFLICT (school_id, attendance_event_id) DO NOTHING \
    RETURNING id, attendance_event_id), \
revisions AS ( \
    INSERT INTO inbox_notice_revisions (id, school_id, notice_id, sequence, kind, body, important, \
        request_acknowledgement, pin_until, ack_epoch, actor_id) \
    SELECT app.uuid_v7(), (SELECT school_id FROM cur), n.id, 1, 'published', p.body, false, false, NULL, 1, NULL \
      FROM notices n JOIN proj p ON p.event_id = n.attendance_event_id \
    RETURNING notice_id), \
recipients AS ( \
    INSERT INTO inbox_recipients (id, school_id, notice_id, person_id, addressed_role) \
    SELECT app.uuid_v7(), (SELECT school_id FROM cur), n.id, a.person_id, a.role \
      FROM notices n JOIN (SELECT DISTINCT event_id, person_id, role FROM audience) a ON a.event_id = n.attendance_event_id \
    RETURNING id, notice_id, person_id, addressed_role), \
paths AS ( \
    INSERT INTO inbox_recipient_paths (id, school_id, recipient_id, staff_membership_id, student_id, \
        guardian_link_id, group_id, class_label) \
    SELECT app.uuid_v7(), (SELECT school_id FROM cur), r.id, a.staff_membership_id, a.student_id, a.link_id, \
           a.group_id, a.class_label \
      FROM recipients r \
      JOIN notices n ON n.id = r.notice_id \
      JOIN audience a ON a.event_id = n.attendance_event_id AND a.person_id = r.person_id AND a.role = r.addressed_role), \
center_entries AS ( \
    INSERT INTO notification_center_entries \
      (school_id, recipient_membership_id, event_kind, occurrence_id, target_id, occurred_at) \
    SELECT (SELECT school_id FROM cur), a.staff_membership_id, 'cover_work', p.event_id, \
           CASE WHEN p.kind = 'absence.reported' THEN (p.payload->>'absence_id')::uuid \
                ELSE (p.payload->>'decision_id')::uuid END, p.created_at \
      FROM proj p JOIN audience a ON a.event_id = p.event_id \
     WHERE p.center_eligible AND p.kind IN ('absence.reported', 'cover.decided') AND a.role IN ('director', 'administrator') \
    ON CONFLICT DO NOTHING), \
intents AS ( \
    INSERT INTO inbox_alert_intents (id, school_id, notice_id, revision, kind) \
    SELECT app.uuid_v7(), (SELECT school_id FROM cur), notice_id, 1, 'attendance' FROM revisions \
    RETURNING id), \
processed AS ( \
    UPDATE attendance_outbox SET processed_at = now() \
     WHERE school_id = (SELECT school_id FROM cur) AND id = ANY($1) AND processed_at IS NULL AND (not_before IS NULL OR not_before <= now()) \
    RETURNING id) \
SELECT ARRAY(SELECT id FROM intents), (SELECT count(*) FROM processed)";

/// Writes the notices of `projections` with their recipients, paths and alert intents, and marks
/// every row of `ids` processed (an event with no recipient, or one outside `projections`, is
/// processed without a notice). Returns the new intents, to be announced to the inbox queue.
pub async fn project(job: &Job<'_>, ids: &[Uuid], projections: &[Projection], school_label: &str) -> Result<Vec<Uuid>> {
    let ids = ids.to_vec();
    let events: Vec<Uuid> = projections.iter().map(|p| p.event_id).collect();
    let notices: Vec<Uuid> = projections.iter().map(|p| p.notice_id).collect();
    let bodies: Vec<&str> = projections.iter().map(|p| p.body.as_str()).collect();
    let row = job
        .tx
        .query_typed(
            PROJECT,
            &[
                (&ids, Type::UUID_ARRAY),
                (&events, Type::UUID_ARRAY),
                (&notices, Type::UUID_ARRAY),
                (&bodies, Type::TEXT_ARRAY),
                (&school_label, Type::TEXT),
            ],
        )
        .await?;
    let row = row.first().ok_or_else(|| crate::Error::Data("attendance projection returned no row".into()))?;
    Ok(row.try_get(0)?)
}
