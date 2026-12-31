//! The families' notice, update and cancel follow-up (FR-028 to FR-033; research R8; data-model.md
//! `ExtraSessionNotice`).
//!
//! Migration 0089's triggers write one `extra_session.notify` outbox row per extra session and transaction
//! when it goes live, moves (date, time, room) or is cancelled. The queue consumer reads the session as it
//! is now ([`facts`]) and decides ([`plan`]):
//!
//! - live, never announced: the first notice to every guardian with a verified link, current on the
//!   session's date, to a pupil of the group on that date (005 FR-029, FR-036);
//! - live, announced before: an update to the first notice's guardians still eligible, the first notice as
//!   it now reads to guardians the change made eligible, and the cancel follow-up to those it made
//!   ineligible (FR-031);
//! - cancelled after a first notice: the cancel follow-up to the first notice's guardians still linked
//!   (FR-030). A session cancelled before any notice tells nobody.
//!
//! Each notice is an ordinary 005 notice from the school (author: who added the session, so a private reply
//! reaches her), audience `pupils`, with its paths per pupil, and an alert intent of 037 category
//! `school_notices` (FR-033) naming its inventory row. [`send`] is idempotent on (session, kind, outbox
//! event) through `extra_session_notices`, and the outbox rows are marked processed in the same transaction.
//! The text is rendered by the caller in the school's language; it never holds the reason (FR-029).

use chrono::{NaiveDate, NaiveTime};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::Result;
use crate::context::Job;
use crate::timetable::name_of;

/// What a notice text and the plan need about one outbox row.
#[derive(Clone, Debug)]
pub struct Facts {
    pub event_id: Uuid,
    pub session_id: Uuid,
    pub language: String,
    pub digit_system: String,
    pub month_names: String,
    pub calendar_display: String,
    pub school_label: String,
    pub group_label: String,
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub room_name: Option<String>,
    pub teacher_name: Option<String>,
    pub type_key: Option<String>,
    pub type_label: Option<String>,
    pub note: Option<String>,
    pub cancelled: bool,
    /// A first notice was sent before.
    pub announced: bool,
}

const FACTS: &str = "\
SELECT o.id, x.session_id, sc.default_language, sc.digit_system::text, coalesce(sc.name_ar, sc.name_latin), g.label, \
       s.session_date, s.start_time, s.end_time, r.name, tp.name_ar, tp.name_latin, t.default_key::text, t.label, x.note, \
       s.status = 'cancelled', \
       EXISTS (SELECT 1 FROM extra_session_notices n WHERE n.school_id = x.school_id AND n.session_id = x.session_id AND n.kind = 'first'), \
       sc.month_names::text, sc.calendar_display::text \
  FROM attendance_outbox o \
  JOIN schools sc ON sc.id = o.school_id \
  JOIN extra_sessions x ON x.school_id = o.school_id AND x.session_id = (o.payload->>'session_id')::uuid \
  JOIN extra_session_types t ON t.school_id = x.school_id AND t.id = x.type_id \
  JOIN sessions s ON s.school_id = x.school_id AND s.id = x.session_id \
  JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id \
  LEFT JOIN rooms r ON r.school_id = s.school_id AND r.id = s.room_id \
  LEFT JOIN app.session_teacher_of_record tor ON tor.school_id = s.school_id AND tor.session_id = s.id \
  LEFT JOIN staff ts ON ts.school_id = s.school_id AND ts.id = tor.staff_id \
  LEFT JOIN persons tp ON tp.school_id = ts.school_id AND tp.id = ts.person_id \
 WHERE o.school_id = (SELECT app.current_school_id()) AND o.id = ANY ($1) AND o.kind = 'extra_session.notify' \
   AND o.processed_at IS NULL AND (o.not_before IS NULL OR o.not_before <= now()) \
 ORDER BY o.created_at, o.id";

/// The facts of the unprocessed `extra_session.notify` rows among `ids`, oldest first.
pub async fn facts(job: &Job<'_>, ids: &[Uuid]) -> Result<Vec<Facts>> {
    let ids = ids.to_vec();
    let rows = job.tx.query_typed(FACTS, &[(&ids, Type::UUID_ARRAY)]).await?;
    rows.iter()
        .map(|r| {
            let (ar, latin): (Option<String>, Option<String>) = (r.try_get(10)?, r.try_get(11)?);
            Ok(Facts {
                event_id: r.try_get(0)?,
                session_id: r.try_get(1)?,
                language: r.try_get(2)?,
                digit_system: r.try_get(3)?,
                school_label: r.try_get(4)?,
                group_label: r.try_get(5)?,
                date: r.try_get(6)?,
                start: r.try_get(7)?,
                end: r.try_get(8)?,
                room_name: r.try_get(9)?,
                teacher_name: (ar.is_some() || latin.is_some()).then(|| name_of(ar, latin)),
                type_key: r.try_get(12)?,
                type_label: r.try_get(13)?,
                note: r.try_get(14)?,
                cancelled: r.try_get(15)?,
                announced: r.try_get(16)?,
                month_names: r.try_get(17)?,
                calendar_display: r.try_get(18)?,
            })
        })
        .collect()
}

/// Which notice to send, to whom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Send {
    /// The first notice to every eligible guardian.
    FirstToEligible,
    /// The first notice, as it now reads, to eligible guardians who never got it.
    FirstToNewlyEligible,
    /// The update to the first notice's guardians still eligible.
    UpdateToFirst,
    /// The cancel follow-up to the first notice's guardians still linked.
    CancelToFirst,
    /// The cancel follow-up to the first notice's guardians no longer eligible after a change.
    CancelToNoLongerEligible,
}

impl Send {
    /// `extra_session_notice_kind`.
    pub fn kind(self) -> &'static str {
        match self {
            Send::FirstToEligible | Send::FirstToNewlyEligible => "first",
            Send::UpdateToFirst => "update",
            Send::CancelToFirst | Send::CancelToNoLongerEligible => "cancel",
        }
    }

    /// The history row's kind.
    pub fn event_kind(self) -> &'static str {
        match self.kind() {
            "first" => "notice_sent",
            "update" => "update_sent",
            _ => "cancel_notice_sent",
        }
    }

    /// The 037 inventory row (`domain::notifications::Event`).
    pub fn push_event(self) -> domain::notifications::Event {
        use domain::notifications::Event;
        match self.kind() {
            "first" => Event::ExtraSessionLive,
            "update" => Event::ExtraSessionChanged,
            _ => Event::ExtraSessionCancelled,
        }
    }
}

/// What to send for the facts (see the module docs).
pub fn plan(f: &Facts) -> Vec<Send> {
    match (f.cancelled, f.announced) {
        (true, true) => vec![Send::CancelToFirst],
        (true, false) => Vec::new(),
        (false, false) => vec![Send::FirstToEligible],
        (false, true) => vec![Send::UpdateToFirst, Send::FirstToNewlyEligible, Send::CancelToNoLongerEligible],
    }
}

// The guardians of the group's pupils on the session's date, with a verified link current on that date.
const ELIGIBLE: &str = "\
eligible AS MATERIALIZED ( \
    SELECT DISTINCT g.person_id, l.student_id, l.id AS link_id, s.group_id, gr.label \
      FROM sess s \
      JOIN groups gr ON gr.school_id = s.school_id AND gr.id = s.group_id \
      JOIN group_enrolments e ON e.school_id = s.school_id AND e.group_id = s.group_id \
       AND e.starts_on <= s.session_date AND (e.ends_on IS NULL OR s.session_date < e.ends_on) \
      JOIN students st ON st.school_id = e.school_id AND st.id = e.student_id AND st.status = 'enrolled' \
      JOIN guardian_links l ON l.school_id = e.school_id AND l.student_id = e.student_id AND l.verified_at IS NOT NULL \
       AND daterange(l.starts_on, l.ends_on) @> s.session_date \
      JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id), \
first_got AS MATERIALIZED ( \
    SELECT DISTINCT r.person_id, p.student_id, p.guardian_link_id AS link_id \
      FROM extra_session_notices n \
      JOIN inbox_recipients r ON r.school_id = n.school_id AND r.notice_id = n.notice_id AND r.addressed_role = 'guardian' \
      JOIN inbox_recipient_paths p ON p.school_id = r.school_id AND p.recipient_id = r.id \
     WHERE n.school_id = (SELECT app.current_school_id()) AND n.session_id = $1 AND n.kind = 'first'), \
still_linked AS MATERIALIZED ( \
    SELECT f.person_id, f.student_id, f.link_id, NULL::uuid AS group_id, NULL::text AS label FROM first_got f \
      JOIN guardian_links l ON l.school_id = (SELECT app.current_school_id()) AND l.id = f.link_id AND l.verified_at IS NOT NULL \
      JOIN schools sc ON sc.id = l.school_id \
     WHERE daterange(l.starts_on, l.ends_on) @> (now() AT TIME ZONE sc.timezone)::date), \
audience AS ( \
    SELECT person_id, student_id, link_id, group_id, label FROM eligible WHERE $8 = 'eligible' \
    UNION ALL \
    SELECT e.person_id, e.student_id, e.link_id, e.group_id, e.label FROM eligible e \
     WHERE $8 = 'first_eligible' AND e.person_id IN (SELECT person_id FROM first_got) \
    UNION ALL \
    SELECT e.person_id, e.student_id, e.link_id, e.group_id, e.label FROM eligible e \
     WHERE $8 = 'newly_eligible' AND e.person_id NOT IN (SELECT person_id FROM first_got) \
    UNION ALL \
    SELECT person_id, student_id, link_id, group_id, label FROM still_linked WHERE $8 = 'first_linked' \
    UNION ALL \
    SELECT person_id, student_id, link_id, group_id, label FROM still_linked \
     WHERE $8 = 'no_longer_eligible' AND person_id NOT IN (SELECT person_id FROM eligible))";

const SEND: &str = "\
sent AS ( \
    SELECT 1 FROM extra_session_notices n WHERE n.school_id = (SELECT app.current_school_id()) AND n.session_id = $1 \
       AND n.kind = $3::text::extra_session_notice_kind AND n.event_id = $2), \
notice AS ( \
    INSERT INTO inbox_notices (id, school_id, author_id, attribution_kind, attribution_label, audience_kind) \
    SELECT $4, x.school_id, x.added_by, 'office', $6, 'pupils' FROM extra_sessions x \
     WHERE x.school_id = (SELECT app.current_school_id()) AND x.session_id = $1 \
       AND NOT EXISTS (SELECT FROM sent) AND EXISTS (SELECT FROM audience) \
    RETURNING id, school_id, author_id), \
revision AS ( \
    INSERT INTO inbox_notice_revisions (id, school_id, notice_id, sequence, kind, body, important, request_acknowledgement, \
        pin_until, ack_epoch, actor_id) \
    SELECT app.uuid_v7(), n.school_id, n.id, 1, 'published', $5, false, false, NULL, 1, n.author_id FROM notice n \
    RETURNING school_id, notice_id), \
recipients AS ( \
    INSERT INTO inbox_recipients (id, school_id, notice_id, person_id, addressed_role) \
    SELECT app.uuid_v7(), n.school_id, n.id, a.person_id, 'guardian' FROM notice n \
      CROSS JOIN (SELECT DISTINCT person_id FROM audience) a \
    RETURNING id, school_id, person_id), \
paths AS ( \
    INSERT INTO inbox_recipient_paths (id, school_id, recipient_id, staff_membership_id, student_id, guardian_link_id, group_id, class_label) \
    SELECT app.uuid_v7(), r.school_id, r.id, NULL, a.student_id, a.link_id, a.group_id, a.label \
      FROM recipients r JOIN (SELECT DISTINCT person_id, student_id, link_id, group_id, label FROM audience) a ON a.person_id = r.person_id \
    ON CONFLICT DO NOTHING), \
intent AS ( \
    INSERT INTO inbox_alert_intents (id, school_id, notice_id, revision, kind, event, category) \
    SELECT app.uuid_v7(), r.school_id, r.notice_id, 1, 'publication', $7, 'school_notices' FROM revision r \
    RETURNING id), \
link AS ( \
    INSERT INTO extra_session_notices (school_id, session_id, kind, event_id, notice_id) \
    SELECT n.school_id, $1, $3::text::extra_session_notice_kind, $2, n.id FROM notice n), \
history AS ( \
    INSERT INTO extra_session_events (id, school_id, session_id, kind, actor, channel) \
    SELECT app.uuid_v7(), n.school_id, $1, $9::text::extra_session_event_kind, NULL, 'system' FROM notice n) \
SELECT (SELECT id FROM intent), (SELECT count(*) FROM recipients)";

fn audience_rule(s: Send) -> &'static str {
    match s {
        Send::FirstToEligible => "eligible",
        Send::FirstToNewlyEligible => "newly_eligible",
        Send::UpdateToFirst => "first_eligible",
        Send::CancelToFirst => "first_linked",
        Send::CancelToNoLongerEligible => "no_longer_eligible",
    }
}

/// Sends one notice of `facts` with `body` (rendered by the caller). Writes nothing when this notice was
/// already sent for this outbox row or nobody is in its audience. Returns the alert intent to announce.
pub async fn send(job: &Job<'_>, f: &Facts, what: Send, notice_id: Uuid, body: &str) -> Result<Option<Uuid>> {
    let sql = format!(
        "WITH sess AS (SELECT s.* FROM sessions s WHERE s.school_id = (SELECT app.current_school_id()) AND s.id = $1), {ELIGIBLE}, {SEND}"
    );
    let kind = what.kind();
    let rule = audience_rule(what);
    let event = what.push_event().code();
    let history = what.event_kind();
    let rows = job
        .tx
        .query_typed(
            &sql,
            &[
                (&f.session_id, Type::UUID),
                (&f.event_id, Type::UUID),
                (&kind, Type::TEXT),
                (&notice_id, Type::UUID),
                (&body, Type::TEXT),
                (&f.school_label, Type::TEXT),
                (&event, Type::TEXT),
                (&rule, Type::TEXT),
                (&history, Type::TEXT),
            ],
        )
        .await?;
    Ok(rows.first().and_then(|r| r.get::<_, Option<Uuid>>(0)))
}

/// Marks the `extra_session.notify` rows among `ids` processed.
pub async fn processed(job: &Job<'_>, ids: &[Uuid]) -> Result<()> {
    let ids = ids.to_vec();
    job.tx
        .execute_typed(
            "UPDATE attendance_outbox SET processed_at = now() \
              WHERE school_id = (SELECT app.current_school_id()) AND id = ANY ($1) AND kind = 'extra_session.notify' AND processed_at IS NULL AND (not_before IS NULL OR not_before <= now())",
            &[(&ids, Type::UUID_ARRAY)],
        )
        .await?;
    Ok(())
}

/// The `extra_session.notify` rows of `ids`, so a mixed queue message can be split by its consumer.
pub async fn notify_ids(tx: &impl GenericClient, ids: &[Uuid]) -> Result<Vec<Uuid>> {
    let ids = ids.to_vec();
    let rows = tx
        .query_typed("SELECT id FROM attendance_outbox WHERE id = ANY ($1) AND kind = 'extra_session.notify'", &[(&ids, Type::UUID_ARRAY)])
        .await?;
    Ok(rows.iter().map(|r| r.get(0)).collect())
}

/// The `extra_session.notify` rows this transaction wrote (their `created_at` is the transaction's
/// `now()`), for the handler to enqueue after its commit. The sweep re-enqueues what this misses.
pub async fn written_here(tx: &impl GenericClient) -> Result<Vec<Uuid>> {
    let rows = tx
        .query_typed("SELECT id FROM attendance_outbox WHERE kind = 'extra_session.notify' AND created_at = now() AND enqueued_at IS NULL", &[])
        .await?;
    Ok(rows.iter().map(|r| r.get(0)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(cancelled: bool, announced: bool) -> Facts {
        Facts {
            event_id: Uuid::nil(),
            session_id: Uuid::nil(),
            language: "ar".into(),
            digit_system: "western".into(),
            month_names: "maghreb".into(),
            calendar_display: "gregorian".into(),
            school_label: String::new(),
            group_label: String::new(),
            date: NaiveDate::from_ymd_opt(2027, 1, 4).unwrap(),
            start: NaiveTime::from_hms_opt(13, 30, 0).unwrap(),
            end: NaiveTime::from_hms_opt(14, 30, 0).unwrap(),
            room_name: None,
            teacher_name: None,
            type_key: None,
            type_label: None,
            note: None,
            cancelled,
            announced,
        }
    }

    #[test]
    fn the_plan_follows_what_the_families_were_told() {
        assert_eq!(plan(&facts(false, false)), vec![Send::FirstToEligible]);
        assert_eq!(plan(&facts(true, false)), Vec::<Send>::new(), "cancelled before any notice: nobody is told");
        assert_eq!(plan(&facts(true, true)), vec![Send::CancelToFirst]);
        assert_eq!(plan(&facts(false, true)), vec![Send::UpdateToFirst, Send::FirstToNewlyEligible, Send::CancelToNoLongerEligible]);
    }
}
