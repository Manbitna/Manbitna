//! 054 direct messages: opening, who may write, recipients, and the office's logged review.
//! The rule is `domain::conversations::may_message`; this file only loads its facts.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use domain::Role;
use domain::conversations::{may_message, valid_reason};
use serde_json::json;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::context::Request;
use crate::conversations::posts::{Post, load_visible_posts};
use crate::conversations::{Refusal, reserve_receipt};

/// Which membership of a person the sender addresses: a person can be both teacher and guardian.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Audience {
    Staff,
    Guardian,
}

impl Audience {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Staff => "staff",
            Self::Guardian => "guardian",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "staff" => Some(Self::Staff),
            "guardian" => Some(Self::Guardian),
            _ => None,
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub enum Opened {
    Conversation(Uuid),
    /// FR-011: no account to write to yet.
    NotJoined,
}

#[derive(Clone, Debug)]
pub struct Recipient {
    pub person_id: Uuid,
    pub name: String,
    pub audience: Audience,
    pub role: Option<Role>,
    pub joined: bool,
    /// FR-011: to call someone who has not joined; the office's view only.
    pub phone: Option<String>,
    /// 012 FR-019: `f` or `m`, for the role's title.
    pub form_of_address: Option<String>,
    /// A guardian's pupils and their classes, within the viewer's reach (FR-022).
    pub pupils: Vec<Pupil>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Pupil {
    pub name: String,
    pub class: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Peer {
    pub membership_id: Uuid,
    pub person_id: Uuid,
    pub name: String,
    pub role: Role,
    pub form_of_address: Option<String>,
    /// FR-015: the person's records, for «الملف».
    pub staff_id: Option<Uuid>,
    pub guardian_id: Option<Uuid>,
}

#[derive(Clone, Debug)]
pub struct Review {
    pub at: DateTime<Utc>,
    pub actor: String,
    pub reason: String,
}

#[derive(Clone, Debug)]
pub struct Report {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub participants: String,
    pub reason: String,
    pub created_at: DateTime<Utc>,
}

/// SQL predicate: the teacher membership `$t` teaches or covers today a pupil of guardian membership `$g`.
const TEACHES: &str = "EXISTS (
    SELECT FROM memberships tm
    JOIN staff st ON st.school_id = tm.school_id AND st.person_id = tm.person_id
    JOIN memberships gm ON gm.school_id = tm.school_id AND gm.id = $g
    JOIN guardians ga ON ga.school_id = gm.school_id AND ga.person_id = gm.person_id
    JOIN guardian_links gl ON gl.school_id = ga.school_id AND gl.guardian_id = ga.id
    JOIN students s ON s.school_id = gl.school_id AND s.id = gl.student_id AND s.status = 'enrolled'
    JOIN group_enrolments ge ON ge.school_id = s.school_id AND ge.student_id = s.id
    JOIN schools sc ON sc.id = tm.school_id
    CROSS JOIN LATERAL (SELECT (now() AT TIME ZONE sc.timezone)::date AS today) d
    WHERE tm.school_id = app.current_school_id() AND tm.id = $t
      AND daterange(st.starts_on, st.ends_on) @> d.today
      AND gl.verified_at IS NOT NULL AND daterange(gl.starts_on, gl.ends_on) @> d.today
      AND daterange(ge.starts_on, ge.ends_on) @> d.today
      AND (EXISTS (SELECT FROM teaching_assignments ta
                    WHERE ta.school_id = st.school_id AND ta.staff_id = st.id AND ta.group_id = ge.group_id
                      AND daterange(ta.starts_on, ta.ends_on) @> d.today)
        OR EXISTS (SELECT FROM cover_assignments ca
                     JOIN sessions cs ON cs.school_id = ca.school_id AND cs.id = ca.session_id
                    WHERE ca.school_id = st.school_id AND ca.substitute_staff_id = st.id
                      AND ca.ended_at IS NULL AND cs.group_id = ge.group_id AND cs.session_date = d.today))
)";

async fn teaches(req: &Request<'_>, teacher: Uuid, guardian: Uuid) -> Result<bool, Refusal> {
    let sql = format!("SELECT {}", TEACHES.replace("$t", "$1").replace("$g", "$2"));
    let rows = req.tx.query_typed(&sql, &[(&teacher, Type::UUID), (&guardian, Type::UUID)]).await?;
    Ok(rows[0].get(0))
}

/// Whether the actor may write to `other` by the rule, in the one direction actor → other.
async fn may_start(req: &Request<'_>, other: Uuid, role: Role) -> Result<bool, Refusal> {
    let actor = req.actor.role;
    let teaching = actor == Role::Teacher && role == Role::Guardian && teaches(req, req.actor.membership_id, other).await?;
    Ok(may_message(actor, role, teaching))
}

/// FR-005: whether the two of `conversation_id` may still write, in either direction. The caller has
/// already established that the actor is one of them.
pub(crate) async fn may_converse(req: &Request<'_>, peer: &Peer) -> Result<bool, Refusal> {
    let actor = req.actor.role;
    let (teacher, guardian) = match (actor, peer.role) {
        (Role::Teacher, Role::Guardian) => (req.actor.membership_id, peer.membership_id),
        (Role::Guardian, Role::Teacher) => (peer.membership_id, req.actor.membership_id),
        _ => (Uuid::nil(), Uuid::nil()),
    };
    let teaching = !teacher.is_nil() && teaches(req, teacher, guardian).await?;
    if !(may_message(actor, peer.role, teaching) || may_message(peer.role, actor, teaching)) {
        return Ok(false);
    }
    // The other one must still be there to read it.
    let rows = req
        .tx
        .query_typed(
            "SELECT 1 FROM memberships m JOIN schools s ON s.id = m.school_id
             WHERE m.school_id = app.current_school_id() AND m.id = $1 AND m.status = 'active'
               AND daterange(m.starts_on, m.ends_on) @> (now() AT TIME ZONE s.timezone)::date
               AND (m.role <> 'guardian' OR EXISTS (
                   SELECT FROM guardians ga JOIN guardian_links gl
                     ON gl.school_id = ga.school_id AND gl.guardian_id = ga.id
                   WHERE ga.school_id = m.school_id AND ga.person_id = m.person_id AND gl.verified_at IS NOT NULL
                     AND daterange(gl.starts_on, gl.ends_on) @> (now() AT TIME ZONE s.timezone)::date))",
            &[(&peer.membership_id, Type::UUID)],
        )
        .await?;
    Ok(!rows.is_empty())
}

/// The other member of a direct conversation the actor is in.
pub(crate) async fn peer(req: &Request<'_>, conversation_id: Uuid) -> Result<Peer, Refusal> {
    let rows = req
        .tx
        .query_typed(
            "SELECT m.id, m.person_id, coalesce(p.name_ar, p.name_latin, ''), m.role::text,
                    (SELECT st.id FROM staff st WHERE st.school_id = m.school_id AND st.person_id = m.person_id
                      ORDER BY st.starts_on DESC LIMIT 1),
                    (SELECT g.id FROM guardians g WHERE g.school_id = m.school_id AND g.person_id = m.person_id LIMIT 1),
                    p.form_of_address
             FROM conversations c
             JOIN memberships m ON m.school_id = c.school_id
               AND m.id = CASE WHEN c.direct_low = app.current_membership_id() THEN c.direct_high ELSE c.direct_low END
             JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id
             WHERE c.school_id = app.current_school_id() AND c.id = $1 AND c.kind = 'direct'",
            &[(&conversation_id, Type::UUID)],
        )
        .await?;
    let row = rows.first().ok_or(Refusal::Missing)?;
    Ok(Peer {
        membership_id: row.get(0),
        person_id: row.get(1),
        name: row.get(2),
        role: Role::parse(row.get::<_, &str>(3)).ok_or(Refusal::Invalid)?,
        staff_id: row.get(4),
        guardian_id: row.get(5),
        form_of_address: row.get(6),
    })
}

/// FR-006: the one conversation between the actor and that person, created when it does not exist.
pub async fn open(req: &Request<'_>, person_id: Uuid, audience: Audience) -> Result<Opened, Refusal> {
    let actor = req.actor.role;
    if matches!(actor, Role::Student | Role::Guardian) {
        return Err(Refusal::Forbidden);
    }
    // A staff or guardian record id stands for its person (search rows and the phones' record pages).
    let person_id: Uuid = req
        .tx
        .query_typed(
            "SELECT coalesce((SELECT person_id FROM staff WHERE school_id = app.current_school_id() AND id = $1),
                             (SELECT person_id FROM guardians WHERE school_id = app.current_school_id() AND id = $1), $1)",
            &[(&person_id, Type::UUID)],
        )
        .await?[0]
        .get(0);
    // The person's live membership for that audience; with two staff roles, the highest one.
    let rows = req
        .tx
        .query_typed(
            "SELECT m.id, m.role::text, m.status = 'active' AND m.account_id IS NOT NULL, m.person_id = app.current_person_id()
             FROM memberships m JOIN schools s ON s.id = m.school_id
             WHERE m.school_id = app.current_school_id() AND m.person_id = $1
               AND m.role <> 'student' AND (m.role = 'guardian') = $2
               AND m.status IN ('active', 'invited')
               AND (m.ends_on IS NULL OR m.ends_on > (now() AT TIME ZONE s.timezone)::date)
             ORDER BY (m.status = 'active' AND m.account_id IS NOT NULL) DESC,
                      array_position(ARRAY['director','administrator','finance_officer','teacher','guardian'], m.role::text)
             LIMIT 1",
            &[(&person_id, Type::UUID), (&(audience == Audience::Guardian), Type::BOOL)],
        )
        .await?;
    let Some(row) = rows.first() else {
        // A guardian or employee who was never invited has no membership at all.
        let known = req
            .tx
            .query_typed(
                "SELECT EXISTS (SELECT FROM guardians g WHERE g.school_id = app.current_school_id() AND g.person_id = $1 AND $2)
                     OR EXISTS (SELECT FROM staff st WHERE st.school_id = app.current_school_id() AND st.person_id = $1 AND NOT $2)",
                &[(&person_id, Type::UUID), (&(audience == Audience::Guardian), Type::BOOL)],
            )
            .await?;
        return if known[0].get(0) && actor != Role::Teacher { Ok(Opened::NotJoined) } else { Err(Refusal::Missing) };
    };
    let other: Uuid = row.get(0);
    let role = Role::parse(row.get::<_, &str>(1)).ok_or(Refusal::Invalid)?;
    if row.get::<_, bool>(3) {
        return Err(Refusal::Forbidden);
    }
    if !may_start(req, other, role).await? {
        return Err(Refusal::Missing);
    }
    if !row.get::<_, bool>(2) {
        return Ok(Opened::NotJoined);
    }
    let pair: &[(&(dyn tokio_postgres::types::ToSql + Sync), Type)] = &[(&other, Type::UUID)];
    req.tx
        .query_typed(
            "INSERT INTO conversations (id, school_id, kind, created_by_membership_id, direct_low, direct_high)
             VALUES (app.uuid_v7(), app.current_school_id(), 'direct', app.current_membership_id(),
                     least(app.current_membership_id(), $1), greatest(app.current_membership_id(), $1))
             ON CONFLICT (school_id, (least(direct_low, direct_high)), (greatest(direct_low, direct_high))) WHERE kind = 'direct' DO NOTHING",
            pair,
        )
        .await?;
    let rows = req
        .tx
        .query_typed(
            "SELECT id FROM conversations
             WHERE school_id = app.current_school_id() AND kind = 'direct'
               AND least(direct_low, direct_high) = least(app.current_membership_id(), $1)
               AND greatest(direct_low, direct_high) = greatest(app.current_membership_id(), $1)",
            pair,
        )
        .await?;
    Ok(Opened::Conversation(rows.first().ok_or(Refusal::Conflict)?.get(0)))
}

/// Each guardian's current pupils through a verified link: all of them for the office, for a teacher only those
/// they teach or cover today.
async fn guardian_pupils(req: &Request<'_>) -> Result<HashMap<Uuid, Vec<Pupil>>, Refusal> {
    let rows = req
        .tx
        .query_typed(
            "WITH today AS (SELECT (now() AT TIME ZONE timezone)::date AS d FROM schools WHERE id = app.current_school_id()),
             reach AS (SELECT app.student_ids_in_reach(app.current_membership_id(), today.d) AS id FROM today WHERE $1)
             SELECT ga.person_id, coalesce(p.name_ar, p.name_latin, ''),
                    (SELECT string_agg(g.label, '، ' ORDER BY g.label) FROM group_enrolments e
                      JOIN groups g ON g.school_id = e.school_id AND g.id = e.group_id AND g.archived_at IS NULL
                     WHERE e.school_id = s.school_id AND e.student_id = s.id AND daterange(e.starts_on, e.ends_on) @> today.d)
             FROM today, guardian_links gl
             JOIN guardians ga ON ga.school_id = gl.school_id AND ga.id = gl.guardian_id
             JOIN students s ON s.school_id = gl.school_id AND s.id = gl.student_id AND s.status = 'enrolled'
             JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id
             WHERE gl.school_id = app.current_school_id() AND gl.verified_at IS NOT NULL
               AND daterange(gl.starts_on, gl.ends_on) @> today.d
               AND (NOT $1 OR s.id IN (SELECT id FROM reach))
             ORDER BY 2, s.id",
            &[(&(req.actor.role == Role::Teacher), Type::BOOL)],
        )
        .await?;
    let mut out: HashMap<Uuid, Vec<Pupil>> = HashMap::new();
    for r in &rows {
        out.entry(r.get(0)).or_default().push(Pupil { name: r.get(1), class: r.get(2) });
    }
    Ok(out)
}

/// FR-001 to FR-004, FR-011, FR-022: the people the actor may write to, filtered by an Arabic-tolerant search on
/// their name or, for a guardian, a pupil's. `usize::MAX` asks who may be written to and leaves the pupils out.
pub async fn recipients(req: &Request<'_>, query: &str, limit: usize) -> Result<Vec<Recipient>, Refusal> {
    let actor = req.actor.role;
    if matches!(actor, Role::Student | Role::Guardian) {
        return Ok(Vec::new());
    }
    let teacher_only = actor == Role::Teacher;
    let guardians = TEACHES.replace("$t", "app.current_membership_id()").replace("$g", "m.id");
    let sql = format!(
        "WITH today AS (SELECT (now() AT TIME ZONE timezone)::date AS d FROM schools WHERE id = app.current_school_id()),
         live AS (
             SELECT DISTINCT ON (m.person_id, m.role = 'guardian') m.id, m.person_id, m.role::text AS role,
                    m.status = 'active' AND m.account_id IS NOT NULL AS joined
             FROM memberships m, today
             WHERE m.school_id = app.current_school_id() AND m.role <> 'student' AND m.status IN ('active', 'invited')
               AND (m.ends_on IS NULL OR m.ends_on > today.d)
             ORDER BY m.person_id, m.role = 'guardian', (m.status = 'active' AND m.account_id IS NOT NULL) DESC,
                      array_position(ARRAY['director','administrator','finance_officer','teacher','guardian'], m.role::text)
         ),
         candidates AS (
             SELECT m.person_id, m.role, m.joined, m.role = 'guardian' AS guardian FROM live m
              WHERE m.role <> 'guardian' OR NOT $1 OR {guardians}
             UNION ALL
             SELECT st.person_id, NULL, false, false FROM staff st, today
              WHERE st.school_id = app.current_school_id() AND NOT $1 AND daterange(st.starts_on, st.ends_on) @> today.d
                AND NOT EXISTS (SELECT FROM live l WHERE l.person_id = st.person_id AND l.role <> 'guardian')
             UNION ALL
             SELECT g.person_id, NULL, false, true FROM guardians g
              WHERE g.school_id = app.current_school_id() AND NOT $1
                AND NOT EXISTS (SELECT FROM live l WHERE l.person_id = g.person_id AND l.role = 'guardian')
         )
         SELECT c.person_id, coalesce(p.name_ar, p.name_latin, ''), coalesce(p.name_latin, ''), c.role, c.joined, c.guardian,
                CASE WHEN NOT c.joined AND $2 THEN (
                    SELECT n.number_e164 FROM contact_numbers n
                    WHERE n.school_id = app.current_school_id() AND n.person_id = c.person_id AND n.ends_on IS NULL
                    ORDER BY n.verified_at DESC NULLS LAST LIMIT 1) END,
                p.form_of_address
         FROM candidates c
         JOIN persons p ON p.school_id = app.current_school_id() AND p.id = c.person_id AND p.archived_at IS NULL
         WHERE c.person_id <> app.current_person_id()
         ORDER BY c.guardian, 2, 1"
    );
    let office = actor.is_office();
    let rows = req.tx.query_typed(&sql, &[(&teacher_only, Type::BOOL), (&office, Type::BOOL)]).await?;
    let needle = arabic::normalise(query.trim());
    let mut pupils = if limit == usize::MAX { HashMap::new() } else { guardian_pupils(req).await? };
    let matches = |text: &str| arabic::normalise(text).contains(&needle);
    let of_pupil = |r: &tokio_postgres::Row| {
        r.get::<_, bool>(5) && pupils.get(&r.get::<_, Uuid>(0)).is_some_and(|found| found.iter().any(|p| matches(&p.name)))
    };
    let found: Vec<_> = rows
        .iter()
        .filter(|r| needle.is_empty() || matches(r.get(1)) || matches(r.get(2)) || of_pupil(r))
        .take(limit)
        .collect();
    Ok(found
        .into_iter()
        .map(|r| Recipient {
            person_id: r.get(0),
            name: r.get(1),
            audience: if r.get(5) { Audience::Guardian } else { Audience::Staff },
            role: r.get::<_, Option<&str>>(3).and_then(Role::parse),
            joined: r.get(4),
            phone: r.get(6),
            form_of_address: r.get(7),
            pupils: if r.get(5) { pupils.remove(&r.get::<_, Uuid>(0)).unwrap_or_default() } else { Vec::new() },
        })
        .collect())
}

/// Staff and guardian record ids with their person, so a page can offer «مراسلة» from either.
pub async fn record_persons(req: &Request<'_>) -> Result<Vec<(Uuid, Uuid)>, Refusal> {
    let rows = req
        .tx
        .query_typed(
            "SELECT id, person_id FROM staff WHERE school_id = app.current_school_id()
             UNION ALL SELECT id, person_id FROM guardians WHERE school_id = app.current_school_id()",
            &[],
        )
        .await?;
    Ok(rows.iter().map(|r| (r.get(0), r.get(1))).collect())
}

/// Reviews of a conversation, shown to the two people in it (FR-008).
pub(crate) async fn reviews(req: &Request<'_>, conversation_id: Uuid) -> Result<Vec<Review>, Refusal> {
    let rows = req
        .tx
        .query_typed(
            "SELECT r.recorded_at, coalesce(p.name_ar, p.name_latin, ''), r.reason
             FROM conversation_reviews r
             JOIN memberships m ON m.school_id = r.school_id AND m.id = r.actor_membership_id
             JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id
             WHERE r.school_id = app.current_school_id() AND r.conversation_id = $1
             ORDER BY r.recorded_at",
            &[(&conversation_id, Type::UUID)],
        )
        .await?;
    Ok(rows.iter().map(|r| Review { at: r.get(0), actor: r.get(1), reason: r.get(2) }).collect())
}

/// Open reports on direct conversations the actor is not part of (FR-009).
pub async fn reports(req: &Request<'_>) -> Result<Vec<Report>, Refusal> {
    if !req.actor.role.is_office() {
        return Err(Refusal::Forbidden);
    }
    let rows = req
        .tx
        .query_typed(
            "SELECT r.id, r.conversation_id,
                    coalesce(pa.name_ar, pa.name_latin, '') || ' · ' || coalesce(pb.name_ar, pb.name_latin, ''),
                    r.reason, r.created_at
             FROM conversation_reports r
             JOIN conversations c ON c.school_id = r.school_id AND c.id = r.conversation_id AND c.kind = 'direct'
             JOIN memberships ma ON ma.school_id = c.school_id AND ma.id = c.direct_low
             JOIN persons pa ON pa.school_id = ma.school_id AND pa.id = ma.person_id
             JOIN memberships mb ON mb.school_id = c.school_id AND mb.id = c.direct_high
             JOIN persons pb ON pb.school_id = mb.school_id AND pb.id = mb.person_id
             WHERE r.school_id = app.current_school_id() AND r.status = 'open'
               AND app.current_person_id() NOT IN (ma.person_id, mb.person_id)
             ORDER BY r.created_at
             LIMIT 100",
            &[],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| Report { id: r.get(0), conversation_id: r.get(1), participants: r.get(2), reason: r.get(3), created_at: r.get(4) })
        .collect())
}

/// Closes a report as `reviewed` or `dismissed`.
pub async fn close_report(req: &Request<'_>, report_id: Uuid, status: &str, note: Option<&str>) -> Result<(), Refusal> {
    if !matches!(status, "reviewed" | "dismissed") || note.is_some_and(|n| n.chars().count() > 500) {
        return Err(Refusal::Invalid);
    }
    // Only a report this actor may see.
    if !reports(req).await?.iter().any(|r| r.id == report_id) {
        return Err(Refusal::Missing);
    }
    req.tx
        .execute_typed(
            "UPDATE conversation_reports
             SET status = $2, review_note = $3, reviewed_by_membership_id = app.current_membership_id(), reviewed_at = now()
             WHERE school_id = app.current_school_id() AND id = $1 AND status = 'open'",
            &[(&report_id, Type::UUID), (&status, Type::TEXT), (&note, Type::TEXT)],
        )
        .await?;
    Ok(())
}

pub struct ReviewPage {
    pub participants: String,
    pub posts: Vec<Post>,
}

/// FR-008: the director or an administrator reads a reported conversation they are not part of. The reason is
/// recorded and audited before anything is read; the page is what was written before the review, and there is
/// no continuing access.
pub async fn review(
    req: &Request<'_>,
    conversation_id: Uuid,
    reason: &str,
    key: Uuid,
    guardian_label: &str,
) -> Result<ReviewPage, Refusal> {
    if !valid_reason(reason) {
        return Err(Refusal::Invalid);
    }
    let report = reports(req)
        .await?
        .into_iter()
        .find(|r| r.conversation_id == conversation_id)
        .ok_or(Refusal::Missing)?;
    let new_id: Uuid = req.tx.query_typed("SELECT app.uuid_v7()", &[]).await?[0].get(0);
    let receipt = reserve_receipt(req, key, "conversations.review", Some(conversation_id), &json!([reason.trim()]), new_id).await?;
    if !receipt.replay {
        req.tx
            .execute_typed(
                "INSERT INTO conversation_reviews (id, school_id, conversation_id, actor_membership_id, reason, up_to_post_pos)
                 SELECT $1, c.school_id, c.id, app.current_membership_id(), $3, c.last_post_pos
                 FROM conversations c WHERE c.school_id = app.current_school_id() AND c.id = $2",
                &[(&receipt.id, Type::UUID), (&conversation_id, Type::UUID), (&reason.trim(), Type::TEXT)],
            )
            .await?;
        let audit = crate::audit::AuditEvent::new("conversation.reviewed", "conversation", conversation_id).reason(reason.trim());
        crate::audit::audit(&req.tx, req, req.request_id, &audit).await?;
    }
    let rows = req
        .tx
        .query_typed(
            "SELECT up_to_post_pos FROM conversation_reviews WHERE school_id = app.current_school_id() AND id = $1
               AND recorded_at > now() - interval '5 minutes'",
            &[(&receipt.id, Type::UUID)],
        )
        .await?;
    let up_to: i64 = rows.first().ok_or(Refusal::Missing)?.get(0);
    // shortcut: the last 200 messages; page the review if a conversation ever needs more.
    let mut posts = load_visible_posts(req, conversation_id, (up_to - 199).max(0), None, guardian_label).await?;
    posts.retain(|p| p.post_pos <= up_to);
    Ok(ReviewPage { participants: report.participants, posts })
}
