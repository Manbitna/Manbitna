//! Cancelling a session from anywhere (038 FR-047 to FR-062; research R14 to R16). One function for every
//! entry point: an extra session goes through 039, a session of a confirmed absence through the cover
//! desk's decision (004), any other through 003. Each writes one `session_cancellations` row, the
//! families' outbox row and the staff alerts in the caller's transaction. Who may act is decided by
//! `domain::session_cancel` over the facts read here, under the session's row lock when writing.

pub mod notices;

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use domain::cover::DecisionKind;
use domain::extra_sessions::Channel;
use domain::notifications::Event;
use domain::session_cancel::{self as rules, Facts, Reason};
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::context::Request;
use crate::cover;
use crate::extra_sessions::new_ids;
use crate::registers::{RegisterMarks, has_marks};
use crate::sessions::{self, CancelReason};
use crate::staff_alerts::{StaffAlertTarget, enqueue_staff_alert};
use crate::timetable_changes::{Action, Record, Scope};
use crate::timetable::name_of;
use crate::{Error, Result};

/// The route key of the staff alerts: the dated session.
/// The route key for dated session staff alerts (opens Register).
pub const ROUTE: &str = "session";
/// The route key for a teacher-cancelled session review alert to the direction.
pub const CANCEL_REVIEW_ROUTE: &str = "session_cancellation";

#[derive(Debug)]
pub enum Refusal {
    NotFound,
    Rule(rules::Refusal),
    /// The session changed after the confirmation opened (`session_changed`).
    Changed,
    /// A restore whose room, teacher or group is taken (`slot_clash`).
    Clash,
    Db(Error),
}

impl From<Error> for Refusal {
    fn from(e: Error) -> Self {
        Refusal::Db(e)
    }
}
impl From<tokio_postgres::Error> for Refusal {
    fn from(e: tokio_postgres::Error) -> Self {
        Refusal::Db(Error::Postgres(e))
    }
}

pub type Outcome<T> = std::result::Result<T, Refusal>;

/// The latest cancellation or restoration made here.
#[derive(Clone, Debug)]
pub struct Last {
    pub id: Uuid,
    pub reason: Option<Reason>,
    pub reason_text: Option<String>,
    pub notify_families: bool,
}

/// One dated session as the confirmation shows it.
#[derive(Clone, Debug)]
pub struct View {
    pub session_id: Uuid,
    pub group_id: Uuid,
    pub group_label: String,
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    /// Who teaches it: the substitute when it is covered.
    pub teacher_id: Option<Uuid>,
    pub teacher_name: Option<String>,
    pub cancel_reason: Option<String>,
    /// Opaque; sent back on confirm (FR-061).
    pub revision: String,
    pub facts: Facts,
    /// The confirmed absence this session belongs to, and the decision that stands on it.
    pub absence_id: Option<Uuid>,
    pub decision_id: Option<Uuid>,
    /// Guardians with an active link to a pupil of the group on that date.
    pub guardians: i64,
    /// The cancellation in force, when it was made here.
    pub last: Option<Last>,
    /// A group request of this session that still waits for guardians (FR-059).
    pub open_group: Option<Uuid>,
    /// The actor teaches this session or its group: they may read its page.
    pub teaches: bool,
}

impl View {
    /// «غياب المعلّم» when a confirmed absence covers the session (FR-050).
    pub fn suggested(&self) -> Option<Reason> {
        self.absence_id.map(|_| Reason::TeacherAbsence)
    }
}

const VIEW: &str = "\
SELECT s.group_id, g.label, s.session_date, s.start_time, s.end_time, tp.name_ar, tp.name_latin, s.status::text, \
       s.cancel_reason::text, \
       md5(concat_ws('|', s.status, s.session_date, s.start_time, s.end_time, coalesce(s.room_id::text, '-'), \
                     coalesce(s.teacher_id::text, '-'), coalesce(tor.staff_id::text, '-'))), \
       s.status IN ('scheduled', 'changed') AND s.locked_at IS NULL AND s.taught_at IS NULL, \
       ceil(extract(epoch FROM (s.session_date + s.start_time) - l.at) / 60)::int8, \
       s.session_date = l.at::date, (s.session_date + s.end_time) <= l.at, \
       x.session_id IS NOT NULL, coalesce(x.added_by = (SELECT app.current_membership_id()), false), \
       coalesce(tor.source = 'cover', false), \
       EXISTS (SELECT FROM staff me \
                 JOIN teaching_assignments a ON a.school_id = me.school_id AND a.staff_id = me.id AND a.group_id = s.group_id \
                  AND a.starts_on <= s.session_date AND (a.ends_on IS NULL OR s.session_date < a.ends_on) \
                WHERE me.school_id = s.school_id AND me.id = s.teacher_id \
                  AND me.person_id = (SELECT app.current_person_id()) \
                  AND me.starts_on <= s.session_date AND (me.ends_on IS NULL OR s.session_date < me.ends_on)), \
       d.id, coalesce(da.id, ab.id), \
       (SELECT count(DISTINCT l.guardian_id) FROM group_enrolments e \
          JOIN students st ON st.school_id = e.school_id AND st.id = e.student_id AND st.status = 'enrolled' \
          JOIN guardian_links l ON l.school_id = e.school_id AND l.student_id = e.student_id AND l.verified_at IS NOT NULL \
           AND daterange(l.starts_on, l.ends_on) @> s.session_date \
         WHERE e.school_id = s.school_id AND e.group_id = s.group_id \
           AND e.starts_on <= s.session_date AND (e.ends_on IS NULL OR s.session_date < e.ends_on)), \
       c.id, c.reason_code, c.reason_text, c.notify_families, \
       EXISTS (SELECT FROM presence_request_groups q WHERE q.school_id = s.school_id AND q.session_id = s.id \
                  AND (c.id IS NULL OR q.created_at >= c.created_at)), \
       (SELECT p.group_id FROM presence_requests p JOIN presence_request_groups q ON q.school_id = p.school_id AND q.id = p.group_id \
         WHERE q.school_id = s.school_id AND q.session_id = s.id AND p.state = 'open' ORDER BY q.created_at DESC LIMIT 1), \
       tor.staff_id, \
       EXISTS (SELECT FROM staff me WHERE me.school_id = s.school_id AND me.person_id = (SELECT app.current_person_id()) \
                  AND (me.id IN (s.teacher_id, tor.staff_id) OR EXISTS (SELECT FROM teaching_assignments a \
                       WHERE a.school_id = me.school_id AND a.staff_id = me.id AND a.group_id = s.group_id \
                         AND a.starts_on <= s.session_date AND (a.ends_on IS NULL OR s.session_date < a.ends_on)))) \
  FROM sessions s \
  JOIN schools sc ON sc.id = s.school_id \
  CROSS JOIN LATERAL (SELECT now() AT TIME ZONE sc.timezone AS at) l \
  JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id \
  LEFT JOIN app.session_teacher_of_record tor ON tor.school_id = s.school_id AND tor.session_id = s.id \
  LEFT JOIN staff ts ON ts.school_id = s.school_id AND ts.id = tor.staff_id \
  LEFT JOIN persons tp ON tp.school_id = ts.school_id AND tp.id = ts.person_id \
  LEFT JOIN extra_sessions x ON x.school_id = s.school_id AND x.session_id = s.id \
  LEFT JOIN cover_decisions d ON d.school_id = s.school_id AND d.session_id = s.id AND d.superseded_at IS NULL \
  LEFT JOIN teacher_absences da ON da.school_id = d.school_id AND da.id = d.absence_id AND da.status = 'confirmed' \
  LEFT JOIN LATERAL (SELECT a.id FROM teacher_absences a \
                      WHERE a.school_id = s.school_id AND a.staff_id = tor.staff_id AND a.status = 'confirmed' \
                        AND tstzrange((s.session_date + s.start_time) AT TIME ZONE sc.timezone, \
                                      (s.session_date + s.end_time) AT TIME ZONE sc.timezone) && tstzrange(a.starts_at, a.ends_at) \
                      ORDER BY a.starts_at DESC, a.id LIMIT 1) ab ON true \
  LEFT JOIN LATERAL (SELECT c.* FROM session_cancellations c \
                      WHERE c.school_id = s.school_id AND c.session_id = s.id \
                      ORDER BY c.created_at DESC, c.id DESC LIMIT 1) c ON c.kind = 'cancelled' AND s.status = 'cancelled' \
 WHERE s.school_id = (SELECT app.current_school_id()) AND s.id = $1 AND s.status <> 'withdrawn'";

/// The session with the actor's facts. Reads only.
pub async fn view(req: &Request<'_>, session: Uuid) -> Result<Option<View>> {
    let rows = req.tx.query_typed(VIEW, &[(&session, Type::UUID)]).await?;
    let Some(r) = rows.first() else {
        return Ok(None);
    };
    let marks = has_marks(&req.tx, session).await?;
    let status: String = r.try_get(7)?;
    let cancel_reason: Option<String> = r.try_get(8)?;
    let name = name_of(r.try_get(5)?, r.try_get(6)?);
    let calendar = matches!(cancel_reason.as_deref(), Some("holiday" | "closure"));
    let last = r.try_get::<_, Option<Uuid>>(21)?.map(|id| Last {
        id,
        reason: r.get::<_, Option<String>>(22).as_deref().and_then(Reason::parse),
        reason_text: r.get(23),
        notify_families: r.get(24),
    });
    Ok(Some(View {
        session_id: session,
        group_id: r.try_get(0)?,
        group_label: r.try_get(1)?,
        date: r.try_get(2)?,
        start: r.try_get(3)?,
        end: r.try_get(4)?,
        teacher_name: (!name.is_empty()).then_some(name),
        revision: r.try_get(9)?,
        facts: Facts {
            office: req.actor.role.is_office(),
            teacher: req.actor.role == domain::Role::Teacher,
            own: r.try_get(17)?,
            covered: r.try_get(16)?,
            extra: r.try_get(14)?,
            added_by_actor: r.try_get(15)?,
            cancelled: status == "cancelled",
            editable: r.try_get(10)?,
            has_marks: marks,
            minutes_to_start: r.try_get(11)?,
            today: r.try_get(12)?,
            ended: r.try_get(13)?,
            restorable_cause: matches!(cancel_reason.as_deref(), Some("office" | "teacher")),
            calendar,
            called: r.try_get(25)?,
        },
        cancel_reason,
        decision_id: r.try_get(18)?,
        absence_id: r.try_get(19)?,
        guardians: r.try_get(20)?,
        last,
        open_group: r.try_get(26)?,
        teacher_id: r.try_get(27)?,
        teaches: r.try_get(28)?,
    }))
}

/// One confirm.
pub struct Cancel<'a> {
    /// Chosen when the confirmation opened (FR-061).
    pub id: Uuid,
    pub revision: &'a str,
    pub channel: Channel,
    pub reason: Option<(Reason, Option<String>)>,
    /// The reason in the school's words, for the session's note and the audit; never sent to a family.
    pub note: Option<&'a str>,
    pub notify_families: bool,
    pub now: DateTime<Utc>,
}

/// What a write left to announce after the commit.
#[derive(Debug)]
pub struct Done {
    pub cancellation_id: Uuid,
    /// The same id was confirmed before: nothing was written.
    pub replayed: bool,
    pub outbox: Vec<Uuid>,
    pub alerts: Vec<Uuid>,
}

/// Serialises the writes of one session.
pub async fn lock(req: &Request<'_>, session: Uuid) -> Result<()> {
    req.tx.query_typed("SELECT 1 FROM sessions WHERE school_id = (SELECT app.current_school_id()) AND id = $1 FOR UPDATE", &[(&session, Type::UUID)]).await?;
    Ok(())
}

/// Cancels one dated session at once (FR-047 to FR-050, FR-060 to FR-062).
pub async fn cancel(req: &Request<'_>, session: Uuid, input: &Cancel<'_>) -> Outcome<Done> {
    lock(req, session).await?;
    let seen = req
        .tx
        .query_typed(
            "SELECT 1 FROM session_cancellations WHERE school_id = (SELECT app.current_school_id()) AND id = $1 AND session_id = $2 \
                AND actor = (SELECT app.current_membership_id())",
            &[(&input.id, Type::UUID), (&session, Type::UUID)],
        )
        .await?;
    if !seen.is_empty() {
        return Ok(Done { cancellation_id: input.id, replayed: true, outbox: Vec::new(), alerts: Vec::new() });
    }
    let v = view(req, session).await?.ok_or(Refusal::NotFound)?;
    rules::may_cancel(v.facts).map_err(Refusal::Rule)?;
    if v.revision != input.revision {
        return Err(Refusal::Changed);
    }
    // Before the writes: once cancelled, a cover assignment that ends no longer names the substitute.
    let teachers = teachers_of(req, session).await?;
    let mut decision = None;
    if let Some(absence_id) = v.absence_id {
        let [decision_id, assignment_id, outbox_id, invitation_id, membership_id, grant_id] = new_ids::<6>(&req.tx).await?;
        cover::decide(
            req,
            &cover::DecideInput {
                decision_id,
                assignment_id,
                outbox_id,
                invitation_id,
                membership_id,
                grant_id,
                token_hash: [0; 32],
                session_id: session,
                absence_id,
                expected_decision_id: v.decision_id,
                kind: DecisionKind::Cancelled,
                substitute_staff_id: None,
                override_reason: None,
                note: input.note,
                change_reason: input.note,
                invite_email: None,
                allow_announcements: false,
                now: input.now,
            },
        )
        .await
        .map_err(|e| match e {
            cover::Refusal::Db(e) => Refusal::Db(e),
            cover::Refusal::SessionHasMarks => Refusal::Rule(rules::Refusal::HasMarks),
            cover::Refusal::NotFound => Refusal::NotFound,
            _ => Refusal::Changed,
        })?;
        decision = Some(decision_id);
    } else if v.facts.extra {
        use crate::extra_sessions::Refusal as X;
        crate::extra_sessions::edit::cancel(req, input.channel, session, input.note).await.map_err(|e| match e {
            X::Db(e) => Refusal::Db(e),
            X::NotFound => Refusal::NotFound,
            X::NotReachable => Refusal::Rule(rules::Refusal::Forbidden),
            _ => Refusal::Rule(rules::Refusal::NotEditable),
        })?;
    } else {
        let why = if v.facts.office { CancelReason::Office } else { CancelReason::Teacher };
        sessions::cancel(req, &RegisterMarks::new(&req.tx), session, why, input.note).await.map_err(timetable)?;
    }
    // An extra session always has 039's own notice (FR-055), announced by its trigger.
    let notify = input.notify_families && rules::offer(v.facts).notice;
    let reason = input.reason.as_ref().map(|(r, _)| r.code());
    let text = input.reason.as_ref().and_then(|(_, t)| t.clone());
    record(req, input.id, session, "cancelled", reason, text.as_deref(), input.channel, notify || v.facts.extra, decision, None).await?;
    // 064 R5: the office's cancellation of a regular lesson is in the recent changes, and can be undone there.
    if v.facts.office && !v.facts.extra && decision.is_none() {
        let state = sessions::state(&req.tx, session, false).await?.ok_or(Refusal::NotFound)?;
        let mut change = Record::new(input.id, input.id, Action::Cancel, Scope::Once, state.session_date, input.channel.as_str());
        change.cancellation_id = Some(input.id);
        change.notify_families = notify;
        change.at_once = v.facts.minutes_to_start <= 120;
        change.write(req).await?;
    }
    // 064 FR-030: what the recent changes can undo waits five minutes, so that an undo stays silent.
    let wait = v.facts.office && !v.facts.extra && decision.is_none() && v.facts.minutes_to_start > 120;
    let outbox = if notify { vec![enqueue(req, input.id, wait).await?] } else { Vec::new() };
    // 039 pushes its own staff rows; the cover desk's decision tells the absent teacher and the substitute.
    let alerts = match (v.facts.office, v.facts.extra && decision.is_none(), decision) {
        (_, true, _) | (true, _, Some(_)) => Vec::new(),
        (true, false, None) => tell(req, session, Event::SessionChangedByOffice, ROUTE, &teachers).await?,
        (false, false, _) => tell(req, session, Event::SessionCancelledByTeacher, CANCEL_REVIEW_ROUTE, &direction(req).await?).await?,
    };
    Ok(Done { cancellation_id: input.id, replayed: false, outbox, alerts })
}

/// Restores a session the office or its teacher cancelled, before its start (FR-059).
pub async fn restore(req: &Request<'_>, session: Uuid, channel: Channel) -> Outcome<Done> {
    lock(req, session).await?;
    let v = view(req, session).await?.ok_or(Refusal::NotFound)?;
    if !v.facts.office {
        return Err(Refusal::Rule(rules::Refusal::Forbidden));
    }
    if !rules::may_restore(v.facts) {
        return Err(Refusal::Rule(if v.facts.cancelled && v.facts.minutes_to_start <= 0 { rules::Refusal::Started } else { rules::Refusal::NotEditable }));
    }
    let expected = if v.cancel_reason.as_deref() == Some("teacher") { CancelReason::Teacher } else { CancelReason::Office };
    sessions::reinstate(req, session, expected).await.map_err(timetable)?;
    // The clash constraints are deferred to the commit; check them here so the answer is a refusal.
    if let Err(e) = req.tx.batch_execute("SET CONSTRAINTS ALL IMMEDIATE; SET CONSTRAINTS ALL DEFERRED").await {
        return Err(if e.code() == Some(&tokio_postgres::error::SqlState::EXCLUSION_VIOLATION) { Refusal::Clash } else { e.into() });
    }
    let [id] = new_ids::<1>(&req.tx).await?;
    let notify = v.last.as_ref().is_some_and(|l| l.notify_families) && !v.facts.extra;
    record(req, id, session, "restored", None, None, channel, notify, None, v.last.as_ref().map(|l| l.id)).await?;
    if let Some(last) = v.last.as_ref() {
        undone(req, last.id, id, channel).await?;
    }
    let outbox = if notify { vec![enqueue(req, id, false).await?] } else { Vec::new() };
    let teachers = teachers_of(req, session).await?;
    let alerts = tell(req, session, Event::SessionChangedByOffice, ROUTE, &teachers).await?;
    Ok(Done { cancellation_id: id, replayed: false, outbox, alerts })
}

/// The undo row of a restored cancellation, unless the undo from the timetable wrote it already (064).
async fn undone(req: &Request<'_>, cancellation: Uuid, restoration: Uuid, channel: Channel) -> Result<()> {
    let rows = req
        .tx
        .query_typed(
            "SELECT c.id, c.effective_from, c.notify_families FROM timetable_changes c \
              WHERE c.school_id = (SELECT app.current_school_id()) AND c.cancellation_id = $1 AND c.action = 'cancel' \
                AND NOT EXISTS (SELECT 1 FROM timetable_changes u WHERE u.school_id = c.school_id AND u.undoes_id = c.id)",
            &[(&cancellation, Type::UUID)],
        )
        .await?;
    if let Some(r) = rows.first() {
        let mut change = Record::new(restoration, restoration, Action::Undo, Scope::Once, r.try_get(1)?, channel.as_str());
        change.undoes_id = Some(r.try_get(0)?);
        change.notify_families = r.try_get(2)?;
        change.write(req).await?;
    }
    Ok(())
}

fn timetable(e: crate::timetable::Refusal) -> Refusal {
    use crate::timetable::Refusal as T;
    match e {
        T::Db(e) => Refusal::Db(e),
        T::NotFound => Refusal::NotFound,
        T::SessionHasMarks => Refusal::Rule(rules::Refusal::HasMarks),
        _ => Refusal::Rule(rules::Refusal::NotEditable),
    }
}

#[allow(clippy::too_many_arguments)]
async fn record(
    req: &Request<'_>,
    id: Uuid,
    session: Uuid,
    kind: &str,
    reason: Option<&str>,
    text: Option<&str>,
    channel: Channel,
    notify: bool,
    decision: Option<Uuid>,
    lifts: Option<Uuid>,
) -> Result<()> {
    req.tx
        .execute_typed(
            "INSERT INTO session_cancellations (id, school_id, session_id, kind, reason_code, reason_text, actor, channel, \
                                                notify_families, cover_decision_id, lifts_id) \
             VALUES ($1, (SELECT app.current_school_id()), $2, $3, $4, $5, (SELECT app.current_membership_id()), $6, $7, $8, $9)",
            &[
                (&id, Type::UUID),
                (&session, Type::UUID),
                (&kind, Type::TEXT),
                (&reason, Type::TEXT),
                (&text, Type::TEXT),
                (&channel.as_str(), Type::TEXT),
                (&notify, Type::BOOL),
                (&decision, Type::UUID),
                (&lifts, Type::UUID),
            ],
        )
        .await?;
    Ok(())
}

async fn enqueue(req: &Request<'_>, cancellation: Uuid, wait: bool) -> Result<Uuid> {
    let rows = req
        .tx
        .query_typed(
            "INSERT INTO attendance_outbox (id, school_id, kind, dedupe_key, payload, not_before) \
             VALUES (app.uuid_v7(), (SELECT app.current_school_id()), 'session_cancel.notify', 'session_cancel:' || $1::uuid::text, \
                     jsonb_build_object('cancellation_id', $1::uuid::text), CASE WHEN $2 THEN now() + interval '5 minutes' END) RETURNING id",
            &[(&cancellation, Type::UUID), (&wait, Type::BOOL)],
        )
        .await?;
    Ok(rows[0].try_get(0)?)
}

/// The active teacher memberships of the session's regular teacher and of its substitute.
async fn teachers_of(req: &Request<'_>, session: Uuid) -> Result<Vec<Uuid>> {
    let rows = req
        .tx
        .query_typed(
            "SELECT DISTINCT m.id FROM sessions s JOIN schools sc ON sc.id = s.school_id \
               LEFT JOIN app.session_teacher_of_record tor ON tor.school_id = s.school_id AND tor.session_id = s.id \
               JOIN staff st ON st.school_id = s.school_id AND st.id IN (s.teacher_id, tor.staff_id) \
               JOIN memberships m ON m.school_id = st.school_id AND m.person_id = st.person_id AND m.role = 'teacher' \
                AND m.status = 'active' AND daterange(m.starts_on, m.ends_on) @> (now() AT TIME ZONE sc.timezone)::date \
              WHERE s.school_id = (SELECT app.current_school_id()) AND s.id = $1",
            &[(&session, Type::UUID)],
        )
        .await?;
    Ok(rows.iter().map(|r| r.get(0)).collect())
}

pub(crate) async fn direction(req: &Request<'_>) -> Result<Vec<Uuid>> {
    let rows = req
        .tx
        .query_typed(
            "SELECT m.id FROM memberships m JOIN schools sc ON sc.id = m.school_id \
              WHERE m.school_id = (SELECT app.current_school_id()) AND m.status = 'active' AND m.role IN ('director', 'administrator') \
                AND daterange(m.starts_on, m.ends_on) @> (now() AT TIME ZONE sc.timezone)::date",
            &[],
        )
        .await?;
    Ok(rows.iter().map(|r| r.get(0)).collect())
}

async fn tell(req: &Request<'_>, session: Uuid, event: Event, route: &str, to: &[Uuid]) -> Result<Vec<Uuid>> {
    enqueue_staff_alert(req, to, event, StaffAlertTarget { route, id: session })
        .await
        .map_err(|e| Error::Data(format!("038 cancellation alert refused: {e:?}")))
}

/// FR-058: a member of the direction opened the session: its card leaves.
pub async fn mark_seen(req: &Request<'_>, session: Uuid) -> Result<()> {
    if !req.actor.role.is_office() {
        return Ok(());
    }
    req.tx
        .execute_typed(
            "INSERT INTO session_cancellation_seen (school_id, cancellation_id, membership_id) \
             SELECT c.school_id, c.id, (SELECT app.current_membership_id()) FROM session_cancellations c \
              WHERE c.school_id = (SELECT app.current_school_id()) AND c.session_id = $1 AND c.kind = 'cancelled' \
             ON CONFLICT DO NOTHING",
            &[(&session, Type::UUID)],
        )
        .await?;
    Ok(())
}

/// A session its teacher cancelled that the direction has not dealt with (FR-058).
#[derive(Clone, Debug)]
pub struct Unseen {
    pub cancellation_id: Uuid,
    pub session_id: Uuid,
    pub group_label: String,
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
    pub teacher_name: String,
    pub reason: Option<Reason>,
    pub reason_text: Option<String>,
    pub at: DateTime<Utc>,
    pub today: bool,
    pub minutes_to_start: i64,
}

/// A coming session of a weekly slot.
#[derive(Clone, Debug)]
pub struct Coming {
    pub session_id: Uuid,
    pub group_label: String,
    pub date: NaiveDate,
    pub start: NaiveTime,
    pub end: NaiveTime,
}

/// The next dated sessions of a slot of a published timetable that can still be cancelled (FR-051);
/// `None` when the timetable is not published or the slot is not in it.
pub async fn coming_of_slot(req: &Request<'_>, timetable: Uuid, slot: Uuid) -> Result<Option<Vec<Coming>>> {
    let published = req
        .tx
        .query_typed(
            "SELECT ts.slot_key FROM timetable_slots ts JOIN timetables t ON t.school_id = ts.school_id AND t.id = ts.timetable_id \
              WHERE ts.school_id = (SELECT app.current_school_id()) AND t.id = $1 AND ts.id = $2 AND t.status = 'published'",
            &[(&timetable, Type::UUID), (&slot, Type::UUID)],
        )
        .await?;
    let Some(key) = published.first().map(|r| r.get::<_, Uuid>(0)) else {
        return Ok(None);
    };
    let rows = req
        .tx
        .query_typed(
            "SELECT s.id, g.label, s.session_date, s.start_time, s.end_time \
               FROM sessions s JOIN schools sc ON sc.id = s.school_id JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id \
              WHERE s.school_id = (SELECT app.current_school_id()) AND s.slot_key = $1 AND s.status IN ('scheduled', 'changed') \
                AND s.locked_at IS NULL AND (s.session_date + s.end_time) > (now() AT TIME ZONE sc.timezone) \
              ORDER BY s.session_date, s.start_time LIMIT 8",
            &[(&key, Type::UUID)],
        )
        .await?;
    Ok(Some(rows.iter().map(|r| Coming { session_id: r.get(0), group_label: r.get(1), date: r.get(2), start: r.get(3), end: r.get(4) }).collect()))
}

pub async fn unseen(req: &Request<'_>) -> Result<Vec<Unseen>> {
    if !req.actor.role.is_office() {
        return Ok(Vec::new());
    }
    let rows = req
        .tx
        .query_typed(
            "SELECT c.id, s.id, g.label, s.session_date, s.start_time, p.name_ar, p.name_latin, c.reason_code, c.reason_text, c.created_at, \
                    s.session_date = l.at::date, ceil(extract(epoch FROM (s.session_date + s.start_time) - l.at) / 60)::int8, s.end_time \
               FROM session_cancellations c \
               JOIN schools sc ON sc.id = c.school_id \
               CROSS JOIN LATERAL (SELECT now() AT TIME ZONE sc.timezone AS at) l \
               JOIN memberships m ON m.school_id = c.school_id AND m.id = c.actor AND m.role = 'teacher' \
               JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id \
               JOIN sessions s ON s.school_id = c.school_id AND s.id = c.session_id AND s.status = 'cancelled' \
               JOIN groups g ON g.school_id = s.school_id AND g.id = s.group_id \
              WHERE c.school_id = (SELECT app.current_school_id()) AND c.kind = 'cancelled' \
                AND (s.session_date + s.end_time) > l.at \
                AND NOT EXISTS (SELECT FROM session_cancellations n WHERE n.school_id = c.school_id AND n.session_id = c.session_id \
                                   AND (n.created_at, n.id) > (c.created_at, c.id)) \
                AND NOT EXISTS (SELECT FROM session_cancellation_seen e WHERE e.school_id = c.school_id AND e.cancellation_id = c.id) \
                AND NOT EXISTS (SELECT FROM presence_request_groups q WHERE q.school_id = c.school_id AND q.session_id = c.session_id \
                                   AND q.created_at >= c.created_at) \
              ORDER BY s.session_date, s.start_time, s.id LIMIT 50",
            &[],
        )
        .await?;
    rows.iter()
        .map(|r| {
            Ok(Unseen {
                cancellation_id: r.try_get(0)?,
                session_id: r.try_get(1)?,
                group_label: r.try_get(2)?,
                date: r.try_get(3)?,
                start: r.try_get(4)?,
                teacher_name: name_of(r.try_get(5)?, r.try_get(6)?),
                reason: r.try_get::<_, Option<String>>(7)?.as_deref().and_then(Reason::parse),
                reason_text: r.try_get(8)?,
                at: r.try_get(9)?,
                today: r.try_get(10)?,
                minutes_to_start: r.try_get(11)?,
                end: r.try_get(12)?,
            })
        })
        .collect()
}
