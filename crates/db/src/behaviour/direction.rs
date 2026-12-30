//! The note detail and the direction's actions (FR-019 to FR-023): acknowledge, follow-up, a call
//! linked to the note, forward to guardians, and the direction↔author staff thread. Each action is
//! an event with actor and time and an audit row without text (FR-030).

use chrono::{DateTime, NaiveDate, Utc};
use tokio_postgres::types::Type;
use uuid::Uuid;

use domain::behaviour::{REASON_MAX, STAFF_MESSAGE_MAX, required_text};

use super::{Event, NoteRow, Refusal, StaffMessage, Version, audit, author_may_change, kind_of, note};
use crate::context::Request;

#[derive(Clone, Debug)]
pub struct Detail {
    pub row: NoteRow,
    /// Oldest first.
    pub versions: Vec<Version>,
    /// Oldest first.
    pub events: Vec<Event>,
    pub messages: Vec<StaffMessage>,
    /// The author may still correct (FR-027).
    pub may_correct: bool,
    /// The author within the window, or a director while not withdrawn (FR-029).
    pub may_withdraw: bool,
    /// The caller holds the Director role (the direction's actions, FR-019).
    pub direction: bool,
}

fn is_director(req: &Request<'_>) -> bool {
    req.actor.role == domain::Role::Director
}

fn director_only(req: &Request<'_>) -> Result<(), Refusal> {
    if is_director(req) { Ok(()) } else { Err(Refusal::Forbidden) }
}

/// A note with its history, as the director or the author reads it; opening records a read
/// (`behaviour_note_reads`, FR-030). `record_read` is false for a read that must change nothing.
pub async fn detail(req: &Request<'_>, id: Uuid, record_read: bool) -> Result<Detail, Refusal> {
    let row = note(req, id).await?;
    if record_read {
        req.tx
            .execute_typed(
                "INSERT INTO behaviour_note_reads (school_id, note_id, membership_id)
                 VALUES (app.current_school_id(), $1, app.current_membership_id())",
                &[(&id, Type::UUID)],
            )
            .await?;
    }
    let versions = req
        .tx
        .query_typed(
            "SELECT v.version, v.kind::text AS kind, v.motives, v.body, v.reason, v.at, coalesce(p.name_ar, p.name_latin) AS actor
             FROM behaviour_note_versions v
             JOIN memberships m ON m.school_id = v.school_id AND m.id = v.actor_membership_id
             JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id
             WHERE v.school_id = app.current_school_id() AND v.note_id = $1 ORDER BY v.version",
            &[(&id, Type::UUID)],
        )
        .await?
        .iter()
        .map(|r| {
            Ok(Version {
                version: r.get("version"),
                kind: kind_of(r.get("kind"))?,
                motives: r.get("motives"),
                body: r.get("body"),
                reason: r.get("reason"),
                actor_name: r.get("actor"),
                at: r.get("at"),
            })
        })
        .collect::<Result<Vec<_>, crate::Error>>()?;
    let events = req
        .tx
        .query_typed(
            "SELECT e.kind::text AS kind, e.at, e.reason, e.direction_word, e.ack_requested, e.follow_up_on,
                    coalesce(p.name_ar, p.name_latin) AS actor, p.form_of_address AS actor_form, c.outcome::text AS outcome, c.note AS call_note
             FROM behaviour_note_events e
             JOIN memberships m ON m.school_id = e.school_id AND m.id = e.actor_membership_id
             JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id
             LEFT JOIN family_contact_attempts c ON c.school_id = e.school_id AND c.id = e.contact_attempt_id
             WHERE e.school_id = app.current_school_id() AND e.note_id = $1 ORDER BY e.at, e.id",
            &[(&id, Type::UUID)],
        )
        .await?
        .iter()
        .map(|r| Event {
            kind: r.get("kind"),
            actor_name: r.get("actor"),
            actor_form: r.get("actor_form"),
            at: r.get("at"),
            reason: r.get("reason"),
            direction_word: r.get("direction_word"),
            ack_requested: r.get("ack_requested"),
            follow_up_on: r.get("follow_up_on"),
            call_outcome: r.get("outcome"),
            call_note: r.get("call_note"),
        })
        .collect();
    let messages = staff_messages(req, id).await?;
    let may_correct = author_may_change(req, &row).await?;
    let may_withdraw = !row.withdrawn && (is_director(req) || may_correct);
    Ok(Detail { row, versions, events, messages, may_correct, may_withdraw, direction: is_director(req) })
}

async fn insert_event(
    req: &Request<'_>,
    id: Uuid,
    kind: &str,
    fields: (Option<&str>, Option<&str>, Option<bool>, Option<NaiveDate>, Option<Uuid>),
) -> Result<bool, Refusal> {
    let (reason, word, ack, on, attempt) = fields;
    let n = req
        .tx
        .execute_typed(
            "INSERT INTO behaviour_note_events (id, school_id, note_id, kind, actor_membership_id, reason, direction_word,
                                                ack_requested, follow_up_on, contact_attempt_id)
             VALUES (app.uuid_v7(), app.current_school_id(), $1, $2::text::behaviour_event_kind, app.current_membership_id(),
                     $3, $4, $5, $6, $7)
             ON CONFLICT DO NOTHING",
            &[
                (&id, Type::UUID),
                (&kind, Type::TEXT),
                (&reason, Type::TEXT),
                (&word, Type::TEXT),
                (&ack, Type::BOOL),
                (&on, Type::DATE),
                (&attempt, Type::UUID),
            ],
        )
        .await?;
    Ok(n == 1)
}

pub(crate) async fn event(req: &Request<'_>, row: &NoteRow, kind: &str, fields: (Option<&str>, Option<&str>, Option<bool>, Option<NaiveDate>, Option<Uuid>)) -> Result<bool, Refusal> {
    if row.withdrawn {
        return Err(Refusal::Withdrawn);
    }
    let fresh = insert_event(req, row.id, kind, fields).await?;
    if fresh {
        audit(req, &format!("behaviour_note.{kind}"), row.id, row.pupil.id).await?;
    }
    Ok(fresh)
}

/// FR-020: the author sees «اطّلعت المديرة». Two directors at once record one acknowledgement;
/// returns whether this call recorded it (the author is pushed only then).
pub async fn acknowledge(req: &Request<'_>, id: Uuid) -> Result<bool, Refusal> {
    director_only(req)?;
    let row = note(req, id).await?;
    let fresh = event(req, &row, "direction_acknowledged", (None, None, None, None, None)).await?;
    if fresh {
        let to = super::alerts::author(req, &row).await?;
        super::alerts::enqueue(req, &to, domain::notifications::Event::NoteAnsweredToAuthor, row.id).await?;
    }
    Ok(fresh)
}

/// What a director does with a follow-up (FR-023, FR-045).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FollowUp {
    On(NaiveDate),
    /// It happened.
    Done,
    /// It is called off.
    Clear,
}

/// FR-023, FR-045: set, close or cancel the follow-up. Closing or cancelling one that is not set changes nothing.
/// Notifies nobody.
pub async fn set_follow_up(req: &Request<'_>, id: Uuid, change: FollowUp) -> Result<(), Refusal> {
    director_only(req)?;
    let row = note(req, id).await?;
    let (kind, day) = match change {
        FollowUp::On(day) => ("follow_up_set", Some(day)),
        _ if row.follow_up_on.is_none() => return Ok(()),
        FollowUp::Done => ("follow_up_done", None),
        FollowUp::Clear => ("follow_up_cleared", None),
    };
    event(req, &row, kind, (None, None, None, day, None)).await?;
    Ok(())
}

/// FR-022: a call to a guardian of the pupil, with its 004 outcome, linked to the note. Needs the
/// contact permission (002 FR-012). `client_id` makes a retry return the same attempt.
pub async fn record_call(
    req: &Request<'_>,
    id: Uuid,
    client_id: Uuid,
    guardian: Uuid,
    outcome: &str,
    call_note: Option<&str>,
    now: DateTime<Utc>,
) -> Result<(), Refusal> {
    director_only(req)?;
    if !req.actor.has_permission(domain::Permission::ContactVisibility) {
        return Err(Refusal::Forbidden);
    }
    let row = note(req, id).await?;
    if row.withdrawn {
        return Err(Refusal::Withdrawn);
    }
    let input = crate::contact::StartAttemptInput {
        client_id,
        student_id: row.pupil.id,
        guardian_id: guardian,
        attendance_mark_id: None,
        presence_request_id: None,
        purpose: "other",
        outcome: Some(outcome),
        note: call_note,
        on: req.actor.school.today,
        now,
    };
    let started = crate::contact::start_attempt(req, &input).await.map_err(|e| match e {
        crate::contact::Refusal::Db(e) => Refusal::Db(e),
        crate::contact::Refusal::NotFound => Refusal::Missing,
        _ => Refusal::Invalid("outcome"),
    })?;
    event(req, &row, "called", (None, None, None, None, Some(started.attempt.id))).await?;
    Ok(())
}

/// The direction↔author thread (FR-017, FR-020), oldest first.
pub async fn staff_messages(req: &Request<'_>, id: Uuid) -> Result<Vec<StaffMessage>, Refusal> {
    Ok(req
        .tx
        .query_typed(
            "SELECT s.id, s.sender_membership_id, coalesce(p.name_ar, p.name_latin) AS sender, s.body, s.at
             FROM behaviour_note_staff_messages s
             JOIN memberships m ON m.school_id = s.school_id AND m.id = s.sender_membership_id
             JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id
             WHERE s.school_id = app.current_school_id() AND s.note_id = $1 ORDER BY s.at, s.id",
            &[(&id, Type::UUID)],
        )
        .await?
        .iter()
        .map(|r| StaffMessage {
            id: r.get("id"),
            sender_membership_id: r.get("sender_membership_id"),
            sender_name: r.get("sender"),
            body: r.get("body"),
            at: r.get("at"),
        })
        .collect())
}

/// A message in the staff thread, by the author or a director. `id` is the client's (a retry
/// returns the stored message).
pub async fn send_staff_message(req: &Request<'_>, note_id: Uuid, id: Uuid, text: &str) -> Result<StaffMessage, Refusal> {
    let row = note(req, note_id).await?;
    if !(is_director(req) || row.author_membership_id == req.actor.membership_id) {
        return Err(Refusal::Forbidden);
    }
    let body = required_text(Some(text), STAFF_MESSAGE_MAX).ok_or(Refusal::Invalid("text"))?;
    let written = req.tx
        .execute_typed(
            "INSERT INTO behaviour_note_staff_messages (id, school_id, note_id, sender_membership_id, body)
             VALUES ($1, app.current_school_id(), $2, app.current_membership_id(), $3) ON CONFLICT DO NOTHING",
            &[(&id, Type::UUID), (&note_id, Type::UUID), (&body, Type::TEXT)],
        )
        .await?;
    // FR-035: the other side of the staff thread, never the actor.
    if written == 1 {
        let (to, event) = if row.author_membership_id == req.actor.membership_id {
            (super::alerts::directors(req).await?, domain::notifications::Event::NoteToDirection)
        } else {
            (super::alerts::author(req, &row).await?, domain::notifications::Event::NoteAnsweredToAuthor)
        };
        if !to.is_empty() {
            super::alerts::enqueue(req, &to, event, row.id).await?;
        }
    }
    staff_messages(req, note_id)
        .await?
        .into_iter()
        .find(|m| m.id == id && m.sender_membership_id == req.actor.membership_id)
        .ok_or(Refusal::Invalid("id"))
}

/// A guardian the director may tick when forwarding (005 FR-030): name and relationship only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForwardGuardian {
    pub guardian_id: Uuid,
    pub name: String,
    pub relationship: String,
}

/// The guardians a forward would reach, all ticked by default (FR-021). Refused for a note already
/// with the family, or withdrawn.
pub async fn forward_preview(req: &Request<'_>, id: Uuid) -> Result<(NoteRow, Vec<ForwardGuardian>), Refusal> {
    director_only(req)?;
    let row = note(req, id).await?;
    if row.withdrawn {
        return Err(Refusal::Withdrawn);
    }
    if row.notice_id.is_some() || row.forwarded {
        return Err(Refusal::Invalid("already_sent"));
    }
    let guardians = req
        .tx
        .query_typed(
            "SELECT DISTINCT ON (g.id) g.id, coalesce(p.name_ar, p.name_latin) AS name, l.relationship::text AS relationship
             FROM guardian_links l
             JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id
             JOIN persons p ON p.school_id = g.school_id AND p.id = g.person_id
             WHERE l.school_id = app.current_school_id() AND l.student_id = $1 AND l.verified_at IS NOT NULL
               AND l.starts_on <= $2 AND (l.ends_on IS NULL OR $2 < l.ends_on)
             ORDER BY g.id",
            &[(&row.pupil.id, Type::UUID), (&req.actor.school.today, Type::DATE)],
        )
        .await?
        .iter()
        .map(|r| ForwardGuardian { guardian_id: r.get("id"), name: r.get("name"), relationship: r.get("relationship") })
        .collect();
    Ok((row, guardians))
}

pub struct Forward<'a> {
    /// The guardians ticked (at least one); the others are unticked on the 005 draft.
    pub guardian_ids: &'a [Uuid],
    pub direction_word: Option<&'a str>,
    pub ack_requested: bool,
    pub draft_key: Uuid,
    pub publish_key: Uuid,
    pub item_body: &'a str,
}

/// FR-021: the author's words unchanged go to the ticked guardians as a 005 item; the director's
/// word is stored apart and shown signed. Ends the author's correction window (FR-027). Returns
/// the alert intents to announce.
pub async fn forward(req: &Request<'_>, id: Uuid, f: &Forward<'_>) -> Result<Vec<Uuid>, Refusal> {
    let (row, guardians) = forward_preview(req, id).await?;
    if f.guardian_ids.is_empty() || f.guardian_ids.iter().any(|g| !guardians.iter().any(|x| x.guardian_id == *g)) {
        return Err(Refusal::Invalid("guardianIds"));
    }
    let word = match f.direction_word.map(str::trim).filter(|w| !w.is_empty()) {
        Some(w) => Some(required_text(Some(w), REASON_MAX).ok_or(Refusal::Invalid("directionWord"))?),
        None => None,
    };
    let choices: Vec<(Uuid, Uuid, bool)> = guardians
        .iter()
        .filter(|g| !f.guardian_ids.contains(&g.guardian_id))
        .map(|g| (row.pupil.id, g.guardian_id, false))
        .collect();
    let intents = super::send::publish_items(
        req,
        &[row.id],
        &[row.pupil.id],
        row.author_membership_id,
        f.draft_key,
        f.publish_key,
        f.item_body,
        Some(&choices),
        f.ack_requested,
    )
    .await?;
    event(req, &row, "forwarded", (None, word.as_deref(), Some(f.ack_requested), None, None)).await?;
    Ok(intents)
}
