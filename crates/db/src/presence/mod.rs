//! Guardian presence requests (038): sending (one pupil or a cancelled session's group), answers,
//! reminders, escalation, hand-over, cancel, close and retention. A request is a 005 child-specific item
//! of type `presence_request` whose notice id is the request id (checklists/implementation.md decision 2);
//! its pushes are 005 alert intents naming the 037 inventory row (decision 4).

mod read;

pub use read::*;

use chrono::{DateTime, NaiveDate, Utc};
use domain::inbox::{ChildItem, Content, Flags, Selection};
use domain::notifications::Event;
use domain::presence::{self as rules, AnswerKind, CollectorKind, Reason, SlotPolicy, Source, Transition};
use serde_json::json;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::context::{Job, Request};
use crate::inbox;

#[derive(Debug)]
pub enum Refusal {
    /// FR-005: the caller is not a request handler (403 `presence_not_handler`).
    NotHandler,
    /// Unknown, another school's or another family's request (404).
    Missing,
    /// FR-008: the pupil already has an open urgent request (409 `presence_urgent_open`).
    UrgentOpen(Uuid),
    /// FR-015: the request is no longer open (409 `presence_closed`).
    Closed,
    /// 005 FR-030: a pupil with no recipient needs the sender's confirmation (409 `presence_no_recipient`).
    NoRecipient,
    /// Input outside the contract (422, with the contract's code).
    Invalid(&'static str),
    Db(crate::Error),
}

impl From<crate::Error> for Refusal {
    fn from(e: crate::Error) -> Self {
        Self::Db(e)
    }
}

impl From<tokio_postgres::Error> for Refusal {
    fn from(e: tokio_postgres::Error) -> Self {
        Self::Db(e.into())
    }
}

impl From<inbox::Refusal> for Refusal {
    fn from(e: inbox::Refusal) -> Self {
        match e {
            inbox::Refusal::Db(e) => Self::Db(e),
            inbox::Refusal::Forbidden => Self::NotHandler,
            inbox::Refusal::PupilsUnconfirmed => Self::NoRecipient,
            inbox::Refusal::Missing => Self::Missing,
            _ => Self::Invalid("presence_invalid"),
        }
    }
}

type Result<T> = std::result::Result<T, Refusal>;

fn handler(req: &Request<'_>) -> Result<()> {
    if rules::is_request_handler(req.actor.role) { Ok(()) } else { Err(Refusal::NotHandler) }
}

/// A second idempotency key derived from the caller's (the draft and the publication each need one).
fn derived(key: Uuid, n: u128) -> Uuid {
    Uuid::from_u128(key.as_u128() ^ n)
}

fn item(urgent: bool) -> ChildItem {
    ChildItem {
        item_type: rules::ITEM_TYPE.into(),
        urgent,
        event: if urgent { Event::UrgentRequestSent } else { Event::RequestSent },
        // FR-006: urgent preselects the guardians who receive attendance updates.
        attendance_guardians_only: urgent,
        teachers_may_send: false,
        reply_to: None,
    }
}

/// The school's escalation delay in minutes (FR-027).
pub async fn escalation_minutes(tx: &tokio_postgres::Transaction<'_>) -> crate::Result<i16> {
    let rows = tx
        .query_typed(
            "SELECT presence_escalation_minutes FROM inbox_settings WHERE school_id = app.current_school_id()",
            &[],
        )
        .await?;
    Ok(rows.first().map_or(rules::ESCALATION_DEFAULT, |r| r.get(0)))
}

#[derive(Clone, Debug)]
pub struct SlotInput {
    pub starts_at: DateTime<Utc>,
    pub duration_min: i16,
}

#[derive(Clone, Debug)]
pub struct SendInput {
    pub urgent: bool,
    pub reason: Option<Reason>,
    pub note: Option<String>,
    pub waiting_place: Option<String>,
    pub subject: Option<String>,
    pub message: Option<String>,
    pub slot_policy: Option<SlotPolicy>,
    pub slots: Vec<SlotInput>,
    pub reply_by: Option<NaiveDate>,
    pub guardians: Vec<Uuid>,
    pub confirm_no_recipient: bool,
}

impl SendInput {
    /// FR-002, FR-004 and the contract's bounds; trims text.
    pub fn validate(mut self, today: NaiveDate) -> Result<Self> {
        let bad = |code| move |()| Refusal::Invalid(code);
        self.note = rules::clean(self.note.as_deref(), rules::NOTE_MAX).map_err(bad("presence_invalid"))?;
        self.waiting_place = rules::clean(self.waiting_place.as_deref(), rules::PLACE_MAX).map_err(bad("presence_invalid"))?;
        self.subject = rules::clean(self.subject.as_deref(), rules::SUBJECT_MAX).map_err(bad("presence_invalid"))?;
        self.message = rules::clean(self.message.as_deref(), rules::MESSAGE_MAX).map_err(bad("presence_invalid"))?;
        if self.urgent {
            match self.reason {
                Some(r) if Reason::CHOOSABLE.contains(&r) => {}
                _ => return Err(Refusal::Invalid("presence_reason_required")),
            }
            if self.subject.is_some() || self.message.is_some() || self.slot_policy.is_some()
                || !self.slots.is_empty() || self.reply_by.is_some()
            {
                return Err(Refusal::Invalid("presence_invalid"));
            }
        } else {
            if self.reason.is_some() || self.note.is_some() {
                return Err(Refusal::Invalid("presence_invalid"));
            }
            let (Some(_), Some(_), Some(policy), Some(reply_by)) =
                (&self.subject, &self.message, self.slot_policy, self.reply_by)
            else {
                return Err(Refusal::Invalid("presence_invalid"));
            };
            let mut starts: Vec<_> = self.slots.iter().map(|s| s.starts_at).collect();
            starts.sort();
            starts.dedup();
            if self.slots.len() > rules::MAX_SLOTS
                || starts.len() != self.slots.len()
                || policy.needs_slots() == self.slots.is_empty()
                || self.slots.iter().any(|s| !(5..=180).contains(&s.duration_min))
                || reply_by < today
            {
                return Err(Refusal::Invalid("presence_slots_invalid"));
            }
        }
        Ok(self)
    }
}

/// What a send produced: the request and the alert intents to announce after the commit.
#[derive(Clone, Debug)]
pub struct Sent {
    pub request_id: Uuid,
    pub intents: Vec<Uuid>,
    pub next_escalation_at: Option<DateTime<Utc>>,
}

/// FR-001 to FR-008: one pupil's request. `body` is the item's text in the school language; its first
/// line is the guardian's Home card title (005 FR-033).
pub async fn send(req: &Request<'_>, student: Uuid, input: SendInput, body: &str, key: Uuid) -> Result<Sent> {
    handler(req)?;
    let input = input.validate(req.actor.school.today)?;
    if input.urgent
        && let Some(open) = open_urgent(req, student).await?
    {
        return Err(Refusal::UrgentOpen(open));
    }
    let content = Content {
        title: None,
        body: body.into(),
        selection: Selection::Pupils { ids: vec![student], item: Some(item(input.urgent)) },
        flags: Flags::default(),
    };
    let draft = inbox::create_draft(req, derived(key, 1), &content).await?.id;
    let preview = inbox::preview(req, draft).await?;
    let pupil = preview.pupils.iter().find(|p| p.student_id == student).ok_or(Refusal::Missing)?;
    // 005 FR-030: the office's selection replaces the default, one recorded choice per change.
    for g in pupil.guardians.iter().flatten() {
        let want = input.guardians.contains(&g.guardian_id);
        if want != g.ticked {
            inbox::choose_guardian(req, draft, student, g.guardian_id, want).await?;
        }
    }
    let unknown = input.guardians.iter().any(|id| !pupil.guardians.iter().flatten().any(|g| g.guardian_id == *id));
    if unknown {
        return Err(Refusal::Invalid("presence_invalid"));
    }
    let preview = inbox::preview(req, draft).await?;
    let notice = inbox::publish_confirmed(
        req,
        draft,
        preview.draft_revision,
        &preview.audience_digest,
        derived(key, 2),
        input.confirm_no_recipient,
    )
    .await?;
    let minutes = escalation_minutes(&req.tx).await?;
    let rows = req
        .tx
        .query_typed(
            "WITH written AS (
                INSERT INTO presence_requests (id, school_id, student_id, urgent, reason, note, waiting_place,
                    subject, message, slot_policy, reply_by, sent_by, next_escalation_at)
                SELECT $1, app.current_school_id(), $2, $3, $4, $5, $6, $7, $8, $9, $10, app.current_membership_id(),
                       CASE WHEN $3 THEN now() + make_interval(mins => $11::int) END
                RETURNING id, next_escalation_at
            ), slots AS (
                INSERT INTO presence_request_slots (id, school_id, request_id, starts_at, duration_min)
                SELECT app.uuid_v7(), app.current_school_id(), w.id, s.starts_at, s.duration_min
                FROM written w CROSS JOIN unnest($12::timestamptz[], $13::int2[]) AS s(starts_at, duration_min)
            ), event AS (
                INSERT INTO presence_request_events (id, school_id, request_id, kind, actor_id, data)
                SELECT app.uuid_v7(), app.current_school_id(), w.id, 'sent', app.current_membership_id(),
                       jsonb_build_object('guardians', to_jsonb($14::uuid[]))
                FROM written w
            )
            SELECT next_escalation_at FROM written",
            &[
                (&notice.id, Type::UUID),
                (&student, Type::UUID),
                (&input.urgent, Type::BOOL),
                (&input.reason.map(Reason::code), Type::TEXT),
                (&input.note, Type::TEXT),
                (&input.waiting_place, Type::TEXT),
                (&input.subject, Type::TEXT),
                (&input.message, Type::TEXT),
                (&input.slot_policy.map(SlotPolicy::code), Type::TEXT),
                (&input.reply_by, Type::DATE),
                (&i32::from(minutes), Type::INT4),
                (&input.slots.iter().map(|s| s.starts_at).collect::<Vec<_>>(), Type::TIMESTAMPTZ_ARRAY),
                (&input.slots.iter().map(|s| s.duration_min).collect::<Vec<_>>(), Type::INT2_ARRAY),
                (&input.guardians, Type::UUID_ARRAY),
            ],
        )
        .await
        .map_err(|e| unique_violation(e, Refusal::UrgentOpen(Uuid::nil())))?;
    Ok(Sent {
        request_id: notice.id,
        intents: inbox::dispatch::publication_intents(req, notice.id).await?,
        next_escalation_at: rows.first().and_then(|r| r.get(0)),
    })
}

/// A unique violation becomes `refusal`; anything else stays a database error.
fn unique_violation(e: tokio_postgres::Error, refusal: Refusal) -> Refusal {
    if e.code() == Some(&tokio_postgres::error::SqlState::UNIQUE_VIOLATION) { refusal } else { e.into() }
}

/// FR-008: the pupil's open urgent request, if any.
pub async fn open_urgent(req: &Request<'_>, student: Uuid) -> Result<Option<Uuid>> {
    Ok(req
        .tx
        .query_typed(
            "SELECT id FROM presence_requests WHERE school_id = app.current_school_id() AND student_id = $1
               AND urgent AND state = 'open'",
            &[(&student, Type::UUID)],
        )
        .await?
        .first()
        .map(|r| r.get(0)))
}

/// One linked guardian with the 002 flags the compose screen shows (FR-006, FR-007); never a number.
#[derive(Clone, Debug)]
pub struct GuardianOption {
    pub guardian_id: Uuid,
    pub name: String,
    pub relationship: String,
    pub priority: i16,
    pub receives_attendance: bool,
    pub number_verified: bool,
    pub app_active: bool,
}

impl GuardianOption {
    /// FR-006: urgent preselects attendance-update guardians; non-urgent the first-priority one.
    pub fn default_selected(&self, urgent: bool, first_priority: i16) -> bool {
        if urgent { self.receives_attendance } else { self.priority == first_priority }
    }
}

#[derive(Clone, Debug)]
pub struct Recipients {
    pub student_name: String,
    pub guardians: Vec<GuardianOption>,
    /// Linked today, but the relationship is not verified: a request never goes to them (constitution
    /// III); the page names them so the office can verify or call (002 FR-030). `(id, name)`.
    pub unverified: Vec<(Uuid, String)>,
    pub open_urgent: Option<Uuid>,
    pub escalation_minutes: i16,
}

/// The pupil's currently linked, verified guardians in contact-priority order (005 FR-029).
pub async fn recipients(req: &Request<'_>, student: Uuid) -> Result<Recipients> {
    handler(req)?;
    let rows = req
        .tx
        .query_typed(
            "SELECT coalesce(sp.name_ar, sp.name_latin),
                    g.id, coalesce(gp.name_ar, gp.name_latin), l.relationship::text, l.priority, l.receives_attendance,
                    EXISTS (SELECT FROM contact_numbers n WHERE n.school_id = g.school_id AND n.person_id = g.person_id
                              AND n.verified_at IS NOT NULL AND n.starts_on <= $2 AND (n.ends_on IS NULL OR $2 < n.ends_on)),
                    EXISTS (SELECT FROM memberships m JOIN inbox_devices d ON d.school_id = m.school_id AND d.membership_id = m.id
                              WHERE m.school_id = g.school_id AND m.person_id = g.person_id AND m.role = 'guardian'
                                AND m.status = 'active' AND d.revoked_at IS NULL AND d.expires_at > now()),
                    l.verified_at IS NOT NULL
             FROM students s JOIN persons sp ON sp.school_id = s.school_id AND sp.id = s.person_id
             LEFT JOIN guardian_links l ON l.school_id = s.school_id AND l.student_id = s.id
                  AND l.starts_on <= $2 AND (l.ends_on IS NULL OR $2 < l.ends_on)
             LEFT JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id
             LEFT JOIN persons gp ON gp.school_id = g.school_id AND gp.id = g.person_id
             WHERE s.school_id = app.current_school_id() AND s.id = $1 AND s.status = 'enrolled'
             ORDER BY l.priority, l.starts_on, g.id",
            &[(&student, Type::UUID), (&req.actor.school.today, Type::DATE)],
        )
        .await?;
    let first = rows.first().ok_or(Refusal::Missing)?;
    let unverified = rows
        .iter()
        .filter(|r| !r.get::<_, bool>(8))
        .filter_map(|r| Some((r.get::<_, Option<Uuid>>(1)?, r.get::<_, Option<String>>(2).unwrap_or_default())))
        .collect();
    let guardians = rows
        .iter()
        .filter(|r| r.get::<_, bool>(8))
        .filter_map(|r| {
            Some(GuardianOption {
                guardian_id: r.get::<_, Option<Uuid>>(1)?,
                name: r.get::<_, Option<String>>(2).unwrap_or_default(),
                relationship: r.get(3),
                priority: r.get(4),
                receives_attendance: r.get(5),
                number_verified: r.get(6),
                app_active: r.get(7),
            })
        })
        .collect();
    Ok(Recipients {
        student_name: first.get(0),
        guardians,
        unverified,
        open_urgent: open_urgent(req, student).await?,
        escalation_minutes: escalation_minutes(&req.tx).await?,
    })
}

/// One pupil of a cancelled session's group (FR-009, FR-012).
#[derive(Clone, Debug)]
pub struct GroupPupil {
    pub student_id: Uuid,
    pub name: String,
    pub excluded: Option<rules::Exclusion>,
    pub recipients: i64,
    pub without_app: i64,
}

/// The group request preview of a session: every enrolled pupil, the exclusion cause and the attendance
/// guardians each would reach. Request handlers only.
pub async fn group_preview(req: &Request<'_>, session: Uuid) -> Result<Vec<GroupPupil>> {
    handler(req)?;
    let rows = req
        .tx
        .query_typed(
            "SELECT st.id, coalesce(p.name_ar, p.name_latin), st.adult_learner, st.date_of_birth, s.session_date,
                    EXISTS (SELECT FROM group_enrolments oe JOIN sessions o ON o.school_id = oe.school_id AND o.group_id = oe.group_id
                            WHERE oe.school_id = st.school_id AND oe.student_id = st.id AND o.id <> s.id
                              AND o.session_date = s.session_date AND o.start_time > s.start_time
                              AND o.status IN ('scheduled', 'changed')
                              AND daterange(oe.starts_on, oe.ends_on) @> s.session_date),
                    (SELECT count(*) FROM guardian_links l WHERE l.school_id = st.school_id AND l.student_id = st.id
                       AND l.verified_at IS NOT NULL AND l.receives_attendance
                       AND l.starts_on <= s.session_date AND (l.ends_on IS NULL OR s.session_date < l.ends_on)),
                    (SELECT count(*) FROM guardian_links l JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id
                       WHERE l.school_id = st.school_id AND l.student_id = st.id
                         AND l.verified_at IS NOT NULL AND l.receives_attendance
                         AND l.starts_on <= s.session_date AND (l.ends_on IS NULL OR s.session_date < l.ends_on)
                         AND NOT EXISTS (SELECT FROM memberships m JOIN inbox_devices d ON d.school_id = m.school_id AND d.membership_id = m.id
                              WHERE m.school_id = g.school_id AND m.person_id = g.person_id AND m.role = 'guardian'
                                AND m.status = 'active' AND d.revoked_at IS NULL AND d.expires_at > now()))
             FROM sessions s
             JOIN group_enrolments e ON e.school_id = s.school_id AND e.group_id = s.group_id
                  AND daterange(e.starts_on, e.ends_on) @> s.session_date
             JOIN students st ON st.school_id = e.school_id AND st.id = e.student_id AND st.status = 'enrolled'
             JOIN persons p ON p.school_id = st.school_id AND p.id = st.person_id
             WHERE s.school_id = app.current_school_id() AND s.id = $1
             ORDER BY coalesce(p.name_ar, p.name_latin), st.id",
            &[(&session, Type::UUID)],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| GroupPupil {
            student_id: r.get(0),
            name: r.get(1),
            excluded: rules::exclusion(r.get(2), Some(r.get(3)), r.get(4), r.get(5)),
            recipients: r.get(6),
            without_app: r.get(7),
        })
        .collect())
}

#[derive(Clone, Debug)]
pub struct GroupSent {
    pub group_id: Uuid,
    pub requests: Vec<(Uuid, Option<DateTime<Utc>>)>,
    pub intents: Vec<Uuid>,
}

/// FR-009 to FR-012, FR-045, FR-054: with a cancellation or after it (FR-057), one urgent request per
/// included pupil for `reason`, set-based whatever the group's size. `None` when no pupil is included.
pub async fn group_send(
    req: &Request<'_>,
    session: Uuid,
    reason: Reason,
    waiting_place: Option<&str>,
    body: &str,
    key: Uuid,
) -> Result<Option<GroupSent>> {
    let place = rules::clean(waiting_place, rules::PLACE_MAX).map_err(|()| Refusal::Invalid("presence_invalid"))?;
    let pupils = group_preview(req, session).await?;
    // FR-008: a pupil with an open urgent request keeps that one and gets no second item.
    let busy: Vec<Uuid> = req
        .tx
        .query_typed(
            "SELECT student_id FROM presence_requests WHERE school_id = app.current_school_id() AND urgent AND state = 'open'",
            &[],
        )
        .await?
        .iter()
        .map(|r| r.get(0))
        .collect();
    let included: Vec<Uuid> = pupils
        .iter()
        .filter(|p| p.excluded.is_none() && !busy.contains(&p.student_id))
        .map(|p| p.student_id)
        .collect();
    if included.is_empty() {
        return Ok(None);
    }
    let excluded = json!(pupils
        .iter()
        .filter_map(|p| p.excluded.map(|e| json!({"studentId": p.student_id, "cause": e.code()})))
        .collect::<Vec<_>>());
    let content = Content {
        title: None,
        body: body.into(),
        selection: Selection::Pupils { ids: included, item: Some(item(true)) },
        flags: Flags::default(),
    };
    let draft = inbox::create_draft(req, derived(key, 1), &content).await?.id;
    let preview = inbox::preview(req, draft).await?;
    // A pupil with no guardian to reach still gets its request, so the office calls (FR-007).
    let notice = inbox::publish_confirmed(req, draft, preview.draft_revision, &preview.audience_digest, derived(key, 2), true)
        .await?;
    let minutes = escalation_minutes(&req.tx).await?;
    let rows = req
        .tx
        .query_typed(
            "WITH grp AS (
                INSERT INTO presence_request_groups (id, school_id, session_id, waiting_place, excluded, created_by)
                VALUES (app.uuid_v7(), app.current_school_id(), $1, $2, $3, app.current_membership_id())
                RETURNING id
            ), written AS (
                INSERT INTO presence_requests (id, school_id, student_id, urgent, reason, waiting_place, group_id, sent_by,
                    next_escalation_at)
                SELECT ci.notice_id, ci.school_id, ci.student_id, true, $6, $2, grp.id,
                       app.current_membership_id(), now() + make_interval(mins => $5::int)
                FROM inbox_child_items ci CROSS JOIN grp
                WHERE ci.school_id = app.current_school_id() AND ci.draft_id = $4
                RETURNING id, next_escalation_at
            ), events AS (
                INSERT INTO presence_request_events (id, school_id, request_id, kind, actor_id, data)
                SELECT app.uuid_v7(), app.current_school_id(), w.id, 'sent', app.current_membership_id(),
                       jsonb_build_object('session', $1::uuid)
                FROM written w
            )
            SELECT (SELECT id FROM grp), w.id, w.next_escalation_at FROM written w",
            &[
                (&session, Type::UUID),
                (&place, Type::TEXT),
                (&excluded, Type::JSONB),
                (&draft, Type::UUID),
                (&i32::from(minutes), Type::INT4),
                (&reason.code(), Type::TEXT),
            ],
        )
        .await?;
    let Some(first) = rows.first() else {
        return Ok(None);
    };
    let requests: Vec<(Uuid, Option<DateTime<Utc>>)> = rows.iter().map(|r| (r.get(1), r.get(2))).collect();
    let intents = inbox::dispatch::publication_intents(req, notice.id).await?;
    Ok(Some(GroupSent { group_id: first.get(0), requests, intents }))
}

#[derive(Clone, Debug)]
pub struct AnswerInput {
    pub kind: AnswerKind,
    pub eta_min: Option<i16>,
    pub other_name: Option<String>,
    pub other_relationship: Option<String>,
    pub slot_id: Option<Uuid>,
    pub proposed_at: Option<DateTime<Utc>>,
    pub source: Source,
}

/// The staff alerts an answer produced (an immediate escalation on «اتصلوا بي»), to announce after commit.
#[derive(Clone, Debug, Default)]
pub struct Answered {
    pub staff_alerts: Vec<Uuid>,
}

/// FR-013 to FR-016, FR-031, FR-033: the guardian's answer; a change is a new row. Re-checks the current
/// link and that the guardian is a recipient, under the request's row lock (FR-015).
pub async fn answer(req: &Request<'_>, request: Uuid, input: AnswerInput) -> Result<Answered> {
    if req.actor.role != domain::Role::Guardian {
        return Err(Refusal::Missing);
    }
    let rows = req
        .tx
        .query_typed(
            "SELECT r.urgent, r.state, r.slot_policy, r.escalation_level, l.guardian_id
             FROM presence_requests r
             JOIN inbox_live_paths p ON p.notice_id = r.id AND p.addressed_role = 'guardian'
                  AND p.person_id = app.current_person_id()
             JOIN guardian_links l ON l.school_id = p.school_id AND l.id = p.guardian_link_id
             WHERE r.school_id = app.current_school_id() AND r.id = $1
             FOR UPDATE OF r",
            &[(&request, Type::UUID)],
        )
        .await?;
    let row = rows.first().ok_or(Refusal::Missing)?;
    let (urgent, state, policy, level, guardian): (bool, String, Option<String>, i16, Uuid) =
        (row.get(0), row.get(1), row.get(2), row.get(3), row.get(4));
    if state != "open" {
        return Err(Refusal::Closed);
    }
    let input = validate_answer(input, urgent, policy.as_deref().and_then(SlotPolicy::parse))?;
    let rows = req
        .tx
        .query_typed(
            "WITH slot AS (
                SELECT id FROM presence_request_slots WHERE school_id = app.current_school_id() AND request_id = $1 AND id = $7
            ), written AS (
                INSERT INTO presence_answers (id, school_id, request_id, guardian_id, kind, eta_min, other_name,
                    other_relationship, slot_id, proposed_at, source, answered_by)
                SELECT app.uuid_v7(), app.current_school_id(), $1, $2, $3, $4, $5, $6, (SELECT id FROM slot), $8, $9,
                       app.current_membership_id()
                WHERE $7::uuid IS NULL OR EXISTS (SELECT FROM slot)
                RETURNING id
            ), event AS (
                INSERT INTO presence_request_events (id, school_id, request_id, kind, actor_id, data)
                SELECT app.uuid_v7(), app.current_school_id(), $1, 'answered', app.current_membership_id(),
                       jsonb_build_object('answer', w.id, 'kind', $3::text)
                FROM written w
            )
            SELECT count(*) FROM written",
            &[
                (&request, Type::UUID),
                (&guardian, Type::UUID),
                (&input.kind.code(), Type::TEXT),
                (&input.eta_min, Type::INT2),
                (&input.other_name, Type::TEXT),
                (&input.other_relationship, Type::TEXT),
                (&input.slot_id, Type::UUID),
                (&input.proposed_at, Type::TIMESTAMPTZ),
                (&input.source.code(), Type::TEXT),
            ],
        )
        .await?;
    if rows[0].get::<_, i64>(0) == 0 {
        return Err(Refusal::Invalid("presence_answer_kind_invalid"));
    }
    let mut answered = Answered::default();
    if urgent {
        if input.kind == AnswerKind::CallMe {
            // FR-027: «اتصلوا بي» escalates at once (level 1 if nobody was alerted yet).
            if level == 0
                && let Some(alert) = escalate(&req.tx, request, 1, None, Some(req)).await?
            {
                answered.staff_alerts.push(alert);
            }
        } else if level == 0 {
            // Someone answered: no "no answer" escalation (FR-027).
            req.tx
                .execute_typed(
                    "UPDATE presence_requests SET next_escalation_at = NULL
                     WHERE school_id = app.current_school_id() AND id = $1 AND escalation_level = 0",
                    &[(&request, Type::UUID)],
                )
                .await?;
        }
        // 037 (2026-12-30): alert the urgent follow-up owner when a guardian says coming or someone_else.
        if matches!(input.kind, AnswerKind::Coming | AnswerKind::SomeoneElse) {
            let owners = req
                .tx
                .query_typed(
                    "SELECT s.urgent_primary_id, op.role::text, s.urgent_backup_id, bp.role::text,
                            (SELECT m.id FROM memberships m WHERE m.school_id = r.school_id AND m.role = 'administrator'
                               AND m.status = 'active' AND daterange(m.starts_on, m.ends_on) @> (now() AT TIME ZONE sc.timezone)::date
                             ORDER BY m.starts_on, m.id LIMIT 1),
                            (SELECT m.id FROM memberships m WHERE m.school_id = r.school_id AND m.role = 'director'
                               AND m.status = 'active' AND daterange(m.starts_on, m.ends_on) @> (now() AT TIME ZONE sc.timezone)::date
                             ORDER BY m.starts_on, m.id LIMIT 1)
                     FROM presence_requests r JOIN schools sc ON sc.id = r.school_id
                     LEFT JOIN inbox_settings s ON s.school_id = r.school_id
                     LEFT JOIN memberships op ON op.school_id = r.school_id AND op.id = s.urgent_primary_id AND op.status = 'active'
                     LEFT JOIN memberships bp ON bp.school_id = r.school_id AND bp.id = s.urgent_backup_id AND bp.status = 'active'
                     WHERE r.school_id = app.current_school_id() AND r.id = $1",
                    &[(&request, Type::UUID)],
                )
                .await?;
            if let Some(o) = owners.first() {
                let staff = |id: Option<Uuid>, role: Option<String>| {
                    Some(rules::Staff { id: id?, role: domain::Role::parse(&role?)? })
                };
                if let Some(target) = rules::escalation_target(
                    1,
                    staff(o.get(0), o.get(1)),
                    staff(o.get(2), o.get(3)),
                    o.get(4),
                    o.get(5),
                ) {
                    let alert_target = crate::staff_alerts::StaffAlertTarget { route: rules::ITEM_TYPE, id: request };
                    let ids = crate::staff_alerts::enqueue_staff_alert(req, &[target], Event::PresenceAnswered, alert_target)
                        .await
                        .map_err(|e| match e {
                            inbox::Refusal::Db(e) => e,
                            _ => crate::Error::Data("presence answer target is not active staff".into()),
                        })?;
                    answered.staff_alerts.extend(ids);
                }
            }
        }
    }
    Ok(answered)
}

fn validate_answer(mut a: AnswerInput, urgent: bool, policy: Option<SlotPolicy>) -> Result<AnswerInput> {
    let bad = Refusal::Invalid("presence_answer_kind_invalid");
    if !a.kind.fits(urgent) {
        return Err(bad);
    }
    a.other_name = rules::clean(a.other_name.as_deref(), rules::NAME_MAX).map_err(|()| Refusal::Invalid("presence_invalid"))?;
    a.other_relationship =
        rules::clean(a.other_relationship.as_deref(), rules::RELATIONSHIP_MAX).map_err(|()| Refusal::Invalid("presence_invalid"))?;
    if a.eta_min.is_some_and(|m| !rules::ETA_MINUTES.contains(&m)) {
        return Err(bad);
    }
    let ok = match a.kind {
        // FR-031: only the lock screen may say "coming" without a time.
        AnswerKind::Coming => (a.eta_min.is_some() || a.source == Source::LockScreen) && a.other_name.is_none(),
        AnswerKind::SomeoneElse => a.eta_min.is_some() && a.other_name.is_some() && a.other_relationship.is_some(),
        AnswerKind::CallMe => a.eta_min.is_none() && a.other_name.is_none(),
        AnswerKind::Slot => a.slot_id.is_some() && a.proposed_at.is_none(),
        AnswerKind::Propose => policy.is_some_and(SlotPolicy::allows_proposal) && a.proposed_at.is_some() && a.slot_id.is_none(),
    };
    if !ok || (a.kind != AnswerKind::SomeoneElse && a.other_relationship.is_some()) {
        return Err(bad);
    }
    if !matches!(a.kind, AnswerKind::Slot) {
        a.slot_id = None;
    }
    Ok(a)
}

/// 005 reminder machinery for one alert to some recipients of the request's notice: the intent names its
/// 037 inventory row (decision 4). `targets` selects recipient ids; an empty selection writes nothing.
async fn alert(
    tx: &tokio_postgres::Transaction<'_>,
    request: Uuid,
    event: Event,
    targets_sql: &str,
    actor: Option<Uuid>,
) -> crate::Result<Option<Uuid>> {
    let sql = format!(
        "WITH req AS (
            SELECT r.id, r.sent_by, (SELECT max(v.sequence) FROM inbox_notice_revisions v
                                     WHERE v.school_id = r.school_id AND v.notice_id = r.id) AS sequence,
                   (SELECT v.ack_epoch FROM inbox_notice_revisions v WHERE v.school_id = r.school_id AND v.notice_id = r.id
                    ORDER BY v.sequence DESC LIMIT 1) AS ack_epoch
            FROM presence_requests r WHERE r.school_id = app.current_school_id() AND r.id = $1
        ), targets AS ({targets_sql}),
        reminder AS (
            INSERT INTO inbox_reminders (id, school_id, notice_id, ack_epoch, actor_id)
            SELECT app.uuid_v7(), app.current_school_id(), req.id, req.ack_epoch, coalesce($3, req.sent_by)
            FROM req WHERE EXISTS (SELECT FROM targets)
            RETURNING id, notice_id
        ), written_targets AS (
            INSERT INTO inbox_reminder_targets (id, school_id, reminder_id, recipient_id, notice_id)
            SELECT app.uuid_v7(), app.current_school_id(), m.id, t.id, m.notice_id FROM reminder m CROSS JOIN targets t
        )
        INSERT INTO inbox_alert_intents (id, school_id, notice_id, revision, kind, reminder_id, event, category, actor_id)
        SELECT app.uuid_v7(), app.current_school_id(), m.notice_id, req.sequence, 'reminder', m.id, $2,
               $4, $3
        FROM reminder m CROSS JOIN req
        RETURNING id"
    );
    let rows = tx
        .query_typed(
            &sql,
            &[
                (&request, Type::UUID),
                (&event.code(), Type::TEXT),
                (&actor, Type::UUID),
                (&event.category().code(), Type::TEXT),
            ],
        )
        .await?;
    Ok(rows.first().map(|r| r.get(0)))
}

/// Guardian recipients whose path is still live, optionally only those with no answer.
fn guardian_targets(unanswered_only: bool) -> String {
    format!(
        "SELECT DISTINCT rc.id FROM inbox_recipients rc JOIN req ON rc.notice_id = req.id
         JOIN inbox_live_paths p ON p.recipient_id = rc.id
         JOIN guardian_links l ON l.school_id = p.school_id AND l.id = p.guardian_link_id
         WHERE rc.school_id = app.current_school_id() AND rc.addressed_role = 'guardian'{}",
        if unanswered_only {
            " AND NOT EXISTS (SELECT FROM presence_answers a WHERE a.school_id = rc.school_id AND a.request_id = req.id
                                AND a.guardian_id = l.guardian_id)"
        } else {
            ""
        }
    )
}

/// The notification category of the alerts of the request `r` (037 FR-017), in SQL.
const ALERT_CATEGORY: &str = "CASE WHEN r.urgent THEN 'urgent_presence_requests' ELSE 'school_notices' END";

/// What a reminder did: the guardians it can reach, and those the office must call (FR-065).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Reminded {
    pub reminded: i64,
    pub unreachable: i64,
}

/// 005 FR-019: remind the recipients who have not answered. Everyone waiting is a target, since email or a device
/// may still come (050); nothing is written when none can be reached now (FR-065).
pub async fn remind(req: &Request<'_>, request: Uuid) -> Result<(Option<Uuid>, Reminded)> {
    handler(req)?;
    let (urgent, state) = lock(req, request).await?;
    if state != "open" {
        return Err(Refusal::Closed);
    }
    let event = if urgent { Event::UrgentRequestReminded } else { Event::RequestReminded };
    let targets = guardian_targets(true);
    let sql = format!(
        "WITH req AS (SELECT $1::uuid AS id), targets AS ({targets}), counted AS (
            SELECT EXISTS (SELECT FROM memberships m JOIN inbox_devices d ON d.school_id = m.school_id AND d.membership_id = m.id
                             WHERE m.school_id = rc.school_id AND m.person_id = rc.person_id AND m.role = 'guardian'
                               AND m.status = 'active' AND d.revoked_at IS NULL AND d.expires_at > now())
                   OR app.guardian_gets_email(rc.person_id, (SELECT {ALERT_CATEGORY} FROM presence_requests r
                        WHERE r.school_id = rc.school_id AND r.id = $1)) AS reachable
            FROM targets t JOIN inbox_recipients rc ON rc.school_id = app.current_school_id() AND rc.id = t.id
         ) SELECT count(*) FILTER (WHERE reachable), count(*) FILTER (WHERE NOT reachable) FROM counted"
    );
    let counts = req.tx.query_typed(&sql, &[(&request, Type::UUID)]).await?;
    let told = Reminded { reminded: counts[0].get(0), unreachable: counts[0].get(1) };
    if told.reminded == 0 {
        return Ok((None, told));
    }
    let intent = alert(&req.tx, request, event, &targets, Some(req.actor.membership_id)).await?;
    event_row(&req.tx, request, "reminded", Some(req.actor.membership_id), json!({"count": told.reminded})).await?;
    Ok((intent, told))
}

async fn event_row(
    tx: &tokio_postgres::Transaction<'_>,
    request: Uuid,
    kind: &str,
    actor: Option<Uuid>,
    data: serde_json::Value,
) -> crate::Result<()> {
    tx.execute_typed(
        "INSERT INTO presence_request_events (id, school_id, request_id, kind, actor_id, data)
         VALUES (app.uuid_v7(), app.current_school_id(), $1, $2, $3, $4)",
        &[(&request, Type::UUID), (&kind, Type::TEXT), (&actor, Type::UUID), (&data, Type::JSONB)],
    )
    .await?;
    Ok(())
}

/// Locks an office-visible request: (urgent, state).
async fn lock(req: &Request<'_>, request: Uuid) -> Result<(bool, String)> {
    let rows = req
        .tx
        .query_typed(
            "SELECT urgent, state FROM presence_requests WHERE school_id = app.current_school_id() AND id = $1 FOR UPDATE",
            &[(&request, Type::UUID)],
        )
        .await?;
    let r = rows.first().ok_or(Refusal::Missing)?;
    Ok((r.get(0), r.get(1)))
}

/// Leaves `open` (hand-over, close, cancel): state, event, and the 005 item closes (FR-018).
async fn finish(req: &Request<'_>, request: Uuid, t: Transition, data: serde_json::Value) -> Result<()> {
    let (urgent, state) = lock(req, request).await?;
    let from = rules::State::parse(&state).ok_or(Refusal::Missing)?;
    let to = rules::transition(from, urgent, t).ok_or(if from == rules::State::Open {
        Refusal::Invalid("presence_invalid")
    } else {
        Refusal::Closed
    })?;
    req.tx
        .execute_typed(
            "UPDATE presence_requests SET state = $2, next_escalation_at = NULL
             WHERE school_id = app.current_school_id() AND id = $1",
            &[(&request, Type::UUID), (&to.code(), Type::TEXT)],
        )
        .await?;
    let kind = match t {
        Transition::HandOver => "handed_over",
        Transition::Close => "closed",
        Transition::Cancel => "cancelled",
    };
    event_row(&req.tx, request, kind, Some(req.actor.membership_id), data).await?;
    inbox::close_child_item(req, request).await?;
    Ok(())
}

#[derive(Clone, Debug)]
pub struct HandoverInput {
    pub kind: CollectorKind,
    pub guardian_id: Option<Uuid>,
    pub name: Option<String>,
    pub relationship: Option<String>,
}

/// FR-025: who collected the pupil; closes the request.
pub async fn hand_over(req: &Request<'_>, request: Uuid, input: HandoverInput) -> Result<()> {
    handler(req)?;
    let bad = |()| Refusal::Invalid("presence_invalid");
    let mut name = rules::clean(input.name.as_deref(), rules::NAME_MAX).map_err(bad)?;
    let mut relationship = rules::clean(input.relationship.as_deref(), rules::RELATIONSHIP_MAX).map_err(bad)?;
    let guardian = match input.kind {
        CollectorKind::Guardian => {
            let g = input.guardian_id.ok_or(Refusal::Invalid("presence_invalid"))?;
            // A guardian linked to the pupil (any link, verified at the desk).
            let ok = req
                .tx
                .query_typed(
                    "SELECT FROM presence_requests r JOIN guardian_links l ON l.school_id = r.school_id
                       AND l.student_id = r.student_id AND l.guardian_id = $2
                     WHERE r.school_id = app.current_school_id() AND r.id = $1",
                    &[(&request, Type::UUID), (&g, Type::UUID)],
                )
                .await?;
            if ok.is_empty() {
                return Err(Refusal::Invalid("presence_invalid"));
            }
            name = None;
            relationship = None;
            Some(g)
        }
        CollectorKind::NamedPerson => {
            if name.is_none() {
                // The person named in the latest «سيأتي شخص آخر».
                let rows = req
                    .tx
                    .query_typed(
                        "SELECT other_name, other_relationship FROM presence_answers
                         WHERE school_id = app.current_school_id() AND request_id = $1 AND kind = 'someone_else'
                         ORDER BY created_at DESC, id DESC LIMIT 1",
                        &[(&request, Type::UUID)],
                    )
                    .await?;
                let r = rows.first().ok_or(Refusal::Invalid("presence_invalid"))?;
                name = r.get(0);
                relationship = relationship.or(r.get(1));
            }
            None
        }
        CollectorKind::Other => {
            if name.is_none() {
                return Err(Refusal::Invalid("presence_invalid"));
            }
            None
        }
    };
    finish(req, request, Transition::HandOver, json!({})).await?;
    req.tx
        .execute_typed(
            "INSERT INTO presence_handovers (id, school_id, request_id, collector_kind, guardian_id, collector_name,
                collector_relationship, recorded_by)
             VALUES (app.uuid_v7(), app.current_school_id(), $1, $2, $3, $4, $5, app.current_membership_id())",
            &[
                (&request, Type::UUID),
                (&input.kind.code(), Type::TEXT),
                (&guardian, Type::UUID),
                (&name, Type::TEXT),
                (&relationship, Type::TEXT),
            ],
        )
        .await?;
    Ok(())
}

/// FR-026: cancel with a reason; an urgent request tells its guardians (037 FR-017). Returns the intent.
pub async fn cancel(req: &Request<'_>, request: Uuid, reason: &str) -> Result<Option<Uuid>> {
    handler(req)?;
    let reason = rules::clean(Some(reason), rules::NOTE_MAX)
        .map_err(|()| Refusal::Invalid("presence_invalid"))?
        .ok_or(Refusal::Invalid("presence_invalid"))?;
    let (urgent, _) = lock(req, request).await?;
    finish(req, request, Transition::Cancel, json!({"reason": reason})).await?;
    if urgent {
        return Ok(alert(&req.tx, request, Event::UrgentRequestCancelled, &guardian_targets(false), Some(req.actor.membership_id))
            .await?);
    }
    Ok(None)
}

/// FR-026: close a settled non-urgent request.
pub async fn close(req: &Request<'_>, request: Uuid) -> Result<()> {
    handler(req)?;
    finish(req, request, Transition::Close, json!({})).await
}

/// FR-025: a print of the group's collection list is recorded on each of its requests.
pub async fn printed(req: &Request<'_>, group: Uuid) -> Result<()> {
    handler(req)?;
    req.tx
        .execute_typed(
            "INSERT INTO presence_request_events (id, school_id, request_id, kind, actor_id)
             SELECT app.uuid_v7(), school_id, id, 'printed', app.current_membership_id()
             FROM presence_requests WHERE school_id = app.current_school_id() AND group_id = $1",
            &[(&group, Type::UUID)],
        )
        .await?;
    Ok(())
}

/// FR-027: alerts the level's target (owner, backup, else an administrator then the director) through the
/// staff alert carrier (`urgent_request_escalated`, route `presence_request`). Returns the alert id.
/// Idempotent per level. `due` re-checks the trigger: `Some(now)` for a timed check (nobody answered at
/// level 1, no call logged at level 2), `None` for «اتصلوا بي».
async fn escalate(
    tx: &tokio_postgres::Transaction<'_>,
    request: Uuid,
    level: i16,
    due: Option<DateTime<Utc>>,
    // The guardian whose «اتصلوا بي» raised it (the alert's actor); `None` for the system.
    by: Option<&Request<'_>>,
) -> crate::Result<Option<Uuid>> {
    let rows = tx
        .query_typed(
            "SELECT r.state = 'open' AND r.urgent AND r.escalation_level < $2
                    AND ($3::timestamptz IS NULL OR (r.next_escalation_at IS NOT NULL AND r.next_escalation_at <= $3))
                    AND NOT EXISTS (SELECT FROM family_contact_attempts f WHERE f.school_id = r.school_id
                                      AND f.presence_request_id = r.id)
                    AND ($2 > 1 OR $3::timestamptz IS NULL OR NOT EXISTS (
                        SELECT FROM presence_answers a WHERE a.school_id = r.school_id AND a.request_id = r.id
                          AND a.kind <> 'call_me')),
                    s.urgent_primary_id, op.role::text, s.urgent_backup_id, bp.role::text,
                    (SELECT m.id FROM memberships m WHERE m.school_id = r.school_id AND m.role = 'administrator'
                       AND m.status = 'active' AND daterange(m.starts_on, m.ends_on) @> (now() AT TIME ZONE sc.timezone)::date
                     ORDER BY m.starts_on, m.id LIMIT 1),
                    (SELECT m.id FROM memberships m WHERE m.school_id = r.school_id AND m.role = 'director'
                       AND m.status = 'active' AND daterange(m.starts_on, m.ends_on) @> (now() AT TIME ZONE sc.timezone)::date
                     ORDER BY m.starts_on, m.id LIMIT 1),
                    coalesce(s.presence_escalation_minutes, 10::int2)
             FROM presence_requests r JOIN schools sc ON sc.id = r.school_id
             LEFT JOIN inbox_settings s ON s.school_id = r.school_id
             LEFT JOIN memberships op ON op.school_id = r.school_id AND op.id = s.urgent_primary_id AND op.status = 'active'
             LEFT JOIN memberships bp ON bp.school_id = r.school_id AND bp.id = s.urgent_backup_id AND bp.status = 'active'
             WHERE r.school_id = app.current_school_id() AND r.id = $1
             FOR UPDATE OF r",
            &[(&request, Type::UUID), (&level, Type::INT2), (&due, Type::TIMESTAMPTZ)],
        )
        .await?;
    let Some(r) = rows.first() else { return Ok(None) };
    if !r.get::<_, bool>(0) {
        return Ok(None);
    }
    let staff = |id: Option<Uuid>, role: Option<String>| {
        Some(rules::Staff { id: id?, role: domain::Role::parse(&role?)? })
    };
    let target = rules::escalation_target(
        u8::try_from(level).unwrap_or(1),
        staff(r.get(1), r.get(2)),
        staff(r.get(3), r.get(4)),
        r.get(5),
        r.get(6),
    );
    let minutes: i16 = r.get(7);
    tx.execute_typed(
        "UPDATE presence_requests SET escalation_level = $2,
                next_escalation_at = CASE WHEN $2 < 2 THEN now() + make_interval(mins => $3::int) END
         WHERE school_id = app.current_school_id() AND id = $1",
        &[(&request, Type::UUID), (&level, Type::INT2), (&i32::from(minutes), Type::INT4)],
    )
    .await?;
    let inserted = tx
        .query_typed(
            "INSERT INTO presence_request_events (id, school_id, request_id, kind, level, data)
             VALUES (app.uuid_v7(), app.current_school_id(), $1, 'escalated', $2,
                     jsonb_build_object('target', $3::uuid, 'callMe', $4::boolean))
             ON CONFLICT DO NOTHING RETURNING id",
            &[(&request, Type::UUID), (&level, Type::INT2), (&target, Type::UUID), (&due.is_none(), Type::BOOL)],
        )
        .await?;
    let (Some(target), Some(event)) = (target, inserted.first()) else { return Ok(None) };
    crate::notification_center::project(
        tx, &[target], crate::notification_center::Kind::PresenceEscalation, event.try_get(0)?, &[request],
    ).await?;
    // The foundation's staff alert carrier (037 T052): a push to the target only, never in الرسائل.
    let alert_target = crate::staff_alerts::StaffAlertTarget { route: rules::ITEM_TYPE, id: request };
    let ids = match by {
        Some(req) => crate::staff_alerts::enqueue_staff_alert(req, &[target], Event::UrgentRequestEscalated, alert_target).await,
        None => crate::staff_alerts::enqueue_system_staff_alert(tx, &[target], Event::UrgentRequestEscalated, alert_target).await,
    }
    .map_err(|e| match e {
        inbox::Refusal::Db(e) => e,
        _ => crate::Error::Data("escalation target is not active staff".into()),
    })?;
    Ok(ids.first().copied())
}

/// R6: the delayed queue message's check, in the school's job context. Returns the staff alert.
pub async fn escalate_check(job: &Job<'_>, request: Uuid, level: i16, now: DateTime<Utc>) -> crate::Result<Option<Uuid>> {
    escalate(&job.tx, request, level, Some(now), None).await
}

/// R6 backstop: requests whose escalation is overdue by more than two minutes. Returns
/// `(request, staff alert)` for each escalation written.
pub async fn escalate_overdue(job: &Job<'_>, now: DateTime<Utc>) -> crate::Result<Vec<(Uuid, Uuid)>> {
    let rows = job
        .tx
        .query_typed(
            "SELECT id, escalation_level + 1 FROM presence_requests
             WHERE school_id = app.current_school_id() AND state = 'open' AND urgent
               AND next_escalation_at < $1 - interval '2 minutes' AND escalation_level < 2
             ORDER BY next_escalation_at LIMIT 20",
            &[(&now, Type::TIMESTAMPTZ)],
        )
        .await?;
    let mut done = Vec::new();
    for r in &rows {
        let (id, level): (Uuid, i32) = (r.get(0), r.get(1));
        match escalate(&job.tx, id, i16::try_from(level).unwrap_or(2), Some(now), None).await? {
            Some(alert) => done.push((id, alert)),
            None => {
                // Nothing to alert (answered or called): stop the schedule so the sweep does not retry.
                job.tx
                    .execute_typed(
                        "UPDATE presence_requests SET next_escalation_at = NULL
                         WHERE school_id = app.current_school_id() AND id = $1 AND state = 'open'
                           AND next_escalation_at < $2 - interval '2 minutes'",
                        &[(&id, Type::UUID), (&now, Type::TIMESTAMPTZ)],
                    )
                    .await?;
            }
        }
    }
    Ok(done)
}

/// R4 (gate G2): replaces the medical label of requests closed more than [`rules::MEDICAL_LABEL_DAYS`]
/// days ago, with an event. Returns how many.
pub async fn retention(job: &Job<'_>, now: DateTime<Utc>) -> crate::Result<u64> {
    let rows = job
        .tx
        .query_typed(
            "WITH due AS (
                SELECT r.id FROM presence_requests r
                WHERE r.school_id = app.current_school_id() AND r.reason = 'medical_emergency' AND r.state <> 'open'
                  AND (SELECT max(e.at) FROM presence_request_events e WHERE e.school_id = r.school_id AND e.request_id = r.id
                         AND e.kind IN ('handed_over', 'cancelled', 'closed')) < $1 - make_interval(days => $2::int)
                LIMIT 200
            ), changed AS (
                UPDATE presence_requests r SET reason = 'urgent_reason_removed' FROM due
                WHERE r.school_id = app.current_school_id() AND r.id = due.id RETURNING r.id
            ), events AS (
                INSERT INTO presence_request_events (id, school_id, request_id, kind)
                SELECT app.uuid_v7(), app.current_school_id(), id, 'reason_removed' FROM changed
            )
            SELECT count(*) FROM changed",
            &[(&now, Type::TIMESTAMPTZ), (&rules::MEDICAL_LABEL_DAYS, Type::INT4)],
        )
        .await?;
    Ok(rows[0].get::<_, i64>(0).try_into().unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(kind: AnswerKind) -> AnswerInput {
        AnswerInput {
            kind,
            eta_min: None,
            other_name: None,
            other_relationship: None,
            slot_id: None,
            proposed_at: None,
            source: Source::App,
        }
    }

    #[test]
    fn answers_are_checked_against_the_request() {
        let mut coming = answer(AnswerKind::Coming);
        assert!(validate_answer(coming.clone(), true, None).is_err(), "coming needs a time in the app");
        coming.source = Source::LockScreen;
        assert!(validate_answer(coming.clone(), true, None).is_ok(), "FR-031");
        coming.eta_min = Some(20);
        assert!(validate_answer(coming, true, None).is_err());
        let mut other = answer(AnswerKind::SomeoneElse);
        other.eta_min = Some(30);
        other.other_name = Some(" يوسف بلقاسم ".into());
        assert!(validate_answer(other.clone(), true, None).is_err(), "relationship required");
        other.other_relationship = Some("العم".into());
        assert_eq!(validate_answer(other, true, None).unwrap().other_name.as_deref(), Some("يوسف بلقاسم"));
        assert!(validate_answer(answer(AnswerKind::CallMe), false, None).is_err());
        let mut propose = answer(AnswerKind::Propose);
        propose.proposed_at = Some(Utc::now());
        assert!(validate_answer(propose.clone(), false, Some(SlotPolicy::Slots)).is_err());
        assert!(validate_answer(propose, false, Some(SlotPolicy::SlotsOrPropose)).is_ok());
    }

    fn urgent() -> SendInput {
        SendInput {
            urgent: true,
            reason: Some(Reason::MedicalEmergency),
            note: Some("  ".into()),
            waiting_place: None,
            subject: None,
            message: None,
            slot_policy: None,
            slots: vec![],
            reply_by: None,
            guardians: vec![],
            confirm_no_recipient: false,
        }
    }

    #[test]
    fn send_input_rules() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 20).unwrap();
        assert_eq!(urgent().validate(today).unwrap().note, None);
        let mut removed = urgent();
        removed.reason = Some(Reason::Removed);
        assert!(removed.validate(today).is_err());
        let mut no_reason = urgent();
        no_reason.reason = None;
        assert!(matches!(no_reason.validate(today), Err(Refusal::Invalid("presence_reason_required"))));
        let meeting = SendInput {
            urgent: false,
            reason: None,
            note: None,
            subject: Some("حفظ إلياس".into()),
            message: Some("نودّ لقاءكم".into()),
            slot_policy: Some(SlotPolicy::Slots),
            slots: (0..3)
                .map(|i| SlotInput { starts_at: Utc::now() + chrono::Duration::days(i + 1), duration_min: 20 })
                .collect(),
            reply_by: Some(today),
            ..urgent()
        };
        assert!(meeting.clone().validate(today).is_ok());
        let mut six = meeting.clone();
        six.slots = (0..6).map(|i| SlotInput { starts_at: Utc::now() + chrono::Duration::days(i), duration_min: 20 }).collect();
        assert!(six.validate(today).is_err());
        let mut none = meeting;
        none.slots.clear();
        assert!(none.clone().validate(today).is_err());
        none.slot_policy = Some(SlotPolicy::GuardianProposes);
        assert!(none.validate(today).is_ok());
    }
}
