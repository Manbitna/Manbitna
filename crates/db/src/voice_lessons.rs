//! School-scoped voice lessons (052).

use chrono::{DateTime, NaiveDate, Utc};
use domain::Role;
use serde_json::json;
use tokio_postgres::{GenericClient, Row, types::Type};
use uuid::Uuid;

use crate::audit::{AuditEvent, audit};
use crate::context::{Job, Request};

pub mod media;

pub type Outcome<T> = Result<T, Refusal>;

#[derive(Debug)]
pub enum Refusal {
    Db(crate::Error),
    Unavailable,
    Forbidden,
    NotFound,
    Stale,
    Conflict,
    InvalidSelection,
    TakeoverRequired(i64),
    RateLimited(u32),
}

impl From<crate::Error> for Refusal {
    fn from(error: crate::Error) -> Self {
        Self::Db(error)
    }
}

impl From<tokio_postgres::Error> for Refusal {
    fn from(error: tokio_postgres::Error) -> Self {
        Self::Db(error.into())
    }
}

#[derive(Clone, Debug)]
pub struct Pupil {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug)]
pub struct Audience {
    pub session_id: Uuid,
    pub group_id: Uuid,
    pub group: String,
    pub revision: String,
    pub pupils: Vec<Pupil>,
    pub subject: String,
    pub ends_at: DateTime<Utc>,
}

#[derive(Debug)]
pub struct Started {
    pub id: Uuid,
    pub created: bool,
}

#[derive(Debug)]
pub struct Card {
    pub id: Uuid,
    pub session_id: Uuid,
    pub group_id: Uuid,
    pub group: String,
    pub subject: String,
    pub teacher: String,
    pub pupil: Option<Pupil>,
    pub deadline: DateTime<Utc>,
    pub starts: Option<chrono::NaiveTime>,
    pub ends: Option<chrono::NaiveTime>,
    pub room: Option<String>,
    /// The teacher membership that hosts it, which its release follows (055).
    pub host_membership: Uuid,
}

#[derive(Debug)]
pub struct Seat {
    pub pupil: Pupil,
    pub joined: bool,
    pub hand: bool,
    pub offered: bool,
    pub speaking: bool,
}

#[derive(Debug)]
pub struct Room {
    pub card: Card,
    pub host: bool,
    pub ended: bool,
    /// Another device holds this seat.
    pub occupied: bool,
    pub preparing: bool,
    pub realtime: bool,
    pub joined: bool,
    pub generation: i64,
    pub hand: bool,
    pub offered: bool,
    pub speaking: bool,
    pub active_sound: bool,
    pub host_muted: bool,
    /// Another pupil is speaking. Pupils never learn who.
    pub other_speaking: bool,
    pub pupils: Vec<Seat>,
}

#[derive(Clone, Copy, Debug)]
pub enum Action {
    Join,
    Takeover(i64),
    Raise,
    Lower,
    Offer(Uuid),
    Accept,
    Decline,
    Mute,
    ToggleHostMute,
    EndTurn(Uuid),
    Remove(Uuid),
    Leave,
    End,
}

#[derive(Debug)]
pub struct Recipient {
    pub membership_id: Uuid,
    pub role: Role,
    pub pupil: Pupil,
    pub group: String,
    pub teacher: String,
}

struct Roster {
    audience: Audience,
    programme: Uuid,
    session_revision: String,
    enrolments: Vec<Uuid>,
}

async fn clock(tx: &impl GenericClient) -> Outcome<DateTime<Utc>> {
    Ok(tx
        .query_typed_one("SELECT clock_timestamp()", &[])
        .await?
        .try_get(0)?)
}

pub async fn enabled(req: &Request<'_>) -> crate::Result<bool> {
    Ok(req
        .tx
        .query_typed_opt(
            "SELECT enabled FROM voice_policies WHERE school_id = (SELECT app.current_school_id())",
            &[],
        )
        .await?
        .map(|row| row.get(0))
        .unwrap_or(false))
}

pub async fn set_enabled(req: &Request<'_>, enable: bool) -> Outcome<()> {
    if req.actor.role != Role::Director {
        return Err(Refusal::Forbidden);
    }
    let changed = req.tx.query_typed(
        "INSERT INTO voice_policies (school_id, enabled) VALUES ((SELECT app.current_school_id()), $1)
         ON CONFLICT (school_id) DO UPDATE SET enabled = EXCLUDED.enabled, revision = voice_policies.revision + 1
         WHERE voice_policies.enabled <> EXCLUDED.enabled RETURNING school_id",
        &[(&enable, Type::BOOL)],
    ).await?;
    if changed.is_empty() {
        return Ok(());
    }
    if !enable {
        req.tx
            .query_typed(
                "UPDATE voice_lessons SET closed_at = clock_timestamp(), close_reason = 'opted_out'
             WHERE school_id = (SELECT app.current_school_id()) AND closed_at IS NULL",
                &[],
            )
            .await?;
    }
    audit(
        &req.tx,
        req,
        req.request_id,
        &AuditEvent::new("voice.policy_changed", "school", req.actor.school_id)
            .reason(if enable { "enabled" } else { "disabled" })
            .change("enabled", json!(!enable), json!(enable)),
    )
    .await?;
    Ok(())
}

/// A timetable session's fingerprint: moving it ends the audio that belongs to it.
macro_rules! session_revision {
    () => {
        "md5(concat_ws('|', s.session_date, s.start_time, s.end_time))"
    };
}

/// The session as its teacher of record (or publishing substitute) sees it while it is running.
const TEACHING_SESSION: &str = concat!(
    "SELECT s.school_id, s.id, s.group_id, tr.staff_id,
            (s.session_date + s.end_time) AT TIME ZONE $3::text AS ends_at, ",
    session_revision!(),
    " AS session_revision
     FROM sessions s
     JOIN app.session_teacher_of_record tr ON (tr.school_id, tr.session_id) = (s.school_id, s.id)
     JOIN staff st ON (st.school_id, st.id) = (tr.school_id, tr.staff_id)
     WHERE s.school_id = (SELECT app.current_school_id()) AND st.person_id = $1 AND s.id = $4
       AND st.starts_on <= $2 AND (st.ends_on IS NULL OR $2 < st.ends_on)
       AND s.session_date = $2 AND s.status IN ('scheduled', 'changed', 'taught')
       AND statement_timestamp() >= (s.session_date + s.start_time) AT TIME ZONE $3::text
       AND statement_timestamp() < (s.session_date + s.end_time) AT TIME ZONE $3::text"
);

/// What the session offers its teacher right now. `None` when audio cannot be used for it.
pub struct SessionAudio {
    /// The open broadcast to return to.
    pub open: Option<Uuid>,
    /// An earlier broadcast ended, so starting again is a restart.
    pub restart: bool,
}

pub async fn session_audio(req: &Request<'_>, session_id: Uuid) -> Outcome<Option<SessionAudio>> {
    if req.actor.role != Role::Teacher || !enabled(req).await? {
        return Ok(None);
    }
    let sql = format!(
        "WITH scope AS ({TEACHING_SESSION})
         SELECT (SELECT v.id FROM voice_lessons v WHERE v.school_id = scope.school_id AND v.session_id = scope.id
                  AND v.closed_at IS NULL AND v.deadline > statement_timestamp()) AS open,
                EXISTS (SELECT 1 FROM voice_lessons v WHERE v.school_id = scope.school_id
                         AND v.session_id = scope.id) AS earlier
         FROM scope"
    );
    let rows = req
        .tx
        .query_typed(
            &sql,
            &[
                (&req.actor.person_id, Type::UUID),
                (&req.actor.school.today, Type::DATE),
                (&req.actor.school.timezone, Type::TEXT),
                (&session_id, Type::UUID),
            ],
        )
        .await?;
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    let open: Option<Uuid> = row.try_get("open")?;
    Ok(Some(SessionAudio {
        restart: open.is_none() && row.try_get("earlier")?,
        open,
    }))
}

async fn roster(req: &Request<'_>, session_id: Uuid) -> Outcome<Roster> {
    if req.actor.role != Role::Teacher {
        return Err(Refusal::Forbidden);
    }
    let sql = format!(
        "WITH scope AS ({TEACHING_SESSION}), roster AS (
           SELECT s.id, e.id AS enrolment_id, coalesce(nullif(btrim(p.name_ar), ''), p.name_latin, '') AS name
           FROM scope a
           JOIN group_enrolments e ON (e.school_id, e.group_id) = (a.school_id, a.group_id)
           JOIN students s ON (s.school_id, s.id) = (e.school_id, e.student_id)
           JOIN persons p ON (p.school_id, p.id) = (s.school_id, s.person_id)
           WHERE s.status = 'enrolled' AND e.starts_on <= $2 AND (e.ends_on IS NULL OR $2 < e.ends_on)
         )
         SELECT g.id AS group_id, g.label, g.programme_id, pr.name AS subject, scope.ends_at, scope.session_revision,
                md5(concat_ws('|', policy.revision, scope.staff_id, scope.session_revision,
                       (SELECT concat(v.id, v.closed_at IS NULL) FROM voice_lessons v
                         WHERE v.school_id = scope.school_id AND v.session_id = scope.id
                         ORDER BY v.created_at DESC, v.id DESC LIMIT 1),
                       (SELECT string_agg(enrolment_id::text, ',' ORDER BY enrolment_id) FROM roster))) AS revision,
                r.id, r.enrolment_id, r.name
         FROM scope JOIN groups g ON (g.school_id, g.id) = (scope.school_id, scope.group_id)
         JOIN programmes pr ON (pr.school_id, pr.id) = (g.school_id, g.programme_id)
         JOIN voice_policies policy ON policy.school_id = g.school_id AND policy.enabled
         LEFT JOIN roster r ON true WHERE g.archived_at IS NULL
         ORDER BY r.name, r.id"
    );
    let rows = req
        .tx
        .query_typed(
            &sql,
            &[
                (&req.actor.person_id, Type::UUID),
                (&req.actor.school.today, Type::DATE),
                (&req.actor.school.timezone, Type::TEXT),
                (&session_id, Type::UUID),
            ],
        )
        .await?;
    let head = rows.first().ok_or(Refusal::NotFound)?;
    let mut pupils = Vec::new();
    let mut enrolments = Vec::new();
    for row in &rows {
        if let Some(id) = row.try_get("id")? {
            pupils.push(Pupil {
                id,
                name: row.try_get("name")?,
            });
            enrolments.push(row.try_get("enrolment_id")?);
        }
    }
    Ok(Roster {
        audience: Audience {
            session_id,
            group_id: head.try_get("group_id")?,
            group: head.try_get("label")?,
            revision: head.try_get("revision")?,
            subject: head.try_get("subject")?,
            ends_at: head.try_get("ends_at")?,
            pupils,
        },
        programme: head.try_get("programme_id")?,
        session_revision: head.try_get("session_revision")?,
        enrolments,
    })
}

/// The school's live lessons with the teacher membership that hosts each, for the release sweep. An
/// expired lesson can stay unstamped until its group starts again, so `closed_at` alone is not enough.
pub async fn open_hosts(job: &Job<'_>) -> Outcome<Vec<(Uuid, Uuid)>> {
    let sql = format!(
        "SELECT l.id, l.host_membership_id {ROOM_BASE}
         WHERE l.school_id = app.current_school_id() AND l.closed_at IS NULL AND NOT ({CLOSED})"
    );
    job.tx
        .query_typed(&sql, &[])
        .await?
        .iter()
        .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
        .collect()
}

/// Closes a lesson whose release was switched off (055 FR-007). Its provider room is closed by the sweep.
pub async fn withdraw(job: &Job<'_>, id: Uuid) -> Outcome<()> {
    let changed = job
        .tx
        .query_typed(
            "UPDATE voice_lessons SET closed_at = statement_timestamp(), close_reason = 'withdrawn'
             WHERE school_id = app.current_school_id() AND id = $1 AND closed_at IS NULL RETURNING id",
            &[(&id, Type::UUID)],
        )
        .await?;
    if !changed.is_empty() {
        audit(
            &job.tx,
            job,
            job.request_id,
            &AuditEvent::new("voice.lesson_ended", "voice_lesson", id).reason("withdrawn"),
        )
        .await?;
    }
    Ok(())
}

pub async fn audience(req: &Request<'_>, session_id: Uuid) -> Outcome<Audience> {
    Ok(roster(req, session_id).await?.audience)
}

// The host keeps authority while they teach that session, unchanged, inside its hours.
// Each read uses the current school date and clock.
pub(crate) const HOST_CURRENT: &str = concat!(
    "
    EXISTS (SELECT 1 FROM memberships hm
             WHERE (hm.school_id, hm.id) = (l.school_id, l.host_membership_id)
               AND hm.person_id = l.host_person_id AND hm.role = 'teacher' AND hm.status = 'active'
               AND hm.starts_on <= d.today AND (hm.ends_on IS NULL OR d.today < hm.ends_on))
    AND g.archived_at IS NULL
    AND EXISTS (SELECT 1 FROM sessions s
                  JOIN app.session_teacher_of_record tr ON (tr.school_id, tr.session_id) = (s.school_id, s.id)
                  JOIN staff st ON (st.school_id, st.id) = (tr.school_id, tr.staff_id)
                 WHERE (s.school_id, s.id) = (l.school_id, l.session_id) AND s.group_id = l.group_id
                   AND s.status IN ('scheduled', 'changed', 'taught') AND ",
    session_revision!(),
    " = l.session_revision
                   AND s.session_date = d.today AND st.person_id = l.host_person_id
                   AND st.starts_on <= d.today AND (st.ends_on IS NULL OR d.today < st.ends_on)
                   AND d.observed >= (s.session_date + s.start_time) AT TIME ZONE sc.timezone
                   AND d.observed < (s.session_date + s.end_time) AT TIME ZONE sc.timezone)"
);

pub(crate) const ROOM_BASE: &str = "
    FROM voice_lessons l
    JOIN voice_policies policy ON policy.school_id = l.school_id
    JOIN schools sc ON sc.id = l.school_id
    JOIN groups g ON (g.school_id, g.id) = (l.school_id, l.group_id)
    JOIN programmes pr ON (pr.school_id, pr.id) = (l.school_id, l.programme_id)
    JOIN persons hp ON (hp.school_id, hp.id) = (l.school_id, l.host_person_id)
    CROSS JOIN LATERAL (
      SELECT (statement_timestamp() AT TIME ZONE sc.timezone)::date AS today, statement_timestamp() AS observed
    ) d";

const ROOM_COLUMNS: &str = "
    l.id, l.session_id, l.group_id, g.label AS group_name, pr.name AS subject,
    coalesce(nullif(btrim(hp.name_ar), ''), hp.name_latin, '') AS teacher,
    l.deadline, l.host_generation, l.host_session_id, l.host_muted,
    l.realtime, l.media_live_at, l.host_provider_id, l.host_membership_id,
    (SELECT s.start_time FROM sessions s WHERE (s.school_id, s.id) = (l.school_id, l.session_id)) AS starts,
    (SELECT s.end_time FROM sessions s WHERE (s.school_id, s.id) = (l.school_id, l.session_id)) AS ends,
    (SELECT rm.name FROM sessions s JOIN rooms rm ON (rm.school_id, rm.id) = (s.school_id, s.room_id)
      WHERE (s.school_id, s.id) = (l.school_id, l.session_id)) AS room";

pub(crate) const CLOSED: &str = "
    NOT policy.enabled OR l.closed_at IS NOT NULL OR d.observed >= l.deadline OR l.session_id IS NULL
        OR (l.realtime AND l.media_live_at IS NULL AND d.observed >= l.created_at + interval '60 seconds')";

pub(crate) const INVITEE_CURRENT: &str = "
    e.id IS NOT NULL AND e.starts_on <= d.today AND (e.ends_on IS NULL OR d.today < e.ends_on)
    AND s.status = 'enrolled' AND v.removed_at IS NULL";

pub(crate) const RECIPIENT_JOINS: &str = "
    JOIN voice_invitees v ON (v.school_id, v.lesson_id) = (l.school_id, l.id)
    JOIN students s ON (s.school_id, s.id) = (v.school_id, v.pupil_id)
    JOIN persons pp ON (pp.school_id, pp.id) = (s.school_id, s.person_id)
    JOIN group_enrolments e ON (e.school_id, e.id, e.group_id, e.student_id)
                                = (v.school_id, v.enrolment_id, l.group_id, v.pupil_id)
    JOIN voice_recipients r ON (r.school_id, r.lesson_id, r.pupil_id) = (v.school_id, v.lesson_id, v.pupil_id)
    JOIN memberships m ON (m.school_id, m.id) = (r.school_id, r.membership_id)
    LEFT JOIN guardian_links gl ON (gl.school_id, gl.id, gl.student_id) = (r.school_id, r.guardian_link_id, r.pupil_id)
    LEFT JOIN guardians gu ON (gu.school_id, gu.id, gu.person_id) = (gl.school_id, gl.guardian_id, m.person_id)";

pub(crate) const RECIPIENT_CURRENT: &str = "
    m.status = 'active' AND m.account_id IS NOT NULL
    AND m.starts_on <= d.today AND (m.ends_on IS NULL OR d.today < m.ends_on)
    AND (
      (r.guardian_link_id IS NULL AND m.role = 'student' AND m.person_id = s.person_id)
      OR (m.role = 'guardian' AND gu.identity_verified_at IS NOT NULL AND gl.verified_at IS NOT NULL
          AND gl.starts_on <= d.today AND (gl.ends_on IS NULL OR d.today < gl.ends_on))
    )";

const PUPIL_COLUMNS: &str = "
    v.pupil_id, coalesce(nullif(btrim(pp.name_ar), ''), pp.name_latin, '') AS pupil_name,
    v.session_id AS seat_session_id, v.acting_membership_id, v.generation, v.hand_at, v.floor, v.provider_id";

fn pupil(row: &Row) -> Outcome<Pupil> {
    Ok(Pupil {
        id: row.try_get("pupil_id")?,
        name: row.try_get("pupil_name")?,
    })
}

fn card(row: &Row, pupil: Option<Pupil>) -> Outcome<Card> {
    Ok(Card {
        id: row.try_get("id")?,
        // Lessons from before revision 3 have no session and read as closed.
        session_id: row.try_get::<_, Option<Uuid>>("session_id")?.unwrap_or_default(),
        group_id: row.try_get("group_id")?,
        group: row.try_get("group_name")?,
        subject: row.try_get("subject")?,
        teacher: row.try_get("teacher")?,
        pupil,
        deadline: row.try_get("deadline")?,
        starts: row.try_get("starts")?,
        ends: row.try_get("ends")?,
        room: row.try_get("room")?,
        host_membership: row.try_get("host_membership_id")?,
    })
}

pub async fn start(
    req: &Request<'_>,
    session_id: Uuid,
    operation_id: Uuid,
    revision: &str,
    selected: Option<&[Uuid]>,
) -> Outcome<Started> {
    start_mode(req, session_id, operation_id, revision, selected, false).await
}

pub async fn start_real(
    req: &Request<'_>,
    session_id: Uuid,
    operation_id: Uuid,
    revision: &str,
    selected: Option<&[Uuid]>,
) -> Outcome<Started> {
    start_mode(req, session_id, operation_id, revision, selected, true).await
}

async fn start_mode(
    req: &Request<'_>,
    session_id: Uuid,
    operation_id: Uuid,
    revision: &str,
    selected: Option<&[Uuid]>,
    realtime: bool,
) -> Outcome<Started> {
    if req.actor.role != Role::Teacher {
        return Err(Refusal::Forbidden);
    }
    let policy = req.tx.query_typed_opt(
        "SELECT enabled FROM voice_policies WHERE school_id = (SELECT app.current_school_id()) FOR UPDATE",
        &[],
    ).await?;
    if !policy.is_some_and(|row| row.get::<_, bool>(0)) {
        return Err(Refusal::Unavailable);
    }
    let roster = roster(req, session_id).await?;
    let group_id = roster.audience.group_id;
    let mode = if selected.is_some() {
        "selected"
    } else {
        "whole"
    };
    let mut desired = match selected {
        Some(ids) => ids.to_vec(),
        None => roster.audience.pupils.iter().map(|p| p.id).collect(),
    };
    desired.sort_unstable();
    if desired.is_empty() || desired.windows(2).any(|ids| ids[0] == ids[1]) {
        return Err(Refusal::InvalidSelection);
    }
    if let Some(already) = req.tx.query_typed(
        "SELECT l.session_id, l.host_membership_id, l.roster_revision, l.audience_mode, l.realtime,
                ARRAY(SELECT v.pupil_id FROM voice_invitees v
                      WHERE (v.school_id, v.lesson_id) = (l.school_id, l.id) ORDER BY v.pupil_id) AS pupils
         FROM voice_lessons l WHERE school_id = (SELECT app.current_school_id()) AND id = $1",
        &[(&operation_id, Type::UUID)],
    ).await?.first() {
        let same_audience = selected.is_none() || already.try_get::<_, Vec<Uuid>>("pupils")? == desired;
        if already.try_get::<_,bool>("realtime")? == realtime
            && already.try_get::<_,Option<Uuid>>("session_id")? == Some(session_id)
            && already.try_get::<_,Uuid>("host_membership_id")? == req.actor.membership_id
            && already.try_get::<_,String>("roster_revision")? == revision
            && already.try_get::<_,String>("audience_mode")? == mode && same_audience
        {
            return Ok(Started { id: operation_id, created: false });
        }
        return Err(Refusal::Conflict);
    }

    // Only the two exclusive slots involved in this start need to reclaim stale records.
    let expired = format!(
        "UPDATE voice_lessons SET closed_at = statement_timestamp(), close_reason = stale.cause
         FROM (SELECT l.school_id, l.id,
                 CASE WHEN d.observed >= l.deadline THEN 'deadline'
                      ELSE 'authority_lost' END AS cause
               {ROOM_BASE} WHERE l.school_id = (SELECT app.current_school_id()) AND l.closed_at IS NULL
                 AND (l.group_id = $1 OR l.host_person_id = $2 OR l.session_id = $3)
                 AND (({CLOSED}) OR NOT ({HOST_CURRENT}))) stale
         WHERE (voice_lessons.school_id, voice_lessons.id) = (stale.school_id, stale.id)
           AND voice_lessons.closed_at IS NULL RETURNING voice_lessons.id, stale.cause"
    );
    for old in req
        .tx
        .query_typed(
            &expired,
            &[(&group_id, Type::UUID), (&req.actor.person_id, Type::UUID), (&session_id, Type::UUID)],
        )
        .await?
    {
        audit(
            &req.tx,
            req,
            req.request_id,
            &AuditEvent::new("voice.lesson_ended", "voice_lesson", old.try_get("id")?)
                .reason(old.try_get("cause")?),
        )
        .await?;
    }
    let existing = req
        .tx
        .query_typed(
            "SELECT id, session_id, host_membership_id, realtime FROM voice_lessons
         WHERE school_id = (SELECT app.current_school_id()) AND closed_at IS NULL
           AND (group_id = $1 OR host_person_id = $2 OR session_id = $3)",
            &[(&group_id, Type::UUID), (&req.actor.person_id, Type::UUID), (&session_id, Type::UUID)],
        )
        .await?;
    if !existing.is_empty() {
        if let Some(own) = existing.iter().find(|row| {
            row.get::<_, bool>("realtime") == realtime
                && row.get::<_, Option<Uuid>>("session_id") == Some(session_id)
                && row.get::<_, Uuid>("host_membership_id") == req.actor.membership_id
        }) {
            return Ok(Started {
                id: own.try_get("id")?,
                created: false,
            });
        }
        return Err(Refusal::Conflict);
    }

    if roster.audience.revision != revision {
        return Err(Refusal::Stale);
    }
    let pairs: Vec<_> = roster
        .audience
        .pupils
        .iter()
        .zip(&roster.enrolments)
        .filter(|(p, _)| desired.binary_search(&p.id).is_ok())
        .map(|(p, enrolment)| (p.id, *enrolment))
        .collect();
    if pairs.len() != desired.len() {
        return Err(Refusal::InvalidSelection);
    }

    let now = clock(&req.tx).await?;
    if !realtime {
        let starts = req
            .tx
            .query_typed(
                "SELECT created_at FROM voice_lessons
         WHERE school_id = (SELECT app.current_school_id()) AND NOT seeded
           AND created_at > $1 - interval '600 seconds' ORDER BY created_at DESC LIMIT 3",
                &[(&now, Type::TIMESTAMPTZ)],
            )
            .await?
            .iter()
            .map(|r| r.try_get::<_, DateTime<Utc>>(0))
            .collect::<Result<Vec<_>, _>>()?;
        if let Some(wait) = domain::voice_lessons::demo_retry_after(now, starts) {
            return Err(Refusal::RateLimited(wait));
        }
    }
    let deadline = roster.audience.ends_at;
    if deadline <= now {
        return Err(Refusal::Stale);
    }
    req.tx
        .query_typed(
            "INSERT INTO voice_lessons (id, school_id, group_id, programme_id, host_person_id,
             host_membership_id, host_session_id, session_id, session_revision,
             roster_revision, audience_mode, created_at, started_at, deadline, realtime)
         VALUES ($1,(SELECT app.current_school_id()),$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$11,$12,$13)",
            &[
                (&operation_id, Type::UUID),
                (&group_id, Type::UUID),
                (&roster.programme, Type::UUID),
                (&req.actor.person_id, Type::UUID),
                (&req.actor.membership_id, Type::UUID),
                (&req.actor.session_id, Type::UUID),
                (&session_id, Type::UUID),
                (&roster.session_revision, Type::TEXT),
                (&revision, Type::TEXT),
                (&mode, Type::TEXT),
                (&now, Type::TIMESTAMPTZ),
                (&deadline, Type::TIMESTAMPTZ),
                (&realtime, Type::BOOL),
            ],
        )
        .await?;
    let (pupils, enrolments): (Vec<_>, Vec<_>) = pairs.into_iter().unzip();
    req.tx
        .query_typed(
            "INSERT INTO voice_invitees (school_id, lesson_id, pupil_id, enrolment_id)
         SELECT (SELECT app.current_school_id()), $1, p.id, p.enrolment
         FROM unnest($2::uuid[], $3::uuid[]) AS p(id,enrolment)",
            &[
                (&operation_id, Type::UUID),
                (&pupils, Type::UUID_ARRAY),
                (&enrolments, Type::UUID_ARRAY),
            ],
        )
        .await?;
    snapshot_recipients(req, operation_id, req.actor.school.today).await?;
    audit(
        &req.tx,
        req,
        req.request_id,
        &AuditEvent::new(
            if realtime {
                "voice.lesson_prepared"
            } else {
                "voice.lesson_started"
            },
            "voice_lesson",
            operation_id,
        )
        .reason(if realtime {
            "teacher_prepared"
        } else {
            "teacher_started"
        })
        .change("group_id", json!(null), json!(group_id))
        .change("session_id", json!(null), json!(session_id))
        .change("audience", json!(null), json!(pupils)),
    )
    .await?;
    Ok(Started {
        id: operation_id,
        created: true,
    })
}

async fn snapshot_recipients(req: &Request<'_>, lesson_id: Uuid, today: NaiveDate) -> Outcome<()> {
    req.tx.query_typed(
        "WITH pupils AS (
           SELECT s.school_id, s.id, s.person_id FROM voice_invitees v
           JOIN students s ON (s.school_id, s.id) = (v.school_id, v.pupil_id)
           WHERE v.school_id = (SELECT app.current_school_id()) AND v.lesson_id = $1
         ), people AS (
           SELECT s.school_id, s.id, s.person_id, 'student'::role AS role, null::uuid AS link_id FROM pupils s
           UNION ALL
           SELECT s.school_id, s.id, g.person_id, 'guardian'::role, gl.id FROM pupils s
           JOIN guardian_links gl ON (gl.school_id, gl.student_id) = (s.school_id, s.id)
           JOIN guardians g ON (g.school_id, g.id) = (gl.school_id, gl.guardian_id)
           WHERE gl.verified_at IS NOT NULL AND g.identity_verified_at IS NOT NULL
             AND gl.starts_on <= $2 AND (gl.ends_on IS NULL OR $2 < gl.ends_on)
         )
         INSERT INTO voice_recipients (school_id, lesson_id, pupil_id, membership_id, guardian_link_id)
         SELECT p.school_id, $1, p.id, m.id, p.link_id FROM people p
         JOIN memberships m ON (m.school_id, m.person_id, m.role) = (p.school_id, p.person_id, p.role)
         WHERE m.status = 'active' AND m.account_id IS NOT NULL
           AND m.starts_on <= $2 AND (m.ends_on IS NULL OR $2 < m.ends_on)",
        &[(&lesson_id, Type::UUID), (&today, Type::DATE)],
    ).await?;
    Ok(())
}

pub async fn cards(req: &Request<'_>, for_pupil: Option<Uuid>) -> Outcome<Vec<Card>> {
    match req.actor.role {
        Role::Teacher => {
            let sql = format!(
                "SELECT {ROOM_COLUMNS} {ROOM_BASE}
                 WHERE l.school_id = (SELECT app.current_school_id()) AND l.host_membership_id = $1
                   AND NOT ({CLOSED}) AND ({HOST_CURRENT}) ORDER BY l.started_at DESC",
            );
            req.tx
                .query_typed(&sql, &[(&req.actor.membership_id, Type::UUID)])
                .await?
                .iter()
                .map(|row| card(row, None))
                .collect()
        }
        Role::Student | Role::Guardian => {
            let sql = format!(
                "SELECT {ROOM_COLUMNS}, {PUPIL_COLUMNS} {ROOM_BASE} {RECIPIENT_JOINS}
                 WHERE l.school_id = (SELECT app.current_school_id()) AND r.membership_id = $1
                   AND ($2 IS NULL OR v.pupil_id = $2) AND ({INVITEE_CURRENT}) AND ({RECIPIENT_CURRENT})
                   AND NOT ({CLOSED}) AND ({HOST_CURRENT}) AND (NOT l.realtime OR l.media_live_at IS NOT NULL)
                   ORDER BY l.started_at DESC, pp.name_ar, v.pupil_id",
            );
            req.tx
                .query_typed(
                    &sql,
                    &[
                        (&req.actor.membership_id, Type::UUID),
                        (&for_pupil, Type::UUID),
                    ],
                )
                .await?
                .iter()
                .map(|row| card(row, Some(pupil(row)?)))
                .collect()
        }
        _ => Ok(Vec::new()),
    }
}

pub async fn delivery_recipients(job: &Job<'_>, id: Uuid) -> Outcome<Vec<Recipient>> {
    if job
        .tx
        .query_typed(
            "SELECT id FROM voice_lessons WHERE school_id = (SELECT app.current_school_id())
           AND id = $1 AND closed_at IS NULL FOR SHARE",
            &[(&id, Type::UUID)],
        )
        .await?
        .is_empty()
    {
        return Ok(vec![]);
    }
    let sql = format!(
        "SELECT {ROOM_COLUMNS}, {PUPIL_COLUMNS}, m.id AS membership, m.role::text AS role
         {ROOM_BASE} {RECIPIENT_JOINS}
         JOIN memberships hm ON (hm.school_id, hm.id) = (l.school_id, l.host_membership_id)
         WHERE l.school_id = (SELECT app.current_school_id()) AND l.id = $1
           AND ({INVITEE_CURRENT}) AND ({RECIPIENT_CURRENT})
           AND NOT ({CLOSED}) AND ({HOST_CURRENT}) 
           AND (NOT l.realtime OR l.media_live_at IS NOT NULL)
           AND m.account_id <> hm.account_id ORDER BY m.id, v.pupil_id"
    );
    job.tx
        .query_typed(&sql, &[(&id, Type::UUID)])
        .await?
        .iter()
        .map(|row| {
            let role_text: String = row.try_get("role")?;
            let role = Role::parse(&role_text)
                .ok_or_else(|| crate::Error::Data("unknown voice recipient role".into()))?;
            Ok(Recipient {
                membership_id: row.try_get("membership")?,
                role,
                pupil: pupil(row)?,
                group: row.try_get("group_name")?,
                teacher: row.try_get("teacher")?,
            })
        })
        .collect()
}

async fn host_room(req: &Request<'_>, id: Uuid, include_roster: bool) -> Outcome<Room> {
    let sql = format!(
        "SELECT {ROOM_COLUMNS}, ({CLOSED}) AS ended {ROOM_BASE}
         WHERE l.school_id = (SELECT app.current_school_id()) AND l.id = $1
           AND l.host_membership_id = $2 AND ({HOST_CURRENT})",
    );
    let rows = req
        .tx
        .query_typed(
            &sql,
            &[(&id, Type::UUID), (&req.actor.membership_id, Type::UUID)],
        )
        .await?;
    let row = rows.first().ok_or(Refusal::NotFound)?;
    let ended: bool = row.try_get("ended")?;
    let realtime: bool = row.try_get("realtime")?;
    let preparing = realtime
        && row
            .try_get::<_, Option<DateTime<Utc>>>("media_live_at")?
            .is_none()
        && !ended;
    let holder = row.try_get::<_, Option<Uuid>>("host_session_id")?;
    let joined = !ended
        && holder == Some(req.actor.session_id)
        && (!realtime
            || row
                .try_get::<_, Option<Uuid>>("host_provider_id")?
                .is_some());
    let occupied = !ended && !joined && holder.is_some();
    let pupils = if ended || !include_roster || !joined {
        vec![]
    } else {
        roster_seats(req, id).await?
    };
    let host_muted: bool = row.try_get("host_muted")?;
    let active_sound = joined && (!host_muted || pupils.iter().any(|pupil| pupil.speaking));
    Ok(Room {
        card: card(row, None)?,
        host: true,
        ended,
        occupied,
        preparing,
        realtime,
        joined,
        generation: row.try_get("host_generation")?,
        hand: false,
        offered: false,
        speaking: false,
        active_sound,
        host_muted,
        other_speaking: false,
        pupils,
    })
}

async fn roster_seats(req: &Request<'_>, id: Uuid) -> Outcome<Vec<Seat>> {
    let sql = format!(
        "WITH connected AS (
            SELECT v.pupil_id {ROOM_BASE} {RECIPIENT_JOINS}
            WHERE l.school_id = (SELECT app.current_school_id()) AND l.id = $1
              AND v.session_id IS NOT NULL AND r.membership_id = v.acting_membership_id
              AND (NOT l.realtime OR v.provider_id IS NOT NULL)
              AND ({INVITEE_CURRENT}) AND ({RECIPIENT_CURRENT})
         )
         SELECT {PUPIL_COLUMNS}, EXISTS (SELECT 1 FROM connected c WHERE c.pupil_id = v.pupil_id) AS connected
         {ROOM_BASE}
         JOIN voice_invitees v ON (v.school_id,v.lesson_id) = (l.school_id,l.id)
         JOIN students s ON (s.school_id,s.id) = (v.school_id,v.pupil_id)
         JOIN persons pp ON (pp.school_id,pp.id) = (s.school_id,s.person_id)
         JOIN group_enrolments e ON (e.school_id,e.id,e.group_id,e.student_id)
                                     = (v.school_id,v.enrolment_id,l.group_id,v.pupil_id)
         WHERE l.school_id = (SELECT app.current_school_id()) AND l.id = $1 AND ({INVITEE_CURRENT})
         ORDER BY v.hand_at ASC NULLS LAST, pp.name_ar, v.pupil_id"
    );
    req.tx
        .query_typed(&sql, &[(&id, Type::UUID)])
        .await?
        .iter()
        .map(|row| {
            let joined: bool = row.try_get("connected")?;
            let floor: Option<String> = row.try_get("floor")?;
            Ok(Seat {
                pupil: pupil(row)?,
                joined,
                hand: joined
                    && row
                        .try_get::<_, Option<DateTime<Utc>>>("hand_at")?
                        .is_some(),
                offered: joined && floor.as_deref() == Some("offered"),
                speaking: joined && floor.as_deref() == Some("speaking"),
            })
        })
        .collect()
}

async fn pupil_room(req: &Request<'_>, id: Uuid, for_pupil: Option<Uuid>) -> Outcome<Room> {
    if req.actor.role == Role::Guardian && for_pupil.is_none() {
        return Err(Refusal::NotFound);
    }
    let sql = format!(
        "SELECT {ROOM_COLUMNS}, {PUPIL_COLUMNS}, ({CLOSED}) AS ended,
         (NOT l.host_muted OR EXISTS (
             SELECT 1 FROM voice_invitees speaking
              WHERE speaking.school_id = l.school_id AND speaking.lesson_id = l.id
                AND speaking.floor = 'speaking'
         )) AS active_sound,
         EXISTS (SELECT 1 FROM voice_invitees speaking
                  WHERE speaking.school_id = l.school_id AND speaking.lesson_id = l.id
                    AND speaking.floor = 'speaking' AND speaking.pupil_id <> v.pupil_id) AS other_speaking
         {ROOM_BASE} {RECIPIENT_JOINS}
         WHERE l.school_id = (SELECT app.current_school_id()) AND l.id = $1 AND r.membership_id = $2
           AND ($3 IS NULL OR v.pupil_id = $3) AND ({HOST_CURRENT})
           AND ({INVITEE_CURRENT}) AND ({RECIPIENT_CURRENT})
           AND (NOT l.realtime OR l.media_live_at IS NOT NULL)",
    );
    let rows = req
        .tx
        .query_typed(
            &sql,
            &[
                (&id, Type::UUID),
                (&req.actor.membership_id, Type::UUID),
                (&for_pupil, Type::UUID),
            ],
        )
        .await?;
    let row = rows.first().ok_or(Refusal::NotFound)?;
    let ended: bool = row.try_get("ended")?;
    let realtime: bool = row.try_get("realtime")?;
    let preparing = realtime
        && row
            .try_get::<_, Option<DateTime<Utc>>>("media_live_at")?
            .is_none()
        && !ended;
    // `session_id` on the seat row is the sign-in that holds it, not the timetable session.
    let holder = row.try_get::<_, Option<Uuid>>("seat_session_id")?;
    let joined = !ended
        && holder == Some(req.actor.session_id)
        && row.try_get::<_, Option<Uuid>>("acting_membership_id")? == Some(req.actor.membership_id)
        && (!realtime || row.try_get::<_, Option<Uuid>>("provider_id")?.is_some());
    let occupied = !ended && !joined && holder.is_some();
    let floor: Option<String> = row.try_get("floor")?;
    Ok(Room {
        card: card(row, Some(pupil(row)?))?,
        host: false,
        ended,
        occupied,
        preparing,
        realtime,
        joined,
        generation: row.try_get("generation")?,
        hand: joined
            && row
                .try_get::<_, Option<DateTime<Utc>>>("hand_at")?
                .is_some(),
        offered: joined && floor.as_deref() == Some("offered"),
        speaking: joined && floor.as_deref() == Some("speaking"),
        active_sound: joined && row.try_get::<_, bool>("active_sound")?,
        host_muted: row.try_get("host_muted")?,
        other_speaking: joined && row.try_get::<_, bool>("other_speaking")?,
        pupils: vec![],
    })
}

pub async fn room(req: &Request<'_>, id: Uuid, for_pupil: Option<Uuid>) -> Outcome<Room> {
    match req.actor.role {
        Role::Teacher => host_room(req, id, true).await,
        Role::Student | Role::Guardian => pupil_room(req, id, for_pupil).await,
        _ => Err(Refusal::NotFound),
    }
}

pub async fn act(
    req: &Request<'_>,
    id: Uuid,
    for_pupil: Option<Uuid>,
    action: Action,
    expected_generation: Option<i64>,
) -> Outcome<()> {
    room(req, id, for_pupil).await?;
    if req.tx.query_typed(
        "SELECT id FROM voice_lessons WHERE school_id = app.current_school_id() AND id = $1 FOR UPDATE",
        &[(&id, Type::UUID)],
    ).await?.is_empty() {
        return Err(Refusal::NotFound);
    }
    let current = room(req, id, for_pupil).await?;
    if current.ended || current.realtime {
        return Err(Refusal::Conflict);
    }
    if current.host {
        return act_as_host(req, id, current, action, expected_generation).await;
    }
    let child = current.card.pupil.ok_or(Refusal::NotFound)?.id;
    match action {
        Action::Join | Action::Takeover(_) => {
            if current.joined && matches!(action, Action::Join) {
                return Ok(());
            }
            let occupied: bool = req
                .tx
                .query_typed(
                    "SELECT session_id IS NOT NULL FROM voice_invitees
                 WHERE school_id = app.current_school_id() AND lesson_id = $1 AND pupil_id = $2",
                    &[(&id, Type::UUID), (&child, Type::UUID)],
                )
                .await?
                .first()
                .ok_or(Refusal::NotFound)?
                .try_get(0)?;
            match action {
                Action::Join if occupied => {
                    return Err(Refusal::TakeoverRequired(current.generation));
                }
                Action::Takeover(expected) if expected != current.generation || !occupied => {
                    return Err(Refusal::Stale);
                }
                _ => {}
            }
            req.tx
                .query_typed(
                    "UPDATE voice_invitees SET generation = generation + 1, session_id = $3,
                    acting_membership_id = $4, hand_at = NULL, floor = NULL
                 WHERE school_id = app.current_school_id() AND lesson_id = $1 AND pupil_id = $2",
                    &[
                        (&id, Type::UUID),
                        (&child, Type::UUID),
                        (&req.actor.session_id, Type::UUID),
                        (&req.actor.membership_id, Type::UUID),
                    ],
                )
                .await?;
            log_action(
                req,
                id,
                if occupied { "taken_over" } else { "joined" },
                Some(child),
            )
            .await?;
        }
        Action::Raise | Action::Lower | Action::Accept | Action::Decline | Action::Mute | Action::Leave => {
            if !current.joined || expected_generation != Some(current.generation) {
                return Err(Refusal::Stale);
            }
            let assignment = match action {
                Action::Raise if !current.offered && !current.speaking => {
                    "hand_at = coalesce(hand_at, clock_timestamp())"
                }
                Action::Lower => "hand_at = NULL",
                Action::Accept if current.offered => "floor = 'speaking'",
                Action::Mute if current.speaking => "floor = NULL",
                Action::Decline if current.offered => "floor = NULL",
                Action::Leave => {
                    "session_id = NULL, acting_membership_id = NULL, hand_at = NULL, floor = NULL"
                }
                _ => return Err(Refusal::Conflict),
            };
            let sql = format!(
                "UPDATE voice_invitees SET {assignment}
                WHERE school_id = app.current_school_id() AND lesson_id = $1 AND pupil_id = $2"
            );
            req.tx
                .query_typed(&sql, &[(&id, Type::UUID), (&child, Type::UUID)])
                .await?;
            if matches!(action, Action::Leave) {
                log_action(req, id, "left", Some(child)).await?;
            }
        }
        _ => return Err(Refusal::Forbidden),
    }
    Ok(())
}

async fn act_as_host(
    req: &Request<'_>,
    id: Uuid,
    room: Room,
    action: Action,
    expected_generation: Option<i64>,
) -> Outcome<()> {
    match action {
        Action::Join if room.joined => return Ok(()),
        Action::Join if room.occupied => return Err(Refusal::TakeoverRequired(room.generation)),
        Action::Takeover(expected) if expected != room.generation => return Err(Refusal::Stale),
        Action::Join | Action::Takeover(_) => {
            clear_seats(req, id).await?;
            req.tx.query_typed(
                "UPDATE voice_lessons SET host_session_id = $2, host_generation = host_generation + 1
                 WHERE school_id = app.current_school_id() AND id = $1",
                &[(&id, Type::UUID), (&req.actor.session_id, Type::UUID)],
            ).await?;
            return log_action(req, id, "host_rejoined", None).await;
        }
        _ if !room.joined || expected_generation != Some(room.generation) => {
            return Err(Refusal::Stale);
        }
        _ => {}
    }
    match action {
        Action::ToggleHostMute => {
            req.tx
                .query_typed(
                    "UPDATE voice_lessons SET host_muted = NOT host_muted
                 WHERE school_id = app.current_school_id() AND id = $1",
                    &[(&id, Type::UUID)],
                )
                .await?;
        }
        Action::Offer(pupil) => {
            if !room
                .pupils
                .iter()
                .any(|seat| seat.pupil.id == pupil && seat.joined)
            {
                return Err(Refusal::Conflict);
            }
            req.tx.query_typed(
                "UPDATE voice_invitees SET floor = NULL
                 WHERE school_id = app.current_school_id() AND lesson_id = $1 AND floor IS NOT NULL",
                &[(&id, Type::UUID)],
            ).await?;
            req.tx
                .query_typed(
                    "UPDATE voice_invitees SET floor = 'offered', hand_at = NULL
                 WHERE school_id = app.current_school_id() AND lesson_id = $1 AND pupil_id = $2",
                    &[(&id, Type::UUID), (&pupil, Type::UUID)],
                )
                .await?;
            log_action(req, id, "offered_turn", Some(pupil)).await?;
        }
        Action::EndTurn(pupil) | Action::Remove(pupil) => {
            if !room.pupils.iter().any(|seat| seat.pupil.id == pupil) {
                return Err(Refusal::NotFound);
            }
            let (assignment, event) = if matches!(action, Action::Remove(_)) {
                (
                    "removed_at = clock_timestamp(), session_id = NULL, acting_membership_id = NULL, hand_at = NULL, floor = NULL",
                    "removed",
                )
            } else {
                ("floor = NULL", "ended_turn")
            };
            let sql = format!(
                "UPDATE voice_invitees SET {assignment}
                WHERE school_id = app.current_school_id() AND lesson_id = $1 AND pupil_id = $2"
            );
            req.tx
                .query_typed(&sql, &[(&id, Type::UUID), (&pupil, Type::UUID)])
                .await?;
            log_action(req, id, event, Some(pupil)).await?;
        }
        Action::Leave | Action::End => {
            clear_seats(req, id).await?;
            let (assignment, event) = if matches!(action, Action::End) {
                (
                    "closed_at = clock_timestamp(), close_reason = 'teacher_ended'",
                    "teacher_ended",
                )
            } else {
                ("host_muted = true", "host_left")
            };
            let sql = format!(
                "UPDATE voice_lessons SET {assignment}, host_session_id = NULL
                WHERE school_id = app.current_school_id() AND id = $1"
            );
            req.tx.query_typed(&sql, &[(&id, Type::UUID)]).await?;
            log_action(req, id, event, None).await?;
        }
        _ => return Err(Refusal::Forbidden),
    }
    Ok(())
}

async fn clear_seats(req: &Request<'_>, id: Uuid) -> Outcome<()> {
    req.tx.query_typed(
        "UPDATE voice_invitees SET session_id = NULL, acting_membership_id = NULL, hand_at = NULL, floor = NULL
         WHERE school_id = app.current_school_id() AND lesson_id = $1 AND session_id IS NOT NULL",
        &[(&id, Type::UUID)],
    ).await?;
    Ok(())
}

async fn log_action(req: &Request<'_>, id: Uuid, reason: &str, pupil: Option<Uuid>) -> Outcome<()> {
    audit(
        &req.tx,
        req,
        req.request_id,
        &AuditEvent::new("voice.lesson_action", "voice_lesson", id)
            .reason(reason)
            .change("pupil", json!(null), json!(pupil)),
    )
    .await?;
    Ok(())
}
