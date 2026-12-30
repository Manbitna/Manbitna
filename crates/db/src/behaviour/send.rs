//! Sending notes (FR-001 to FR-013, FR-043): one row per pupil in one statement, idempotent per
//! `client_note_id`, and, when guardians are included, one 005 child-specific item per pupil
//! published in the same transaction. The query count does not grow with the number of pupils; the
//! pushes leave through 005's alert intents, which the queue fans out.

use tokio_postgres::types::Type;
use uuid::Uuid;

use domain::behaviour::{Audience, Kind, check_content};
use domain::inbox::{ChildItem, Content, Flags, Selection};
use domain::notifications::Event;

use super::{ITEM_TYPE, Refusal, may_write};
use crate::context::Request;

/// One pupil of a send, with the device's id for it (FR-003).
#[derive(Clone, Copy, Debug)]
pub struct NewPupil {
    pub client_note_id: Uuid,
    pub student_id: Uuid,
}

#[derive(Clone, Debug)]
pub struct NewNotes {
    pub pupils: Vec<NewPupil>,
    pub kind: Kind,
    pub motives: Vec<String>,
    pub body: Option<String>,
    pub audience: Audience,
    pub group_id: Option<Uuid>,
    /// The register (session) it was written from, for the row counter (FR-002).
    pub session_ref: Option<Uuid>,
    /// The person who wrote the slip the director is typing (061 FR-018).
    pub written_by: Option<Uuid>,
}

/// Idempotency keys of the 005 draft and publication (callers make them, UUIDv7).
#[derive(Clone, Copy, Debug)]
pub struct Keys {
    pub draft: Uuid,
    pub publish: Uuid,
    pub batch: Uuid,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SentNote {
    pub id: Uuid,
    pub client_note_id: Uuid,
    pub student_id: Uuid,
    /// The note already existed for this `client_note_id`: nothing was written again.
    pub replayed: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Sent {
    pub notes: Vec<SentNote>,
    /// 005 alert intents to announce to the inbox queue (`inbox::delivery::announce_all`).
    pub alert_intents: Vec<Uuid>,
    /// Staff alerts to the direction, for `inbox::delivery::announce_staff` after the commit.
    pub staff_alerts: Vec<Uuid>,
}

/// Maximum pupils in one send (a group is at most ~35; keeps one request bounded).
pub const MAX_PUPILS: usize = 60;

pub(crate) fn content_error(e: domain::behaviour::ContentError) -> Refusal {
    use domain::behaviour::ContentError::*;
    Refusal::Invalid(match e {
        NoMotive | UnknownMotive => "motives",
        OtherNeedsText | TooLong => "body",
    })
}

/// Checks a send without writing (the preview, FR-011): reach, content, at least one pupil.
pub async fn check(req: &Request<'_>, notes: &NewNotes) -> Result<(Vec<String>, Option<String>), Refusal> {
    if notes.pupils.is_empty() || notes.pupils.len() > MAX_PUPILS {
        return Err(Refusal::Invalid("students"));
    }
    let checked = check_content(notes.kind, &notes.motives, notes.body.as_deref()).map_err(content_error)?;
    let students: Vec<Uuid> = notes.pupils.iter().map(|p| p.student_id).collect();
    if !may_write(req, &students).await? {
        return Err(Refusal::Forbidden);
    }
    // Only the director enters a note in a teacher's name (FR-035).
    if let Some(writer) = notes.written_by {
        let teacher = req.actor.role == domain::Role::Director
            && !req.tx.query_typed("SELECT FROM staff WHERE person_id = $1", &[(&writer, Type::UUID)]).await?.is_empty();
        if !teacher {
            return Err(Refusal::Forbidden);
        }
    }
    Ok(checked)
}

/// Sends `notes` (FR-009: one record per pupil). `item_body` is the neutral first line of each
/// family copy (005 lists show it as the card title; the note itself is never in it, FR-031).
/// A repeated `client_note_id` returns the stored note and writes nothing (FR-003).
pub async fn send(req: &Request<'_>, notes: &NewNotes, keys: Keys, item_body: &str) -> Result<Sent, Refusal> {
    let (motives, body) = check(req, notes).await?;
    let clients: Vec<Uuid> = notes.pupils.iter().map(|p| p.client_note_id).collect();
    let students: Vec<Uuid> = notes.pupils.iter().map(|p| p.student_id).collect();
    let batch = (notes.pupils.len() > 1).then_some(keys.batch);
    let rows = req
        .tx
        .query_typed(
            "WITH input AS (
                 SELECT DISTINCT ON (client_id) client_id, student_id FROM unnest($1::uuid[], $2::uuid[]) AS t(client_id, student_id)
             ), ins AS (
                 INSERT INTO behaviour_notes (id, school_id, client_note_id, student_id, author_membership_id, author_role,
                                              group_id, session_ref, audience, batch_id, written_by)
                 SELECT app.uuid_v7(), app.current_school_id(), i.client_id, i.student_id, app.current_membership_id(),
                        app.current_actor_role()::role, $3, $4, $5::text::behaviour_audience, $6, $7
                 FROM input i
                 ON CONFLICT (school_id, author_membership_id, client_note_id) DO NOTHING
                 RETURNING id, client_note_id, student_id
             )
             SELECT i.client_id, coalesce(ins.id, old.id) AS id, coalesce(ins.student_id, old.student_id) AS student_id,
                    ins.id IS NULL AS replayed
             FROM input i
             LEFT JOIN ins ON ins.client_note_id = i.client_id
             LEFT JOIN behaviour_notes old ON ins.id IS NULL AND old.school_id = app.current_school_id()
               AND old.author_membership_id = app.current_membership_id() AND old.client_note_id = i.client_id",
            &[
                (&clients, Type::UUID_ARRAY),
                (&students, Type::UUID_ARRAY),
                (&notes.group_id, Type::UUID),
                (&notes.session_ref, Type::UUID),
                (&notes.audience.code(), Type::TEXT),
                (&batch, Type::UUID),
                (&notes.written_by, Type::UUID),
            ],
        )
        .await?;
    let mut sent = Sent::default();
    for r in &rows {
        let id: Option<Uuid> = r.get("id");
        sent.notes.push(SentNote {
            id: id.ok_or(Refusal::Missing)?,
            client_note_id: r.get("client_id"),
            student_id: r.get("student_id"),
            replayed: r.get("replayed"),
        });
    }
    let fresh: Vec<&SentNote> = sent.notes.iter().filter(|n| !n.replayed).collect();
    if fresh.is_empty() {
        return Ok(sent);
    }
    // A second statement: the versions' row-level check reads the notes, which the first one wrote.
    let ids: Vec<Uuid> = fresh.iter().map(|n| n.id).collect();
    req.tx
        .execute_typed(
            "INSERT INTO behaviour_note_versions (school_id, note_id, version, kind, motives, body, actor_membership_id)
             SELECT app.current_school_id(), id, 1, $2::text::behaviour_kind, $3, $4, app.current_membership_id()
             FROM unnest($1::uuid[]) AS id",
            &[(&ids, Type::UUID_ARRAY), (&notes.kind.code(), Type::TEXT), (&motives, Type::TEXT_ARRAY), (&body, Type::TEXT)],
        )
        .await?;
    let events: Vec<crate::audit::AuditEvent> = fresh
        .iter()
        .map(|n| {
            crate::audit::AuditEvent::new("behaviour_note.sent", "behaviour_note", n.id)
                .change("student_id", serde_json::Value::Null, serde_json::json!(n.student_id))
        })
        .collect();
    crate::audit::audit_many(&req.tx, &req.actor, req.request_id, &events).await?;
    // FR-035: one staff alert per send to the current directors, never the actor (a send for a whole
    // group stays one insert, FR-043); it opens the first note, the feed lists the rest.
    let first = fresh[0].id;
    if notes.audience.includes_direction() {
        let directors = super::alerts::directors(req).await?;
        let audience: Vec<_> = directors.iter().copied().filter(|id| *id != req.actor.membership_id).collect();
        crate::notification_center::project(
            &req.tx, &audience, crate::notification_center::Kind::BehaviourNote, first, &ids,
        ).await?;
        if !directors.is_empty() {
            sent.staff_alerts =
                super::alerts::enqueue(req, &directors, domain::notifications::Event::NoteToDirection, first).await?;
        }
    }
    if notes.audience.includes_guardians() {
        let pupils: Vec<Uuid> = fresh.iter().map(|n| n.student_id).collect();
        sent.alert_intents =
            publish_items(req, &ids, &pupils, req.actor.membership_id, keys.draft, keys.publish, item_body, None, true)
                .await?;
    }
    Ok(sent)
}

/// Publishes one 005 child-specific item per pupil for these notes (at send, or at a forward) and
/// links each to its note. `choices` are the office's ticks and unticks (forward, 005 FR-030).
/// Returns the alert intents to announce.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn publish_items(
    req: &Request<'_>,
    notes: &[Uuid],
    pupils: &[Uuid],
    author: Uuid,
    draft_key: Uuid,
    publish_key: Uuid,
    item_body: &str,
    choices: Option<&[(Uuid, Uuid, bool)]>,
    request_acknowledgement: bool,
) -> Result<Vec<Uuid>, Refusal> {
    let content = Content {
        title: None,
        body: item_body.to_owned(),
        selection: Selection::Pupils {
            ids: pupils.to_vec(),
            item: Some(ChildItem {
                item_type: ITEM_TYPE.into(),
                urgent: false,
                event: Event::NoteToGuardians,
                attendance_guardians_only: false,
                teachers_may_send: true,
                // FR-017: a family's private reply goes to the note's author, never the forwarder.
                reply_to: Some(author),
            }),
        },
        flags: Flags { request_acknowledgement, ..Flags::default() },
    };
    let draft = crate::inbox::create_draft(req, draft_key, &content).await?;
    for (student, guardian, ticked) in choices.unwrap_or_default() {
        crate::inbox::choose_guardian(req, draft.id, *student, *guardian, *ticked).await?;
    }
    let preview = crate::inbox::preview(req, draft.id).await?;
    let notice =
        crate::inbox::publish_confirmed(req, draft.id, preview.draft_revision, &preview.audience_digest, publish_key, true)
            .await?;
    let notes = notes.to_vec();
    req.tx
        .execute_typed(
            "INSERT INTO behaviour_note_items (school_id, note_id, item_id)
             SELECT ci.school_id, n.id, ci.id
             FROM inbox_child_items ci
             JOIN behaviour_notes n ON n.school_id = ci.school_id AND n.student_id = ci.student_id AND n.id = ANY ($2)
             WHERE ci.school_id = app.current_school_id() AND ci.draft_id = $1
             ON CONFLICT DO NOTHING",
            &[(&draft.id, Type::UUID), (&notes, Type::UUID_ARRAY)],
        )
        .await?;
    Ok(crate::inbox::dispatch::publication_intents(req, notice.id).await?)
}
