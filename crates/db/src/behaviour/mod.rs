//! Student behaviour notes (feature 040). Every read and action re-checks who may: row-level security
//! narrows `behaviour_notes` to a current director or the note's author (migration 0090,
//! `app.behaviour_note_readable`), and writing, correcting and withdrawing re-check the author's
//! current teaching or cover reach here (FR-001, FR-026, FR-032). Families read only through their
//! 005 child-specific item ([`read::family_note`]).

pub mod alerts;
pub mod direction;
pub mod export;
pub mod read;
pub mod send;
pub mod versions;

use chrono::{DateTime, NaiveDate, Utc};
use tokio_postgres::types::Type;
use uuid::Uuid;

pub use domain::behaviour::{Audience, Kind};

use crate::context::Request;

/// The 005 item type of a note sent to guardians.
pub const ITEM_TYPE: &str = "behaviour_note";

#[derive(Debug)]
pub enum Refusal {
    /// Not found, or not readable by the caller (never says which).
    Missing,
    /// The caller may not do this (role, reach, contact permission).
    Forbidden,
    /// Content or input refused; the code names the field for the form.
    Invalid(&'static str),
    /// The author's correction window is closed (FR-027).
    WindowClosed,
    /// The note was withdrawn: nothing follows (FR-029).
    Withdrawn,
    /// `expectedVersion` is not the current version.
    Stale,
    /// An export over [`domain::behaviour::EXPORT_MAX`] notes (research §9).
    TooMany,
    /// A pupil of the send has no guardian recipient and the sender did not confirm (005 FR-030).
    PupilsUnconfirmed,
    Db(crate::Error),
}

impl From<crate::Error> for Refusal {
    fn from(e: crate::Error) -> Self {
        Refusal::Db(e)
    }
}

impl From<tokio_postgres::Error> for Refusal {
    fn from(e: tokio_postgres::Error) -> Self {
        Refusal::Db(e.into())
    }
}

impl From<crate::inbox::Refusal> for Refusal {
    fn from(e: crate::inbox::Refusal) -> Self {
        use crate::inbox::Refusal as R;
        match e {
            R::Missing => Refusal::Missing,
            R::Forbidden => Refusal::Forbidden,
            R::PupilsUnconfirmed => Refusal::PupilsUnconfirmed,
            R::Revision => Refusal::Stale,
            R::Db(e) => Refusal::Db(e),
            _ => Refusal::Invalid("recipients"),
        }
    }
}

/// A pupil's name and recorded sex (the presets are worded for it, FR-007).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pupil {
    pub id: Uuid,
    pub name: String,
    /// `male` or `female`.
    pub sex: String,
}

/// One version of a note (FR-027): version 1 at send.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub version: i16,
    pub kind: Kind,
    pub motives: Vec<String>,
    pub body: Option<String>,
    /// Required from version 2.
    pub reason: Option<String>,
    pub actor_name: String,
    pub at: DateTime<Utc>,
}

/// How far the family copy went (005 receipts of the current acknowledgement round).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FamilyState {
    pub recipients: i64,
    pub opened: i64,
    pub acknowledged: i64,
    /// Family replies in the item's private threads.
    pub replies: i64,
}

/// One row of the feed, «ملاحظاتي» and the student tab: the current version and the derived states.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteRow {
    pub id: Uuid,
    pub pupil: Pupil,
    pub author_membership_id: Uuid,
    pub author_name: String,
    /// `f` or `m` when set (gendered wording); `None` renders masculine.
    pub author_form: Option<String>,
    pub author_role: String,
    pub group_id: Option<Uuid>,
    pub group_label: Option<String>,
    pub session_ref: Option<Uuid>,
    pub audience: Audience,
    pub sent_at: DateTime<Utc>,
    pub version: i16,
    pub kind: Kind,
    pub motives: Vec<String>,
    pub body: Option<String>,
    pub direction_acknowledged: bool,
    /// A current or past director opened it (the author's «قرأتها الإدارة», FR-024).
    pub read_by_direction: bool,
    pub forwarded: bool,
    pub withdrawn: bool,
    pub follow_up_on: Option<NaiveDate>,
    /// The 005 notice of the family copy, when guardians were included.
    pub notice_id: Option<Uuid>,
    pub family: FamilyState,
    /// For the caller: nothing read since the last change (directors: never opened).
    pub unread: bool,
    pub staff_messages: i64,
}

impl NoteRow {
    pub fn window(&self) -> domain::behaviour::WindowFacts {
        domain::behaviour::WindowFacts {
            guardian_acknowledged: self.family.acknowledged > 0,
            direction_acknowledged: self.direction_acknowledged,
            forwarded: self.forwarded,
            withdrawn: self.withdrawn,
        }
    }

    pub fn card(&self) -> domain::behaviour::CardFacts {
        domain::behaviour::CardFacts {
            kind: self.kind,
            audience: self.audience,
            direction_acknowledged: self.direction_acknowledged,
            withdrawn: self.withdrawn,
            follow_up_on: self.follow_up_on,
        }
    }
}

/// One event on the note's history (FR-020 to FR-023, FR-029, FR-030).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub kind: String,
    pub actor_name: String,
    /// `f` or `m` when set.
    pub actor_form: Option<String>,
    pub at: DateTime<Utc>,
    pub reason: Option<String>,
    pub direction_word: Option<String>,
    pub ack_requested: Option<bool>,
    pub follow_up_on: Option<NaiveDate>,
    /// For `called`: the 004 contact outcome (`reached`, `no_answer` …) and its note.
    pub call_outcome: Option<String>,
    pub call_note: Option<String>,
}

/// A message of the direction↔author thread (FR-017, FR-020).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StaffMessage {
    pub id: Uuid,
    pub sender_membership_id: Uuid,
    pub sender_name: String,
    pub body: String,
    pub at: DateTime<Utc>,
}

pub(crate) fn kind_of(code: &str) -> Result<Kind, crate::Error> {
    Kind::parse(code).ok_or_else(|| crate::Error::Data(format!("unknown behaviour kind `{code}`")))
}

pub(crate) fn audience_of(code: &str) -> Result<Audience, crate::Error> {
    Audience::parse(code).ok_or_else(|| crate::Error::Data(format!("unknown behaviour audience `{code}`")))
}

/// The current state of every readable note, one row each. `$1` is the caller's membership. RLS has
/// already narrowed `behaviour_notes` to the caller's notes (author) or the school (director).
pub(crate) const NOTE_ROWS: &str = "
    note_rows AS (
        SELECT n.id, n.student_id, coalesce(sp.name_ar, sp.name_latin) AS student_name, s.sex::text AS sex,
               n.author_membership_id, coalesce(ap.name_ar, ap.name_latin) AS author_name, ap.form_of_address AS author_form,
               CASE WHEN n.written_by IS NULL THEN n.author_role::text ELSE 'teacher' END AS author_role,
               n.group_id, g.label AS group_label, n.session_ref, n.audience::text AS audience, n.sent_at,
               v.version, v.kind::text AS kind, v.motives, v.body,
               coalesce(ev.acknowledged, false) AS direction_acknowledged, coalesce(ev.forwarded, false) AS forwarded,
               EXISTS (SELECT FROM behaviour_note_reads rd JOIN memberships rm ON rm.school_id = rd.school_id
                         AND rm.id = rd.membership_id AND rm.role = 'director'
                       WHERE rd.school_id = n.school_id AND rd.note_id = n.id) AS read_by_direction,
               coalesce(ev.withdrawn, false) AS withdrawn,
               (SELECT fu.follow_up_on FROM behaviour_note_events fu
                 WHERE fu.school_id = n.school_id AND fu.note_id = n.id AND fu.kind IN ('follow_up_set', 'follow_up_done', 'follow_up_cleared')
                 ORDER BY fu.at DESC, fu.id DESC LIMIT 1) AS follow_up_on,
               ci.notice_id,
               coalesce(fam.recipients, 0) AS family_recipients, coalesce(fam.opened, 0) AS family_opened,
               coalesce(fam.acknowledged, 0) AS family_acknowledged, coalesce(fam.replies, 0) AS family_replies,
               greatest(n.sent_at, v.at, ev.last_at, fam.last_at, sm.last_at) AS changed_at,
               (SELECT max(rd.at) FROM behaviour_note_reads rd
                 WHERE rd.school_id = n.school_id AND rd.note_id = n.id AND rd.membership_id = $1) AS my_read_at,
               coalesce(sm.count, 0) AS staff_messages
        FROM behaviour_notes n
        CROSS JOIN LATERAL (
            SELECT v.version, v.kind, v.motives, v.body, v.at FROM behaviour_note_versions v
            WHERE v.school_id = n.school_id AND v.note_id = n.id ORDER BY v.version DESC LIMIT 1
        ) v
        JOIN students s ON s.school_id = n.school_id AND s.id = n.student_id
        JOIN persons sp ON sp.school_id = s.school_id AND sp.id = s.person_id
        JOIN memberships am ON am.school_id = n.school_id AND am.id = n.author_membership_id
        JOIN persons ap ON ap.school_id = am.school_id AND ap.id = coalesce(n.written_by, am.person_id)
        LEFT JOIN groups g ON g.school_id = n.school_id AND g.id = n.group_id
        LEFT JOIN LATERAL (
            SELECT bool_or(e.kind = 'direction_acknowledged') AS acknowledged, bool_or(e.kind = 'forwarded') AS forwarded,
                   bool_or(e.kind = 'withdrawn') AS withdrawn, max(e.at) AS last_at
            FROM behaviour_note_events e WHERE e.school_id = n.school_id AND e.note_id = n.id
        ) ev ON true
        LEFT JOIN behaviour_note_items bi ON bi.school_id = n.school_id AND bi.note_id = n.id
        LEFT JOIN inbox_child_items ci ON ci.school_id = bi.school_id AND ci.id = bi.item_id
        LEFT JOIN LATERAL (
            SELECT count(DISTINCT r.id) AS recipients,
                   count(DISTINCT rc.recipient_id) FILTER (WHERE rc.event_kind = 'opened') AS opened,
                   count(DISTINCT rc.recipient_id) FILTER (WHERE rc.event_kind = 'acknowledged') AS acknowledged,
                   (SELECT count(*) FROM inbox_threads t JOIN inbox_messages m ON m.school_id = t.school_id AND m.thread_id = t.id
                     JOIN memberships sender ON sender.school_id = m.school_id AND sender.id = m.actor_id
                     WHERE t.school_id = ci.school_id AND t.notice_id = ci.notice_id AND sender.role = 'guardian') AS replies,
                   greatest(max(rc.recorded_at), (SELECT max(m.sent_at) FROM inbox_threads t
                     JOIN inbox_messages m ON m.school_id = t.school_id AND m.thread_id = t.id
                     WHERE t.school_id = ci.school_id AND t.notice_id = ci.notice_id)) AS last_at
            FROM inbox_recipients r
            LEFT JOIN inbox_recipient_receipts rc ON rc.school_id = r.school_id AND rc.recipient_id = r.id
              AND rc.ack_epoch = (SELECT rev.ack_epoch FROM inbox_notice_revisions rev
                                  WHERE rev.school_id = r.school_id AND rev.notice_id = r.notice_id
                                  ORDER BY rev.sequence DESC LIMIT 1)
            WHERE ci.notice_id IS NOT NULL AND r.school_id = ci.school_id AND r.notice_id = ci.notice_id
        ) fam ON true
        LEFT JOIN LATERAL (
            SELECT count(*) AS count, max(m.at) AS last_at FROM behaviour_note_staff_messages m
            WHERE m.school_id = n.school_id AND m.note_id = n.id
        ) sm ON true
        WHERE n.school_id = app.current_school_id()
    )";

pub(crate) const NOTE_ROW_COLUMNS: &str = "id, student_id, student_name, sex, author_membership_id, author_name, author_form, author_role,
    group_id, group_label, session_ref, audience, sent_at, version, kind, motives, body, direction_acknowledged,
    read_by_direction, forwarded,
    withdrawn, follow_up_on, notice_id, family_recipients, family_opened, family_acknowledged, family_replies,
    staff_messages, (my_read_at IS NULL OR my_read_at < changed_at) AS unread";

pub(crate) fn note_row(r: &tokio_postgres::Row) -> Result<NoteRow, crate::Error> {
    Ok(NoteRow {
        id: r.try_get("id")?,
        pupil: Pupil { id: r.try_get("student_id")?, name: r.try_get("student_name")?, sex: r.try_get("sex")? },
        author_membership_id: r.try_get("author_membership_id")?,
        author_name: r.try_get("author_name")?,
        author_form: r.try_get("author_form")?,
        author_role: r.try_get("author_role")?,
        group_id: r.try_get("group_id")?,
        group_label: r.try_get("group_label")?,
        session_ref: r.try_get("session_ref")?,
        audience: audience_of(r.try_get("audience")?)?,
        sent_at: r.try_get("sent_at")?,
        version: r.try_get("version")?,
        kind: kind_of(r.try_get("kind")?)?,
        motives: r.try_get("motives")?,
        body: r.try_get("body")?,
        direction_acknowledged: r.try_get("direction_acknowledged")?,
        read_by_direction: r.try_get("read_by_direction")?,
        forwarded: r.try_get("forwarded")?,
        withdrawn: r.try_get("withdrawn")?,
        follow_up_on: r.try_get("follow_up_on")?,
        notice_id: r.try_get("notice_id")?,
        family: FamilyState {
            recipients: r.try_get("family_recipients")?,
            opened: r.try_get("family_opened")?,
            acknowledged: r.try_get("family_acknowledged")?,
            replies: r.try_get("family_replies")?,
        },
        unread: r.try_get("unread")?,
        staff_messages: r.try_get("staff_messages")?,
    })
}

/// One readable note's current state, or `Missing`.
pub async fn note(req: &Request<'_>, id: Uuid) -> Result<NoteRow, Refusal> {
    let sql = format!("WITH {NOTE_ROWS} SELECT {NOTE_ROW_COLUMNS} FROM note_rows WHERE id = $2");
    let rows = req
        .tx
        .query_typed(&sql, &[(&req.actor.membership_id, Type::UUID), (&id, Type::UUID)])
        .await?;
    Ok(note_row(rows.first().ok_or(Refusal::Missing)?)?)
}

/// The caller's current reach to these pupils as a writer (FR-001): a director reaches every
/// enrolled pupil of the school; a teacher those she teaches or covers today.
pub(crate) async fn may_write(req: &Request<'_>, students: &[Uuid]) -> Result<bool, Refusal> {
    let role = req.actor.role;
    if !matches!(role, domain::Role::Teacher | domain::Role::Director) || students.is_empty() {
        return Ok(false);
    }
    let students = students.to_vec();
    let row = req
        .tx
        .query_typed(
            "SELECT NOT EXISTS (
                 SELECT FROM unnest($1::uuid[]) want(id)
                 WHERE NOT EXISTS (SELECT FROM students s WHERE s.school_id = app.current_school_id() AND s.id = want.id
                                    AND s.status = 'enrolled')
                    OR ($2 AND want.id NOT IN (SELECT app.student_ids_in_reach(app.current_membership_id(), $3))))",
            &[
                (&students, Type::UUID_ARRAY),
                (&(role == domain::Role::Teacher), Type::BOOL),
                (&req.actor.school.today, Type::DATE),
            ],
        )
        .await?;
    Ok(row[0].get(0))
}

/// The author's own write rights on a note: author, still reaching the pupil, window open.
pub(crate) async fn author_may_change(req: &Request<'_>, row: &NoteRow) -> Result<bool, Refusal> {
    Ok(row.author_membership_id == req.actor.membership_id
        && domain::behaviour::author_window_open(row.window())
        && may_write(req, &[row.pupil.id]).await?)
}

/// Writes the audit row of a state change (FR-030): actor, time, note and pupil; never text. The
/// audit trail asks every `.corrected` and `.withdrawn` action for a reason: it gets this fixed
/// pointer, while the author's own reason stays on the note.
pub(crate) const AUDIT_REASON: &str = "behaviour_note_history";

pub(crate) async fn audit(req: &Request<'_>, action: &str, row_id: Uuid, student: Uuid) -> Result<(), Refusal> {
    let event = crate::audit::AuditEvent::new(action, "behaviour_note", row_id)
        .reason(AUDIT_REASON)
        .change("student_id", serde_json::Value::Null, serde_json::json!(student));
    crate::audit::audit(&req.tx, &req.actor, req.request_id, &event).await?;
    Ok(())
}
