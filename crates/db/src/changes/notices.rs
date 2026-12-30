//! Who is told of a published one-off change or holiday (003 FR-025): the teachers it affects at once, as
//! mandatory staff alerts, and the guardians of its groups from the `session_change.notify` outbox row, one
//! notice per group and day and one per holiday. Sessions that have started send nothing, and an extra session
//! keeps 039's own notices. The row is locked, projected and marked processed in one transaction, so a replayed
//! message writes nothing twice.

use std::collections::BTreeMap;

use chrono::{NaiveDate, NaiveTime};
use domain::notifications::Event;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::context::{Job, Request};
use crate::staff_alerts::{StaffAlertTarget, enqueue_staff_alert};
use crate::{Error, Result};

/// The future sessions a publication changed, and those its holidays cover, with every teacher concerned: the one
/// before, the one now and the substitute. A holiday counts once per teacher, on their first session.
const TEACHERS: &str = "\
WITH touched AS ( \
    SELECT s.id AS session_id, s.id AS one, s.teacher_id, NULLIF(c.applied_before->>'teacher_id', '')::uuid AS before, s.school_id, s.session_date, s.start_time \
      FROM session_changes c JOIN sessions s ON s.school_id = c.school_id AND s.id = c.session_id \
     WHERE c.publication_id = $1 AND NOT EXISTS (SELECT FROM extra_sessions x WHERE x.school_id = s.school_id AND x.session_id = s.id) \
    UNION ALL \
    SELECT s.id, NULL, s.teacher_id, NULL, s.school_id, s.session_date, s.start_time \
      FROM calendar_exceptions e JOIN sessions s ON s.school_id = e.school_id AND s.session_date >= e.starts_on AND s.session_date < e.ends_on AND s.status <> 'withdrawn' \
      JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id AND (e.programme_id IS NULL OR g.programme_id = e.programme_id) \
     WHERE e.publication_id = $1) \
SELECT DISTINCT ON (coalesce(t.one, m.id), m.id) t.session_id, m.id \
  FROM touched t JOIN schools sc ON sc.id = t.school_id \
  LEFT JOIN app.session_teacher_of_record tor ON tor.school_id = t.school_id AND tor.session_id = t.session_id \
  JOIN staff st ON st.school_id = t.school_id AND st.id IN (t.teacher_id, t.before, tor.staff_id) \
  JOIN memberships m ON m.school_id = st.school_id AND m.person_id = st.person_id AND m.role = 'teacher' AND m.status = 'active' \
   AND daterange(m.starts_on, m.ends_on) @> (now() AT TIME ZONE sc.timezone)::date \
 WHERE (t.session_date + t.start_time) AT TIME ZONE sc.timezone > now() \
 ORDER BY coalesce(t.one, m.id), m.id, t.session_date, t.start_time, t.session_id";

/// What a publication left to announce after the commit.
#[derive(Clone, Debug, Default)]
pub struct Announced {
    pub outbox: Vec<Uuid>,
    pub alerts: Vec<Uuid>,
}

/// Alerts the teachers of a publication just written and, when asked, queues its families' notices. Called in the
/// transaction of the publication.
pub async fn announce(req: &Request<'_>, publication: Uuid, notify_families: bool) -> Result<Announced> {
    let rows = req.tx.query_typed(TEACHERS, &[(&publication, Type::UUID)]).await?;
    let mut by_session: BTreeMap<Uuid, Vec<Uuid>> = BTreeMap::new();
    for r in &rows {
        by_session.entry(r.try_get(0)?).or_default().push(r.try_get(1)?);
    }
    let mut out = Announced::default();
    for (session, teachers) in by_session {
        let target = StaffAlertTarget { route: crate::session_cancel::ROUTE, id: session };
        out.alerts.extend(
            enqueue_staff_alert(req, &teachers, Event::SessionChangedByOffice, target)
                .await
                .map_err(|e| Error::Data(format!("003 change alert refused: {e:?}")))?,
        );
    }
    if notify_families {
        let rows = req
            .tx
            .query_typed(
                "INSERT INTO attendance_outbox (id, school_id, kind, dedupe_key, payload) \
                 VALUES (app.uuid_v7(), (SELECT app.current_school_id()), 'session_change.notify', 'session_change:' || $1::uuid::text, \
                         jsonb_build_object('publication_id', $1::uuid::text)) RETURNING id",
                &[(&publication, Type::UUID)],
            )
            .await?;
        out.outbox.push(rows[0].try_get(0)?);
    }
    Ok(out)
}

/// The school's own way of writing, for the text of a notice.
#[derive(Clone, Debug)]
pub struct School {
    pub language: String,
    pub digit_system: String,
    pub month_names: String,
    pub calendar_display: String,
    pub label: String,
}

/// One session of a group on the day of the notice, as it stands when the notice is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lesson {
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub room: Option<String>,
    pub cancelled: bool,
}

/// One notice to write.
#[derive(Clone, Debug)]
pub enum Subject {
    /// The changed sessions of one group on one day.
    Group { group_id: Uuid, label: String, date: NaiveDate, lessons: Vec<Lesson> },
    /// A published holiday or closure; `last` is its last day.
    Holiday { exception_id: Uuid, label: String, first: NaiveDate, last: NaiveDate },
}

/// The notices of one outbox row.
#[derive(Clone, Debug)]
pub struct Pending {
    pub outbox_id: Uuid,
    pub publication_id: Uuid,
    pub school: School,
    pub subjects: Vec<Subject>,
}

/// The unprocessed `session_change.notify` rows among `ids`, locked until the caller commits.
pub async fn pending(job: &Job<'_>, ids: &[Uuid]) -> Result<Vec<Pending>> {
    let ids = ids.to_vec();
    let rows = job
        .tx
        .query_typed(
            "SELECT o.id, (o.payload->>'publication_id')::uuid, sc.default_language, sc.digit_system::text, sc.month_names::text, \
                    sc.calendar_display::text, coalesce(sc.name_ar, sc.name_latin) \
               FROM attendance_outbox o JOIN schools sc ON sc.id = o.school_id \
              WHERE o.school_id = (SELECT app.current_school_id()) AND o.id = ANY ($1) AND o.kind = 'session_change.notify' AND o.processed_at IS NULL \
              ORDER BY o.created_at, o.id FOR UPDATE OF o",
            &[(&ids, Type::UUID_ARRAY)],
        )
        .await?;
    let mut out = Vec::new();
    for r in &rows {
        let publication_id: Uuid = r.try_get(1)?;
        out.push(Pending {
            outbox_id: r.try_get(0)?,
            publication_id,
            school: School {
                language: r.try_get(2)?,
                digit_system: r.try_get(3)?,
                month_names: r.try_get(4)?,
                calendar_display: r.try_get(5)?,
                label: r.try_get(6)?,
            },
            subjects: subjects(job, publication_id).await?,
        });
    }
    Ok(out)
}

/// The sessions still ahead, by group and day, then the holidays that are not over. A session cancelled since then
/// has 038's own notice.
async fn subjects(job: &Job<'_>, publication: Uuid) -> Result<Vec<Subject>> {
    let rows = job
        .tx
        .query_typed(
            "SELECT s.group_id, g.label, s.session_date, s.start_time, s.end_time, rm.name, s.status = 'cancelled' \
               FROM sessions s JOIN schools sc ON sc.id = s.school_id \
               JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id \
               LEFT JOIN rooms rm ON rm.school_id = s.school_id AND rm.id = s.room_id \
              WHERE s.school_id = (SELECT app.current_school_id()) AND s.status <> 'withdrawn' \
                AND EXISTS (SELECT FROM session_changes c WHERE c.school_id = s.school_id AND c.session_id = s.id AND c.publication_id = $1 \
                               AND (s.status <> 'cancelled' OR c.kind = 'cancel')) \
                AND NOT EXISTS (SELECT FROM extra_sessions x WHERE x.school_id = s.school_id AND x.session_id = s.id) \
                AND (s.session_date + s.start_time) AT TIME ZONE sc.timezone > now() \
              ORDER BY s.session_date, g.label, s.group_id, s.start_time",
            &[(&publication, Type::UUID)],
        )
        .await?;
    let mut out: Vec<Subject> = Vec::new();
    for r in &rows {
        let (id, on): (Uuid, NaiveDate) = (r.try_get(0)?, r.try_get(2)?);
        let lesson = Lesson { start: r.try_get(3)?, end: r.try_get(4)?, room: r.try_get(5)?, cancelled: r.try_get(6)? };
        match out.last_mut() {
            Some(Subject::Group { group_id, date, lessons, .. }) if *group_id == id && *date == on => lessons.push(lesson),
            _ => out.push(Subject::Group { group_id: id, label: r.try_get(1)?, date: on, lessons: vec![lesson] }),
        }
    }
    let holidays = job
        .tx
        .query_typed(
            "SELECT e.id, e.label, e.starts_on, e.ends_on - 1 FROM calendar_exceptions e JOIN schools sc ON sc.id = e.school_id \
              WHERE e.school_id = (SELECT app.current_school_id()) AND e.publication_id = $1 AND e.status = 'published' \
                AND e.ends_on > (now() AT TIME ZONE sc.timezone)::date ORDER BY e.starts_on, e.id",
            &[(&publication, Type::UUID)],
        )
        .await?;
    for r in &holidays {
        out.push(Subject::Holiday { exception_id: r.try_get(0)?, label: r.try_get(1)?, first: r.try_get(2)?, last: r.try_get(3)? });
    }
    Ok(out)
}

/// One school notice (005) to every guardian with a verified link, current on the day, to a pupil enrolled then in
/// the group ($2) or, for a holiday ($3), in a group that has a session in it. The author is who published.
const SEND: &str = "\
WITH audience AS MATERIALIZED ( \
    SELECT DISTINCT g.person_id, l.student_id, l.id AS link_id, s.group_id, gr.label \
      FROM sessions s JOIN groups gr ON gr.school_id = s.school_id AND gr.id = s.group_id \
      JOIN group_enrolments e ON e.school_id = s.school_id AND e.group_id = s.group_id \
       AND e.starts_on <= s.session_date AND (e.ends_on IS NULL OR s.session_date < e.ends_on) \
      JOIN students st ON st.school_id = e.school_id AND st.id = e.student_id AND st.status = 'enrolled' \
      JOIN guardian_links l ON l.school_id = e.school_id AND l.student_id = e.student_id AND l.verified_at IS NOT NULL \
       AND daterange(l.starts_on, l.ends_on) @> s.session_date \
      JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
      LEFT JOIN calendar_exceptions x ON x.school_id = s.school_id AND x.id = $3 \
     WHERE s.school_id = (SELECT app.current_school_id()) AND s.status <> 'withdrawn' \
       AND ((s.group_id = $2 AND s.session_date = $4) \
            OR (s.session_date >= x.starts_on AND s.session_date < x.ends_on AND (x.programme_id IS NULL OR gr.programme_id = x.programme_id)))), \
notice AS ( \
    INSERT INTO inbox_notices (id, school_id, author_id, attribution_kind, attribution_label, audience_kind) \
    SELECT $5, p.school_id, p.published_by, 'office', $7, 'pupils' FROM timetable_publications p \
     WHERE p.school_id = (SELECT app.current_school_id()) AND p.id = $1 AND EXISTS (SELECT FROM audience) \
    RETURNING id, school_id, author_id), \
revision AS ( \
    INSERT INTO inbox_notice_revisions (id, school_id, notice_id, sequence, kind, body, important, request_acknowledgement, pin_until, ack_epoch, actor_id) \
    SELECT app.uuid_v7(), n.school_id, n.id, 1, 'published', $6, false, false, NULL, 1, n.author_id FROM notice n \
    RETURNING school_id, notice_id), \
recipients AS ( \
    INSERT INTO inbox_recipients (id, school_id, notice_id, person_id, addressed_role) \
    SELECT app.uuid_v7(), n.school_id, n.id, a.person_id, 'guardian' FROM notice n CROSS JOIN (SELECT DISTINCT person_id FROM audience) a \
    RETURNING id, school_id, person_id), \
paths AS ( \
    INSERT INTO inbox_recipient_paths (id, school_id, recipient_id, staff_membership_id, student_id, guardian_link_id, group_id, class_label) \
    SELECT app.uuid_v7(), r.school_id, r.id, NULL, a.student_id, a.link_id, a.group_id, a.label \
      FROM recipients r JOIN (SELECT DISTINCT ON (person_id, student_id) * FROM audience ORDER BY person_id, student_id, group_id) a ON a.person_id = r.person_id \
    ON CONFLICT DO NOTHING), \
intent AS ( \
    INSERT INTO inbox_alert_intents (id, school_id, notice_id, revision, kind) \
    SELECT app.uuid_v7(), r.school_id, r.notice_id, 1, 'publication' FROM revision r RETURNING id) \
SELECT (SELECT id FROM intent)";

/// Writes one notice with `body` (rendered by the caller in the school's language). Returns the alert intent to
/// announce; nothing when nobody is in its audience.
pub async fn send(job: &Job<'_>, p: &Pending, subject: &Subject, notice_id: Uuid, body: &str) -> Result<Option<Uuid>> {
    let (group, exception, date) = match subject {
        Subject::Group { group_id, date, .. } => (Some(*group_id), None, Some(*date)),
        Subject::Holiday { exception_id, .. } => (None, Some(*exception_id), None),
    };
    let rows = job
        .tx
        .query_typed(
            SEND,
            &[
                (&p.publication_id, Type::UUID),
                (&group, Type::UUID),
                (&exception, Type::UUID),
                (&date, Type::DATE),
                (&notice_id, Type::UUID),
                (&body, Type::TEXT),
                (&p.school.label, Type::TEXT),
            ],
        )
        .await?;
    Ok(rows.first().and_then(|r| r.get::<_, Option<Uuid>>(0)))
}

/// Marks the rows processed, in the transaction that wrote their notices.
pub async fn processed(job: &Job<'_>, ids: &[Uuid]) -> Result<()> {
    let ids = ids.to_vec();
    job.tx
        .execute_typed(
            "UPDATE attendance_outbox SET processed_at = now() WHERE school_id = (SELECT app.current_school_id()) AND id = ANY ($1)",
            &[(&ids, Type::UUID_ARRAY)],
        )
        .await?;
    Ok(())
}
