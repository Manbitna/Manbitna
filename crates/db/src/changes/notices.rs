//! Who is told of a published one-off change or holiday (003 FR-025): the teachers it affects at once, as
//! mandatory staff alerts, and the guardians of its groups from the `session_change.notify` outbox row, one
//! notice per group and day and one per holiday. Sessions that have started send nothing, and an extra session
//! keeps 039's own notices. The row is locked, projected and marked processed in one transaction, so a replayed
//! message writes nothing twice.

use std::collections::BTreeMap;

use chrono::NaiveDate;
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
    /// 064: the families' alerts of the changed lessons.
    pub intents: Vec<Uuid>,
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
        // 064 FR-032: the changed lessons are told by push, card and mark, one push for each child.
        let changes = req
            .tx
            .query_typed(
                "SELECT DISTINCT change_id FROM session_changes WHERE school_id = (SELECT app.current_school_id()) AND publication_id = $1 AND change_id IS NOT NULL",
                &[(&publication, Type::UUID)],
            )
            .await?
            .iter()
            .map(|r| r.try_get(0))
            .collect::<std::result::Result<Vec<Uuid>, _>>()?;
        if !changes.is_empty() {
            out.intents = crate::timetable_changes::tell_families(req, &changes).await?;
        }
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

/// One notice to write.
#[derive(Clone, Debug)]
pub enum Subject {
    /// A published holiday or closure; `last` is its last day. A changed lesson has no message (064 FR-032):
    /// its families get a push, a card and a mark.
    Holiday { exception_id: Uuid, label: String, first: NaiveDate, last: NaiveDate },
}

/// The notices of one outbox row.
#[derive(Clone, Debug)]
pub struct Pending {
    pub outbox_id: Uuid,
    pub publication_id: Uuid,
    pub school: School,
    pub subjects: Vec<Subject>,
    /// 064: the alerts of the publication's changed lessons, for the queue.
    pub intents: Vec<Uuid>,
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
            intents: job
                .tx
                .query_typed(
                    "SELECT DISTINCT f.intent_id FROM session_changes x \
                       JOIN inbox_feature_sources f ON f.school_id = x.school_id AND f.source_table = 'timetable_changes' AND f.source_id = x.change_id \
                      WHERE x.school_id = (SELECT app.current_school_id()) AND x.publication_id = $1",
                    &[(&publication_id, Type::UUID)],
                )
                .await?
                .iter()
                .map(|r| r.try_get(0))
                .collect::<std::result::Result<_, _>>()?,
        });
    }
    Ok(out)
}

/// The holidays of the publication that are not over.
async fn subjects(job: &Job<'_>, publication: Uuid) -> Result<Vec<Subject>> {
    let mut out = Vec::new();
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

/// One school notice (005) of a holiday ($2) to every guardian with a verified link, current on the day, to a pupil
/// enrolled then in a group that has a session in it. The author is who published.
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
      JOIN calendar_exceptions x ON x.school_id = s.school_id AND x.id = $2 \
     WHERE s.school_id = (SELECT app.current_school_id()) AND s.status <> 'withdrawn' \
       AND s.session_date >= x.starts_on AND s.session_date < x.ends_on AND (x.programme_id IS NULL OR gr.programme_id = x.programme_id)), \
notice AS ( \
    INSERT INTO inbox_notices (id, school_id, author_id, attribution_kind, attribution_label, audience_kind) \
    SELECT $3, p.school_id, p.published_by, 'office', $5, 'pupils' FROM timetable_publications p \
     WHERE p.school_id = (SELECT app.current_school_id()) AND p.id = $1 AND EXISTS (SELECT FROM audience) \
    RETURNING id, school_id, author_id), \
revision AS ( \
    INSERT INTO inbox_notice_revisions (id, school_id, notice_id, sequence, kind, body, important, request_acknowledgement, pin_until, ack_epoch, actor_id) \
    SELECT app.uuid_v7(), n.school_id, n.id, 1, 'published', $4, false, false, NULL, 1, n.author_id FROM notice n \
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
    let Subject::Holiday { exception_id, .. } = subject;
    let rows = job
        .tx
        .query_typed(
            SEND,
            &[
                (&p.publication_id, Type::UUID),
                (exception_id, Type::UUID),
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
