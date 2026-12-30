//! School activities (feature 047; data-model.md). Every write runs in the request's transaction,
//! appends an `activity_events` row and audits. Rules are `domain::activities`. After a [`Refusal`]
//! the transaction may be aborted: the caller drops it.

use std::collections::HashSet;

use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use domain::activities::{self as rules, Answer, Channel, Details, State, SupervisorKind, Timing};
use serde_json::{Value, json};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, audit};
use crate::context::Request;
use crate::{Error, Result};

mod change;
mod invite;
mod next;
mod supervise;
pub use change::{cancel, update};
use invite::published;
pub use invite::{FamilyAnswer, Invitation, Sent, answer_as_guardian, invitations, invite, remind};
pub use next::{Group, GroupKind, Steps, create_group, groups, next_steps};
pub use supervise::{Duty, SupervisedPupil, ask, duties, duty, duty_pupils, record_reply, reply};

const ENTITY: &str = "activity";

pub mod actions {
    pub const CREATED: &str = "activity.created";
    pub const UPDATED: &str = "activity.updated";
    pub const PUBLISHED: &str = "activity.published";
    pub const DISCARDED: &str = "activity.discarded";
    pub const ANSWERED: &str = "activity.answer_recorded";
    pub const PRINTED: &str = "activity.printed";
    pub const INVITED: &str = "activity.invited";
    pub const REMINDED: &str = "activity.reminded";
    pub const SUPERVISORS_ASKED: &str = "activity.supervisors_asked";
    pub const SUPERVISOR_REPLIED: &str = "activity.supervisor_replied";
    pub const CANCELLED: &str = "activity.cancelled";
}

#[derive(Debug)]
pub enum Refusal {
    /// Not the direction (FR-001).
    Forbidden,
    NotFound,
    /// Only a draft is published or discarded.
    NotDraft,
    /// Publishing needs at least one pupil.
    NoStudents,
    /// Publishing needs a day that has not gone by.
    DayPassed,
    /// A supervisor who is not a current teacher, staff member or verified guardian (FR-005).
    Supervisor,
    /// No answer can be recorded now (FR-012).
    Closed,
    /// Cancelling needs a short reason (FR-023).
    Reason,
    /// The school has group chat off.
    ChatOff,
    /// The answer must name one of the pupil's recipient guardians.
    Guardian,
    /// The invitation could not be prepared as a 005 item.
    Send,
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

type Outcome<T> = std::result::Result<T, Refusal>;

fn direction(req: &Request<'_>) -> Outcome<()> {
    if req.actor.role.is_office() { Ok(()) } else { Err(Refusal::Forbidden) }
}

/// One activity with the counts of its current round.
#[derive(Clone, Debug)]
pub struct Activity {
    pub id: Uuid,
    pub name: String,
    pub place: String,
    pub day: NaiveDate,
    pub starts: NaiveTime,
    pub ends: NaiveTime,
    pub description: Option<String>,
    pub bring: Option<String>,
    pub consent_required: bool,
    pub reply_by: Option<NaiveDate>,
    pub state: State,
    pub cancel_reason: Option<String>,
    pub invited: i64,
    pub agreed: i64,
    pub declined: i64,
    pub supervisors: i64,
}

impl Activity {
    pub fn unanswered(&self) -> i64 {
        if self.consent_required { self.invited - self.agreed - self.declined } else { 0 }
    }

    pub fn timing(&self) -> Timing {
        Timing {
            state: self.state,
            day: self.day,
            starts: self.starts,
            ends: self.ends,
            consent_required: self.consent_required,
            reply_by: self.reply_by,
        }
    }
}

/// Which of these pupils take part in a published activity overlapping a session (FR-025).
pub(crate) async fn out_on_activity(
    tx: &impl GenericClient,
    day: NaiveDate,
    starts: NaiveTime,
    ends: NaiveTime,
    students: &[Uuid],
) -> Result<HashSet<Uuid>> {
    let rows = tx
        .query_typed(
            "SELECT s.student_id, a.consent_required, \
                    (SELECT x.answer FROM activity_answers x \
                      WHERE x.school_id = a.school_id AND x.activity_id = a.id AND x.student_id = s.student_id AND x.round = a.round \
                      ORDER BY x.at DESC, x.id DESC LIMIT 1) \
               FROM activities a \
               JOIN activity_students s ON s.school_id = a.school_id AND s.activity_id = a.id AND s.removed_at IS NULL \
              WHERE a.school_id = (SELECT app.current_school_id()) AND a.state = 'published' \
                AND a.day = $1 AND a.starts < $3 AND a.ends > $2 AND s.student_id = ANY($4)",
            &[(&day, Type::DATE), (&starts, Type::TIME), (&ends, Type::TIME), (&students, Type::UUID_ARRAY)],
        )
        .await?;
    let mut out = HashSet::new();
    for r in &rows {
        if rules::participant(false, r.try_get(1)?, r.try_get::<_, Option<&str>>(2)?.and_then(Answer::parse)) {
            out.insert(r.try_get(0)?);
        }
    }
    Ok(out)
}

/// Puts one reply in the direction's notification centre (FR-027) and coalesces a 15-minute UTC
/// `activity_reply` push alert (037, 2026-12-30). The same `occurrence` adds nothing.
pub(crate) async fn tell_direction(req: &Request<'_>, activity: Uuid, occurrence: Uuid) -> Result<()> {
    let rows = req
        .tx
        .query_typed(
            "SELECT id FROM memberships WHERE school_id = (SELECT app.current_school_id()) \
                AND role IN ('director', 'administrator') AND id <> app.current_membership_id()",
            &[],
        )
        .await?;
    let direction = rows.iter().map(|r| r.try_get(0)).collect::<std::result::Result<Vec<Uuid>, _>>()?;
    crate::notification_center::project(&req.tx, &direction, crate::notification_center::Kind::ActivityReply, occurrence, &[activity]).await?;
    if !direction.is_empty() {
        let event = domain::notifications::Event::ActivityReply;
        req.tx
            .query_typed(
                "WITH lock AS (
                     SELECT pg_advisory_xact_lock(hashtextextended(app.current_school_id()::text || 'activity_reply', 37084))
                 ), bucket AS (
                     SELECT date_bin(interval '15 minutes', clock_timestamp(), '2000-01-01 UTC'::timestamptz) + interval '15 minutes' AS ready
                     FROM lock
                 ), existing AS (
                     SELECT i.id FROM inbox_alert_intents i, bucket b
                     WHERE i.school_id = app.current_school_id() AND i.feature_kind = 'activity_reply' AND i.feature_ready_at = b.ready
                 ), inserted AS (
                     INSERT INTO inbox_alert_intents (id, school_id, revision, kind, feature_kind, feature_ready_at, event, category, actor_id)
                     SELECT app.uuid_v7(), app.current_school_id(), 1, 'publication', 'activity_reply', b.ready, $2, $3, app.current_membership_id()
                     FROM bucket b WHERE NOT EXISTS (SELECT FROM existing)
                     RETURNING id
                 ), target AS (
                     SELECT id FROM existing UNION ALL SELECT id FROM inserted LIMIT 1
                 )
                 INSERT INTO inbox_feature_sources (school_id, intent_id, source_table, source_id, source_version)
                 SELECT app.current_school_id(), t.id, 'activities', $1, (extract(epoch FROM b.ready)::bigint / 900)::integer
                 FROM target t, bucket b
                 ON CONFLICT DO NOTHING",
                &[
                    (&activity, Type::UUID),
                    (&event.code(), Type::TEXT),
                    (&event.category().code(), Type::TEXT),
                ],
            )
            .await?;
    }
    Ok(())
}

/// The answer that stands: the newest of the current round.
const NEWEST: &str = "ORDER BY x.activity_id, x.student_id, x.at DESC, x.id DESC";

async fn read(tx: &impl GenericClient, id: Option<Uuid>) -> Result<Vec<Activity>> {
    let rows = tx
        .query_typed(
            &format!(
                "WITH latest AS ( \
                    SELECT DISTINCT ON (x.activity_id, x.student_id) x.activity_id, x.student_id, x.answer \
                      FROM activity_answers x JOIN activities a ON a.id = x.activity_id AND a.round = x.round \
                     WHERE $1::uuid IS NULL OR x.activity_id = $1 {NEWEST}) \
                 SELECT a.id, a.name, a.place, a.day, a.starts, a.ends, a.description, a.bring, a.consent_required, \
                        a.reply_by, a.state, count(s.student_id), count(*) FILTER (WHERE l.answer = 'agree'), \
                        count(*) FILTER (WHERE l.answer = 'decline'), \
                        (SELECT count(*) FROM activity_supervisors v WHERE v.activity_id = a.id AND v.removed_at IS NULL), a.cancel_reason \
                   FROM activities a \
                   LEFT JOIN activity_students s ON s.activity_id = a.id AND s.removed_at IS NULL \
                   LEFT JOIN latest l ON l.activity_id = a.id AND l.student_id = s.student_id \
                  WHERE a.state <> 'discarded' AND ($1::uuid IS NULL OR a.id = $1) \
                  GROUP BY a.id ORDER BY a.day DESC, a.starts DESC, a.id DESC LIMIT 500"
            ),
            &[(&id, Type::UUID)],
        )
        .await?;
    // shortcut: the 500 latest by date; page the list when a school holds more.
    rows.iter()
        .rev()
        .map(|r| {
            Ok(Activity {
                id: r.try_get(0)?,
                name: r.try_get(1)?,
                place: r.try_get(2)?,
                day: r.try_get(3)?,
                starts: r.try_get(4)?,
                ends: r.try_get(5)?,
                description: r.try_get(6)?,
                bring: r.try_get(7)?,
                consent_required: r.try_get(8)?,
                reply_by: r.try_get(9)?,
                state: State::parse(r.try_get(10)?).unwrap_or(State::Discarded),
                invited: r.try_get(11)?,
                agreed: r.try_get(12)?,
                declined: r.try_get(13)?,
                supervisors: r.try_get(14)?,
                cancel_reason: r.try_get(15)?,
            })
        })
        .collect()
}

/// Every activity that is not discarded, by day. The caller files them with `rules::view`.
pub async fn list(req: &Request<'_>) -> Outcome<Vec<Activity>> {
    direction(req)?;
    Ok(read(&req.tx, None).await?)
}

pub async fn get(req: &Request<'_>, id: Uuid) -> Outcome<Activity> {
    direction(req)?;
    read(&req.tx, Some(id)).await?.pop().ok_or(Refusal::NotFound)
}

/// The school's wall clock now.
pub async fn now(req: &Request<'_>) -> Result<NaiveDateTime> {
    let rows = req.tx.query_typed("SELECT now() AT TIME ZONE $1", &[(&req.actor.school.timezone, Type::TEXT)]).await?;
    Ok(rows[0].try_get(0)?)
}

/// What the form chose: whole groups and single pupils (FR-004), and the supervisors' persons.
#[derive(Clone, Debug, Default)]
pub struct People {
    pub group_ids: Vec<Uuid>,
    pub student_ids: Vec<Uuid>,
    pub supervisor_ids: Vec<Uuid>,
}

/// The pupils behind a choice, each once: enrolled today, in a chosen group or chosen alone.
async fn expand(req: &Request<'_>, people: &People) -> Result<Vec<Uuid>> {
    let rows = req
        .tx
        .query_typed(
            "SELECT s.id FROM students s WHERE s.status = 'enrolled' AND (s.id = ANY($1) OR EXISTS ( \
                SELECT FROM group_enrolments e JOIN groups g ON g.school_id = e.school_id AND g.id = e.group_id \
                 WHERE e.school_id = s.school_id AND e.student_id = s.id AND e.group_id = ANY($2) \
                   AND g.archived_at IS NULL AND daterange(e.starts_on, e.ends_on) @> $3))",
            &[(&people.student_ids, Type::UUID_ARRAY), (&people.group_ids, Type::UUID_ARRAY), (&req.actor.school.today, Type::DATE)],
        )
        .await?;
    rows.iter().map(|r| Ok(r.try_get(0)?)).collect()
}

/// Brings the pupil and supervisor rows of a draft in line with a choice. Nothing is deleted.
async fn set_people(req: &Request<'_>, id: Uuid, people: &People) -> Outcome<(usize, usize)> {
    let school = req.actor.school_id;
    let me = req.actor.membership_id;
    let pupils = expand(req, people).await?;
    req.tx
        .query_typed(
            "INSERT INTO activity_students (school_id, activity_id, student_id, added_by) \
             SELECT $1, $2, s, $3 FROM unnest($4::uuid[]) AS s \
             ON CONFLICT (activity_id, student_id) DO UPDATE \
                SET removed_at = NULL, removed_by = NULL, added_at = now(), added_by = excluded.added_by \
              WHERE activity_students.removed_at IS NOT NULL",
            &[(&school, Type::UUID), (&id, Type::UUID), (&me, Type::UUID), (&pupils, Type::UUID_ARRAY)],
        )
        .await?;
    req.tx
        .query_typed(
            "UPDATE activity_students SET removed_at = now(), removed_by = $2 \
              WHERE activity_id = $1 AND removed_at IS NULL AND student_id <> ALL($3)",
            &[(&id, Type::UUID), (&me, Type::UUID), (&pupils, Type::UUID_ARRAY)],
        )
        .await?;

    // The kind is the server's: a guardian cannot be filed as staff and so read notes.
    let pool = candidates(req).await?;
    let mut ids = Vec::new();
    let mut kinds = Vec::new();
    for person in &people.supervisor_ids {
        if ids.contains(person) {
            continue;
        }
        let found = pool.iter().find(|c| c.person_id == *person).ok_or(Refusal::Supervisor)?;
        ids.push(*person);
        kinds.push(found.kind.as_str().to_string());
    }
    req.tx
        .query_typed(
            "UPDATE activity_supervisors SET removed_at = now(), removed_by = $2 \
              WHERE activity_id = $1 AND removed_at IS NULL AND person_id <> ALL($3)",
            &[(&id, Type::UUID), (&me, Type::UUID), (&ids, Type::UUID_ARRAY)],
        )
        .await?;
    req.tx
        .query_typed(
            "INSERT INTO activity_supervisors (school_id, activity_id, person_id, kind, added_by) \
             SELECT $1, $2, n.person, n.kind, $3 FROM unnest($4::uuid[], $5::text[]) AS n(person, kind) \
             ON CONFLICT (school_id, activity_id, person_id) WHERE removed_at IS NULL DO NOTHING",
            &[(&school, Type::UUID), (&id, Type::UUID), (&me, Type::UUID), (&ids, Type::UUID_ARRAY), (&kinds, Type::TEXT_ARRAY)],
        )
        .await?;
    Ok((pupils.len(), ids.len()))
}

async fn record(req: &Request<'_>, id: Uuid, kind: &str, action: &str, data: Value) -> Result<()> {
    req.tx
        .query_typed(
            "INSERT INTO activity_events (school_id, activity_id, kind, actor_id, data) VALUES ($1, $2, $3, $4, $5)",
            &[
                (&req.actor.school_id, Type::UUID),
                (&id, Type::UUID),
                (&kind, Type::TEXT),
                (&req.actor.membership_id, Type::UUID),
                (&data, Type::JSONB),
            ],
        )
        .await?;
    audit(&req.tx, req, req.request_id, &AuditEvent::new(action, ENTITY, id)).await?;
    Ok(())
}

/// The state of an activity, its row locked.
async fn locked(req: &Request<'_>, id: Uuid) -> Outcome<State> {
    let rows = req.tx.query_typed("SELECT state FROM activities WHERE id = $1 FOR UPDATE", &[(&id, Type::UUID)]).await?;
    let row = rows.first().ok_or(Refusal::NotFound)?;
    match State::parse(row.try_get(0)?) {
        Some(State::Discarded) | None => Err(Refusal::NotFound),
        Some(state) => Ok(state),
    }
}

/// Saves a new draft under the form's `id`. A second save with the same id writes nothing.
pub async fn create(req: &Request<'_>, id: Uuid, d: &Details, people: &People) -> Outcome<()> {
    direction(req)?;
    let made = req
        .tx
        .query_typed(
            "INSERT INTO activities (id, school_id, name, place, day, starts, ends, description, bring, consent_required, reply_by, created_by) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12) ON CONFLICT (id) DO NOTHING RETURNING id",
            &[
                (&id, Type::UUID),
                (&req.actor.school_id, Type::UUID),
                (&d.name, Type::TEXT),
                (&d.place, Type::TEXT),
                (&d.day, Type::DATE),
                (&d.starts, Type::TIME),
                (&d.ends, Type::TIME),
                (&d.description, Type::TEXT),
                (&d.bring, Type::TEXT),
                (&d.consent_required, Type::BOOL),
                (&d.reply_by, Type::DATE),
                (&req.actor.membership_id, Type::UUID),
            ],
        )
        .await?;
    if made.is_empty() {
        return Ok(());
    }
    let (pupils, supervisors) = set_people(req, id, people).await?;
    record(req, id, "created", actions::CREATED, json!({ "students": pupils, "supervisors": supervisors })).await?;
    Ok(())
}

/// Publishes a draft. Nothing is sent (FR-019). Publishing again does nothing.
pub async fn publish(req: &Request<'_>, id: Uuid) -> Outcome<()> {
    direction(req)?;
    match locked(req, id).await? {
        State::Published => return Ok(()),
        State::Draft => {}
        _ => return Err(Refusal::NotDraft),
    }
    let found = get(req, id).await?;
    if found.invited == 0 {
        return Err(Refusal::NoStudents);
    }
    if found.day < req.actor.school.today {
        return Err(Refusal::DayPassed);
    }
    req.tx
        .query_typed("UPDATE activities SET state = 'published', published_at = now() WHERE id = $1", &[(&id, Type::UUID)])
        .await?;
    record(req, id, "published", actions::PUBLISHED, json!({})).await?;
    Ok(())
}

/// Hides a draft from every list; its history stays (FR-003).
pub async fn discard(req: &Request<'_>, id: Uuid) -> Outcome<()> {
    direction(req)?;
    if locked(req, id).await? != State::Draft {
        return Err(Refusal::NotDraft);
    }
    req.tx.query_typed("UPDATE activities SET state = 'discarded' WHERE id = $1", &[(&id, Type::UUID)]).await?;
    record(req, id, "discarded", actions::DISCARDED, json!({})).await?;
    Ok(())
}

/// A recipient guardian of a pupil (FR-008): a current verified link.
#[derive(Clone, Debug)]
pub struct Guardian {
    pub id: Uuid,
    pub name: String,
    pub relationship: String,
    /// Only when asked for by a holder of the contact permission.
    pub phone: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Pupil {
    pub student_id: Uuid,
    pub name: String,
    /// Direction only: a supervisor never gets it (FR-018).
    pub born: NaiveDate,
    pub groups: String,
    /// 18 or over on the activity day: no guardian is asked.
    pub adult: bool,
    pub answer: Option<Answer>,
    /// Health information is possible here: show it to note readers only (FR-014).
    pub note: Option<String>,
    pub answered_by: Option<String>,
    pub channel: Option<Channel>,
    pub answered_at: Option<DateTime<Utc>>,
    pub guardians: Vec<Guardian>,
    /// An invitation is with the family for the current round.
    pub invited: bool,
}

impl Pupil {
    /// Still to be invited: a minor with someone to reach (research R10).
    pub fn invitable(&self) -> bool {
        !self.invited && !self.adult && !self.guardians.is_empty()
    }

    /// Flagged for the office, which records the answer.
    pub fn no_guardian(&self) -> bool {
        !self.adult && self.guardians.is_empty()
    }
}

/// The pupils of an activity by name. `phones` needs the contact permission, checked here too.
pub async fn pupils(req: &Request<'_>, id: Uuid, phones: bool) -> Outcome<Vec<Pupil>> {
    direction(req)?;
    let phones = phones && req.actor.permissions.contains(&domain::Permission::ContactVisibility);
    let today = req.actor.school.today;
    let rows = req
        .tx
        .query_typed(
            "SELECT st.id, coalesce(p.name_ar, p.name_latin), st.date_of_birth, a.day, \
                    coalesce((SELECT string_agg(g.label, '، ' ORDER BY g.label) FROM group_enrolments e \
                              JOIN groups g ON g.school_id = e.school_id AND g.id = e.group_id \
                              WHERE e.student_id = st.id AND daterange(e.starts_on, e.ends_on) @> $2), ''), \
                    l.answer, l.note, l.channel, l.at, coalesce(gp.name_ar, gp.name_latin), s.notice_id IS NOT NULL \
               FROM activity_students s \
               JOIN activities a ON a.id = s.activity_id \
               JOIN students st ON st.school_id = s.school_id AND st.id = s.student_id \
               JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id \
               LEFT JOIN LATERAL (SELECT x.answer, x.note, x.channel, x.at, x.guardian_id FROM activity_answers x \
                    WHERE x.activity_id = s.activity_id AND x.student_id = s.student_id AND x.round = a.round \
                    ORDER BY x.at DESC, x.id DESC LIMIT 1) l ON true \
               LEFT JOIN guardians gu ON gu.school_id = s.school_id AND gu.id = l.guardian_id \
               LEFT JOIN persons gp ON gp.school_id = gu.school_id AND gp.id = gu.person_id \
              WHERE s.activity_id = $1 AND s.removed_at IS NULL \
              ORDER BY 2, st.id",
            &[(&id, Type::UUID), (&today, Type::DATE)],
        )
        .await?;
    let mut pupils = rows
        .iter()
        .map(|r| {
            let born: NaiveDate = r.try_get(2)?;
            Ok(Pupil {
                student_id: r.try_get(0)?,
                name: r.try_get(1)?,
                born,
                adult: domain::students::age_on(born, r.try_get(3)?) >= 18,
                groups: r.try_get(4)?,
                answer: r.try_get::<_, Option<&str>>(5)?.and_then(Answer::parse),
                note: r.try_get(6)?,
                channel: r.try_get::<_, Option<&str>>(7)?.and_then(Channel::parse),
                answered_at: r.try_get(8)?,
                answered_by: r.try_get(9)?,
                invited: r.try_get(10)?,
                guardians: Vec::new(),
            })
        })
        .collect::<Result<Vec<_>>>()?;

    let rows = req
        .tx
        .query_typed(
            "SELECT l.student_id, g.id, coalesce(p.name_ar, p.name_latin), l.relationship::text, \
                    CASE WHEN $3 THEN (SELECT n.number_e164 FROM contact_numbers n \
                        WHERE n.school_id = g.school_id AND n.person_id = g.person_id AND n.starts_on <= $2 \
                          AND (n.ends_on IS NULL OR $2 < n.ends_on) \
                        ORDER BY n.verified_at IS NULL, n.starts_on DESC, n.id LIMIT 1) END \
               FROM activity_students s \
               JOIN guardian_links l ON l.school_id = s.school_id AND l.student_id = s.student_id \
                    AND l.verified_at IS NOT NULL AND daterange(l.starts_on, l.ends_on) @> $2 \
               JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
               JOIN persons p ON p.school_id = g.school_id AND p.id = g.person_id AND p.archived_at IS NULL \
              WHERE s.activity_id = $1 AND s.removed_at IS NULL \
              ORDER BY l.student_id, l.priority, g.id",
            &[(&id, Type::UUID), (&today, Type::DATE), (&phones, Type::BOOL)],
        )
        .await?;
    let mut by_pupil: std::collections::HashMap<Uuid, Vec<Guardian>> = std::collections::HashMap::new();
    for r in &rows {
        by_pupil.entry(r.try_get(0)?).or_default().push(Guardian {
            id: r.try_get(1)?,
            name: r.try_get(2)?,
            relationship: r.try_get(3)?,
            phone: r.try_get(4)?,
        });
    }
    for pupil in &mut pupils {
        pupil.guardians = by_pupil.remove(&pupil.student_id).unwrap_or_default();
    }
    Ok(pupils)
}

/// Someone who may supervise (FR-005), filed once under the first of teacher, staff, guardian.
#[derive(Clone, Debug)]
pub struct Candidate {
    pub person_id: Uuid,
    pub name: String,
    pub kind: SupervisorKind,
}

pub async fn candidates(req: &Request<'_>) -> Outcome<Vec<Candidate>> {
    direction(req)?;
    let rows = req
        .tx
        .query_typed(
            "WITH staff_now AS (SELECT id, person_id FROM staff WHERE daterange(starts_on, ends_on) @> $1), \
             member_now AS (SELECT person_id, role::text AS role FROM memberships \
                  WHERE status <> 'ended' AND daterange(starts_on, ends_on) @> $1), \
             pool AS ( \
                SELECT person_id, 1 AS rank FROM member_now WHERE role = 'teacher' \
                UNION ALL SELECT s.person_id, 1 FROM staff_now s JOIN teaching_assignments t ON t.staff_id = s.id \
                     AND daterange(t.starts_on, t.ends_on) @> $1 \
                UNION ALL SELECT person_id, 2 FROM staff_now \
                UNION ALL SELECT person_id, 2 FROM member_now WHERE role IN ('director', 'administrator', 'finance_officer') \
                UNION ALL SELECT g.person_id, 3 FROM guardians g JOIN guardian_links l ON l.guardian_id = g.id \
                     AND l.verified_at IS NOT NULL AND daterange(l.starts_on, l.ends_on) @> $1) \
             SELECT p.id, coalesce(p.name_ar, p.name_latin), min(pool.rank) \
               FROM pool JOIN persons p ON p.id = pool.person_id AND p.archived_at IS NULL \
              GROUP BY p.id ORDER BY 3, 2, p.id",
            &[(&req.actor.school.today, Type::DATE)],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| {
            Ok(Candidate {
                person_id: r.try_get(0)?,
                name: r.try_get(1)?,
                kind: match r.try_get::<_, i32>(2)? {
                    1 => SupervisorKind::Teacher,
                    2 => SupervisorKind::Staff,
                    _ => SupervisorKind::Guardian,
                },
            })
        })
        .collect::<Result<_>>()?)
}

#[derive(Clone, Debug)]
pub struct Class {
    pub id: Uuid,
    pub label: String,
    pub students: i64,
}

#[derive(Clone, Debug)]
pub struct Child {
    pub id: Uuid,
    pub name: String,
    pub groups: String,
}

/// What the form offers to choose from (FR-004, FR-005).
#[derive(Clone, Debug)]
pub struct Choices {
    pub groups: Vec<Class>,
    pub students: Vec<Child>,
    pub supervisors: Vec<Candidate>,
}

pub async fn choices(req: &Request<'_>) -> Outcome<Choices> {
    direction(req)?;
    let today = req.actor.school.today;
    let groups = req
        .tx
        .query_typed(
            "SELECT g.id, g.label, count(s.id) FROM groups g \
               LEFT JOIN group_enrolments e ON e.school_id = g.school_id AND e.group_id = g.id AND daterange(e.starts_on, e.ends_on) @> $1 \
               LEFT JOIN students s ON s.school_id = e.school_id AND s.id = e.student_id AND s.status = 'enrolled' \
              WHERE g.archived_at IS NULL GROUP BY g.id, g.label ORDER BY g.label, g.id",
            &[(&today, Type::DATE)],
        )
        .await?;
    let students = req
        .tx
        .query_typed(
            "SELECT s.id, coalesce(p.name_ar, p.name_latin), \
                    coalesce((SELECT string_agg(g.label, '، ' ORDER BY g.label) FROM group_enrolments e \
                              JOIN groups g ON g.school_id = e.school_id AND g.id = e.group_id \
                              WHERE e.student_id = s.id AND daterange(e.starts_on, e.ends_on) @> $1), '') \
               FROM students s JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id \
              WHERE s.status = 'enrolled' ORDER BY 2, s.id",
            &[(&today, Type::DATE)],
        )
        .await?;
    Ok(Choices {
        groups: groups
            .iter()
            .map(|r| Ok(Class { id: r.try_get(0)?, label: r.try_get(1)?, students: r.try_get(2)? }))
            .collect::<Result<_>>()?,
        students: students
            .iter()
            .map(|r| Ok(Child { id: r.try_get(0)?, name: r.try_get(1)?, groups: r.try_get(2)? }))
            .collect::<Result<_>>()?,
        supervisors: candidates(req).await?,
    })
}

/// A session of a teacher or staff member that overlaps the activity (FR-006). Read only.
#[derive(Clone, Debug)]
pub struct Clash {
    pub person_id: Uuid,
    pub session_id: Uuid,
    pub group: String,
    pub starts: NaiveTime,
    pub ends: NaiveTime,
}

pub async fn clashes(req: &Request<'_>, day: NaiveDate, starts: NaiveTime, ends: NaiveTime) -> Outcome<Vec<Clash>> {
    direction(req)?;
    let rows = req
        .tx
        .query_typed(
            "SELECT st.person_id, x.id, g.label, x.start_time, x.end_time FROM sessions x \
               JOIN staff st ON st.school_id = x.school_id AND st.id = x.teacher_id \
               JOIN groups g ON g.school_id = x.school_id AND g.id = x.group_id \
              WHERE x.session_date = $1 AND x.status IN ('scheduled', 'changed', 'taught') \
                AND x.start_time < $3 AND x.end_time > $2 \
              ORDER BY x.start_time, x.id",
            &[(&day, Type::DATE), (&starts, Type::TIME), (&ends, Type::TIME)],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| {
            Ok(Clash { person_id: r.try_get(0)?, session_id: r.try_get(1)?, group: r.try_get(2)?, starts: r.try_get(3)?, ends: r.try_get(4)? })
        })
        .collect::<Result<_>>()?)
}

#[derive(Clone, Debug)]
pub struct Supervisor {
    pub id: Uuid,
    pub person_id: Uuid,
    pub name: String,
    pub kind: SupervisorKind,
    /// The reply of the current round.
    pub accepted: Option<bool>,
    pub asked: bool,
}

pub async fn supervisors(req: &Request<'_>, id: Uuid) -> Outcome<Vec<Supervisor>> {
    direction(req)?;
    let rows = req
        .tx
        .query_typed(
            "SELECT v.id, v.person_id, coalesce(p.name_ar, p.name_latin), v.kind, \
                    (SELECT r.accepted FROM activity_supervisor_replies r WHERE r.supervisor_id = v.id AND r.round = a.round \
                      ORDER BY r.at DESC, r.id DESC LIMIT 1), v.asked_at IS NOT NULL \
               FROM activity_supervisors v JOIN activities a ON a.id = v.activity_id \
               JOIN persons p ON p.school_id = v.school_id AND p.id = v.person_id \
              WHERE v.activity_id = $1 AND v.removed_at IS NULL \
              ORDER BY array_position(ARRAY['teacher', 'staff', 'guardian'], v.kind), 3, v.id",
            &[(&id, Type::UUID)],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| {
            Ok(Supervisor {
                id: r.try_get(0)?,
                person_id: r.try_get(1)?,
                name: r.try_get(2)?,
                kind: SupervisorKind::parse(r.try_get(3)?).unwrap_or(SupervisorKind::Guardian),
                accepted: r.try_get(4)?,
                asked: r.try_get(5)?,
            })
        })
        .collect::<Result<_>>()?)
}

/// An answer the direction records for a family (FR-012).
#[derive(Clone, Debug)]
pub struct NewAnswer {
    /// The caller's id: a repeated submit writes nothing.
    pub id: Uuid,
    pub student_id: Uuid,
    pub answer: Answer,
    pub note: Option<String>,
    /// `None` only for an adult pupil or one with no recipient guardian.
    pub guardian_id: Option<Uuid>,
    pub channel: Channel,
}

pub async fn record_answer(req: &Request<'_>, activity: Uuid, new: &NewAnswer) -> Outcome<()> {
    direction(req)?;
    locked(req, activity).await?;
    let found = get(req, activity).await?;
    if !rules::office_can_record(req.actor.role, &found.timing(), now(req).await?) {
        return Err(Refusal::Closed);
    }
    let pupil = pupils(req, activity, false).await?.into_iter().find(|p| p.student_id == new.student_id).ok_or(Refusal::NotFound)?;
    let named = match new.guardian_id {
        Some(g) => !pupil.adult && pupil.guardians.iter().any(|x| x.id == g),
        None => pupil.adult || pupil.guardians.is_empty(),
    };
    if !named {
        return Err(Refusal::Guardian);
    }
    let made = req
        .tx
        .query_typed(
            "INSERT INTO activity_answers (id, school_id, activity_id, student_id, round, answer, note, guardian_id, recorded_by, channel) \
             SELECT $1, $2, a.id, $4, a.round, $5, $6, $7, $8, $9 FROM activities a WHERE a.id = $3 \
             ON CONFLICT (id) DO NOTHING RETURNING id",
            &[
                (&new.id, Type::UUID),
                (&req.actor.school_id, Type::UUID),
                (&activity, Type::UUID),
                (&new.student_id, Type::UUID),
                (&new.answer.as_str(), Type::TEXT),
                (&new.note, Type::TEXT),
                (&new.guardian_id, Type::UUID),
                (&req.actor.membership_id, Type::UUID),
                (&new.channel.as_str(), Type::TEXT),
            ],
        )
        .await?;
    if !made.is_empty() {
        // Never the note in the trail.
        audit(&req.tx, req, req.request_id, &AuditEvent::new(actions::ANSWERED, ENTITY, activity)
            .change("student", Value::Null, json!(new.student_id))
            .change("answer", Value::Null, json!(new.answer.as_str())))
        .await?;
    }
    Ok(())
}

/// Keeps who printed the list and whether numbers were on it.
pub async fn printed(req: &Request<'_>, id: Uuid, phones: bool) -> Outcome<()> {
    direction(req)?;
    record(req, id, "printed", actions::PRINTED, json!({ "phones": phones })).await?;
    Ok(())
}
