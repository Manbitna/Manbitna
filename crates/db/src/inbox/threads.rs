use chrono::{DateTime, Utc};
use domain::{Role, inbox::MAX_BODY};
use serde_json::json;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::context::Request;
use crate::inbox::{Refusal, access::PUBLISH_SCOPE, commands::reserve, notices::NOTICE_SCOPE};

pub(super) const THREAD_SCOPE: &str = include_str!("thread_scope.sql");
pub(super) const OFFICE_DUTIES: &str = include_str!("office_duties.sql");
pub(super) const HANDOVER_SCOPE: &str = "
    , handover_scope AS (
        SELECT t.id, t.school_id, t.created_at, t.state, t.assignee_id,
               CASE WHEN duties.primary_id IS NULL AND t.assignee_id IS NOT NULL
                    THEN 'backup_takeover' ELSE 'triage_claim' END AS handover_reason
        FROM thread_scope t JOIN office_duties duties ON duties.school_id = t.school_id
        JOIN context ctx ON ctx.school_id = t.school_id
        WHERE t.family_current AND t.teacher_membership_id IS NULL
          AND coalesce(duties.primary_id, duties.backup_id) = ctx.membership_id
          AND NOT EXISTS (
              SELECT FROM memberships m WHERE m.school_id = ctx.school_id AND m.id = t.assignee_id
              AND m.status = 'active' AND m.account_id IS NOT NULL
              AND daterange(m.starts_on, m.ends_on) @> ctx.school_day
          )
    )";

pub enum NewThread {
    NoticeReply { notice: Uuid, child: Option<Uuid> },
    OfficeEnquiry { child: Uuid },
    TeacherContact { child: Uuid, guardian: Uuid },
}

pub struct ThreadSummary {
    pub id: Uuid,
    pub title: Option<String>,
    pub label: String,
    pub resolved: bool,
    pub unassigned: bool,
    pub updated_at: DateTime<Utc>,
    pub can_resolve: bool,
    pub can_assign: bool,
    pub can_reply: bool,
    /// The office member in charge (005 FR-015), for school administration and the member themself only.
    pub assignee_id: Option<Uuid>,
    pub assignee: Option<String>,
    /// `enquiry`, `reply` (to a notice) or `contact` (a teacher wrote first); empty when nothing is shown.
    pub kind: String,
    /// The notice replied to; in a thread's detail, only when the viewer may open it.
    pub notice: Option<Uuid>,
    pub subject: Option<String>,
    pub child: Option<String>,
    /// The other party for the viewer; `None` is the school's administration (054 FR-017).
    pub counterpart: Option<String>,
    /// The viewer is the family or the employee the thread belongs to.
    pub own: bool,
    /// The thread belongs to a guardian, about `child`.
    pub guardian: bool,
    pub last_message: Option<String>,
    /// Messages of others since the viewer last opened it. Nobody else can see this (FR-043).
    pub unread: i64,
}

pub struct ThreadEntry {
    pub id: Uuid,
    pub kind: String,
    pub actor: String,
    /// Written by the viewer.
    pub mine: bool,
    pub text: Option<String>,
    pub at: DateTime<Utc>,
}

pub struct ThreadDetail {
    pub thread: ThreadSummary,
    pub entries: Vec<ThreadEntry>,
    pub next_cursor: Option<Uuid>,
}

fn valid_message(body: &str) -> bool {
    !body.trim().is_empty() && !body.contains('\0') && body.chars().count() <= MAX_BODY
}

pub async fn start_thread(
    req: &Request<'_>,
    target: NewThread,
    body: &str,
    title: Option<&str>,
    key: Uuid,
) -> Result<Uuid, Refusal> {
    if !valid_message(body) {
        return Err(Refusal::Invalid);
    }
    let title = domain::inbox::title(title).map_err(|()| Refusal::Invalid)?;
    let actor = &req.actor;
    let (notice, child, person, role, teacher, guardian) = match target {
        NewThread::NoticeReply { notice, child } => {
            if matches!(actor.role, Role::Guardian | Role::Student) != child.is_some() {
                return Err(Refusal::Forbidden);
            }
            let sql = format!(
                "{PUBLISH_SCOPE}{NOTICE_SCOPE}
                SELECT coalesce(ci.reply_to, n.author_id),
                       CASE WHEN ci.reply_to IS NOT NULL THEN 'teacher' ELSE n.attribution_kind END
                FROM readable r
                JOIN inbox_notices n ON n.school_id = app.current_school_id() AND n.id = r.id
                LEFT JOIN inbox_child_items ci ON ci.school_id = n.school_id AND ci.notice_id = n.id
                WHERE r.id = $1 AND r.is_recipient AND NOT r.archived
                  AND ($2::uuid IS NULL OR $2 = ANY(r.children))"
            );
            let rows = req
                .tx
                .query_typed(&sql, &[(&notice, Type::UUID), (&child, Type::UUID)])
                .await?;
            let row = rows.first().ok_or(Refusal::Missing)?;
            let author = row.get::<_, Option<Uuid>>(0);
            let teacher = if row.get::<_, &str>(1) == "teacher" {
                author
            } else {
                None
            };
            if teacher.is_some() && child.is_none() {
                return Err(Refusal::Forbidden);
            }
            (
                Some(notice),
                child,
                actor.person_id,
                actor.role,
                teacher,
                None,
            )
        }
        NewThread::OfficeEnquiry { child } => {
            if !matches!(actor.role, Role::Guardian | Role::Student) {
                return Err(Refusal::Forbidden);
            }
            (None, Some(child), actor.person_id, actor.role, None, None)
        }
        NewThread::TeacherContact { child, guardian } => {
            let today = crate::groups::today(req).await?;
            if actor.role != Role::Teacher
                || !crate::relationships::teacher::reaches_student(
                    &req.tx,
                    actor.person_id,
                    child,
                    today,
                )
                .await
            {
                return Err(Refusal::Forbidden);
            }
            let rows = req.tx.query_typed(
                "SELECT person_id FROM guardians WHERE school_id = app.current_school_id() AND id = $1",
                &[(&guardian, Type::UUID)],
            ).await?;
            let row = rows.first().ok_or(Refusal::Missing)?;
            (
                None,
                Some(child),
                row.get(0),
                Role::Guardian,
                Some(actor.membership_id),
                Some(guardian),
            )
        }
    };
    if role == Role::Student && super::student_question_scope(req).await?.map(|s| s.id) != child {
        return Err(Refusal::Forbidden);
    }
    let link = if let (Role::Guardian, Some(child)) = (role, child) {
        let sql = format!("{PUBLISH_SCOPE}
            SELECT gl.id FROM context ctx JOIN guardians g ON g.school_id = ctx.school_id AND g.person_id = $1
            JOIN guardian_links gl ON gl.school_id = g.school_id AND gl.guardian_id = g.id AND gl.student_id = $2
            WHERE gl.verified_at IS NOT NULL AND daterange(gl.starts_on, gl.ends_on) @> ctx.school_day");
        let rows = req
            .tx
            .query_typed(&sql, &[(&person, Type::UUID), (&child, Type::UUID)])
            .await?;
        Some(rows.first().ok_or(Refusal::Missing)?.get::<_, Uuid>(0))
    } else {
        None
    };
    let cmd = reserve(
        req,
        "inbox.start_thread",
        key,
        &json!([notice, child, guardian, body, title]),
        None,
        1,
    )
    .await?;
    // FR-042: one thread per notice, person and child; the unique index decides who opened it.
    let existing = async || -> Result<Option<Uuid>, Refusal> {
        let Some(notice) = notice else { return Ok(None) };
        let rows = req
            .tx
            .query_typed(
                "SELECT id FROM inbox_threads WHERE school_id = app.current_school_id() AND notice_id = $1
                   AND participant_person_id = $2 AND participant_role::text = $3 AND child_id IS NOT DISTINCT FROM $4",
                &[(&notice, Type::UUID), (&person, Type::UUID), (&role.as_str(), Type::TEXT), (&child, Type::UUID)],
            )
            .await?;
        Ok(rows.first().map(|r| r.get(0)))
    };
    if cmd.replay {
        let id = existing().await?.unwrap_or(cmd.id);
        return thread_summary(req, id).await?.map(|_| id).ok_or(Refusal::Missing);
    }

    let sql = format!("{PUBLISH_SCOPE}{OFFICE_DUTIES},
        created AS (
            INSERT INTO inbox_threads (id, school_id, notice_id, participant_person_id, participant_role,
                                       child_id, guardian_link_id, teacher_membership_id, title)
            SELECT $1, ctx.school_id, $2, $3, $4::text::role, $5, $6, $7, $9 FROM context ctx
            ON CONFLICT DO NOTHING RETURNING school_id, id, teacher_membership_id
        ), events AS (
            INSERT INTO inbox_thread_events (id, school_id, thread_id, sequence, kind, assignee_id, actor_id, reason)
            SELECT app.uuid_v7(), t.school_id, t.id, 1, 'opened', NULL, app.current_membership_id(), 'created'
            FROM created t
            UNION ALL
            SELECT app.uuid_v7(), t.school_id, t.id, 2, 'assigned', coalesce(duty.primary_id, duty.backup_id),
                   app.current_membership_id(), 'default_assignment'
            FROM created t JOIN office_duties duty ON duty.school_id = t.school_id
            WHERE t.teacher_membership_id IS NULL AND coalesce(duty.primary_id, duty.backup_id) IS NOT NULL
        )
        INSERT INTO inbox_messages (id, school_id, thread_id, actor_id, body)
        SELECT app.uuid_v7(), t.school_id, t.id, app.current_membership_id(), $8 FROM created t RETURNING thread_id");
    let rows = req
        .tx
        .query_typed(
            &sql,
            &[
                (&cmd.id, Type::UUID),
                (&notice, Type::UUID),
                (&person, Type::UUID),
                (&role.as_str(), Type::TEXT),
                (&child, Type::UUID),
                (&link, Type::UUID),
                (&teacher, Type::UUID),
                (&body, Type::TEXT),
                (&title, Type::TEXT),
            ],
        )
        .await?;
    if rows.is_empty() {
        let id = existing().await?.ok_or(Refusal::Revision)?;
        send_thread_message(req, id, body, key).await?;
        return Ok(id);
    }
    crate::audit::audit(
        &req.tx,
        req,
        req.request_id,
        &crate::audit::AuditEvent::new("thread.opened", "thread", cmd.id),
    )
    .await?;
    Ok(cmd.id)
}

fn summary(row: &tokio_postgres::Row) -> ThreadSummary {
    ThreadSummary {
        id: row.get("id"),
        title: row.get("title"),
        label: row.get("participant_name"),
        resolved: row.get::<_, &str>("state") == "resolved",
        unassigned: row.get::<_, &str>("state") == "unassigned",
        updated_at: row.get("updated_at"),
        can_resolve: row.get("can_resolve"),
        can_assign: row.get("can_assign"),
        can_reply: row.get("can_reply"),
        assignee_id: row.get("shown_assignee"),
        assignee: row.get("assignee_name"),
        kind: row.get("kind"),
        notice: row.get("notice_id"),
        subject: row.get("notice_subject"),
        child: row.get("child_name"),
        counterpart: row.get("counterpart"),
        own: row.get("own"),
        guardian: row.get("guardian"),
        last_message: row.get("last_message"),
        unread: row.get("unread"),
    }
}

/// The private columns of a summary for a row that shows none of its content.
const NOTHING_SHOWN: &str = "NULL::uuid AS shown_assignee, NULL::text AS assignee_name, ''::text AS kind,
           NULL::uuid AS notice_id, NULL::text AS notice_subject, NULL::text AS child_name, NULL::text AS counterpart,
           false AS own, false AS guardian, NULL::text AS last_message, 0::bigint AS unread";

const SUMMARY: &str = "
    SELECT t.id, t.title, t.participant_name, t.state, coalesce(t.assignee_id = ctx.membership_id, false) AND t.state <> 'resolved' AS can_resolve,
           coalesce(t.assignee_id = ctx.membership_id, false) AND ctx.actor_role IN ('director', 'administrator') AS can_assign,
           true AS can_reply,
           assignee.id AS shown_assignee, assignee.name AS assignee_name,
           CASE WHEN t.notice_id IS NOT NULL THEN 'reply' WHEN t.teacher_membership_id IS NOT NULL THEN 'contact' ELSE 'enquiry' END AS kind,
           t.notice_id,
           (SELECT coalesce(r.title, nullif(left(btrim(split_part(btrim(r.body), E'\n', 1)), 80), '')) FROM inbox_notice_revisions r
             WHERE r.school_id = t.school_id AND r.notice_id = t.notice_id AND r.body IS NOT NULL
             ORDER BY r.sequence DESC LIMIT 1) AS notice_subject,
           (SELECT coalesce(p.name_ar, p.name_latin) FROM students s JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id
             WHERE s.school_id = t.school_id AND s.id = t.child_id) AS child_name,
           CASE WHEN NOT viewer.own THEN t.participant_name ELSE (
               SELECT coalesce(p.name_ar, p.name_latin) FROM memberships m
               JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id
               WHERE m.school_id = t.school_id AND m.id = t.teacher_membership_id) END AS counterpart,
           viewer.own, t.participant_role = 'guardian' AS guardian,
           (SELECT left(regexp_replace(m.body, '\\s+', ' ', 'g'), 160) FROM inbox_messages m
             WHERE m.school_id = t.school_id AND m.thread_id = t.id ORDER BY m.sent_at DESC, m.id DESC LIMIT 1) AS last_message,
           (SELECT count(*) FROM inbox_messages m
             WHERE m.school_id = t.school_id AND m.thread_id = t.id AND m.actor_id <> ctx.membership_id
               AND m.sent_at > coalesce((SELECT seen.read_at FROM inbox_thread_reads seen WHERE seen.school_id = t.school_id
                   AND seen.thread_id = t.id AND seen.membership_id = ctx.membership_id), '-infinity')) AS unread,
           greatest(t.created_at,
              (SELECT max(m.sent_at) FROM inbox_messages m WHERE m.school_id = t.school_id AND m.thread_id = t.id),
              (SELECT max(e.recorded_at) FROM inbox_thread_events e WHERE e.school_id = t.school_id AND e.thread_id = t.id))
           AS updated_at
    FROM thread_membership t JOIN context ctx ON ctx.school_id = t.school_id
    CROSS JOIN LATERAL (
        SELECT t.participant_person_id = ctx.person_id AND t.participant_role::text = ctx.actor_role AS own
    ) viewer
    LEFT JOIN LATERAL (
        SELECT m.id, coalesce(p.name_ar, p.name_latin) AS name FROM memberships m
        JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id
        WHERE m.school_id = t.school_id AND m.id = t.assignee_id
          AND (ctx.actor_role IN ('director', 'administrator') OR m.id = ctx.membership_id)
    ) assignee ON true
    WHERE t.participant AND t.family_current ";

/// A thread to take over: who it is with and what it says stay closed until it is taken (054 FR-017).
fn handover_summary() -> String {
    format!(
        "SELECT t.id, NULL::text AS title, ''::text AS participant_name,
                CASE WHEN t.assignee_id IS NULL THEN 'unassigned' ELSE t.state END AS state,
                false AS can_resolve, true AS can_assign, false AS can_reply, {NOTHING_SHOWN},
                greatest(t.created_at,
                   (SELECT max(m.sent_at) FROM inbox_messages m WHERE m.school_id = t.school_id AND m.thread_id = t.id),
                   (SELECT max(e.recorded_at) FROM inbox_thread_events e WHERE e.school_id = t.school_id AND e.thread_id = t.id))
                AS updated_at
         FROM handover_scope t"
    )
}

async fn thread_summary(req: &Request<'_>, id: Uuid) -> Result<Option<ThreadSummary>, Refusal> {
    let sql = format!("{PUBLISH_SCOPE}{THREAD_SCOPE}{SUMMARY} AND t.id = $1");
    Ok(req
        .tx
        .query_typed(&sql, &[(&id, Type::UUID)])
        .await?
        .first()
        .map(summary))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ThreadView {
    Mine,
    Office,
    Handover,
}

impl ThreadView {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "mine" => Some(Self::Mine),
            "office" => Some(Self::Office),
            "handover" => Some(Self::Handover),
            _ => None,
        }
    }
}

pub async fn list_threads(
    req: &Request<'_>,
    after: Option<Uuid>,
    limit: i64,
) -> Result<Vec<ThreadSummary>, Refusal> {
    list_thread_view(req, ThreadView::Mine, after, limit).await
}

pub async fn list_thread_view(
    req: &Request<'_>,
    view: ThreadView,
    after: Option<Uuid>,
    limit: i64,
) -> Result<Vec<ThreadSummary>, Refusal> {
    if view == ThreadView::Handover && !req.actor.role.is_office() {
        return Err(Refusal::Forbidden);
    }
    let page = "AND ($1::uuid IS NULL OR t.id < $1) ORDER BY t.id DESC LIMIT $2";
    let sql = match view {
        ThreadView::Mine => format!("{PUBLISH_SCOPE}{THREAD_SCOPE}{SUMMARY}{page}"),
        ThreadView::Office => format!("{PUBLISH_SCOPE}{THREAD_SCOPE}{SUMMARY}
            AND t.teacher_membership_id IS NULL AND t.assignee_id = ctx.membership_id {page}"),
        ThreadView::Handover => format!("{PUBLISH_SCOPE}{THREAD_SCOPE}{OFFICE_DUTIES}{HANDOVER_SCOPE}
            {} WHERE true {page}", handover_summary()),
    };
    let rows = req
        .tx
        .query_typed(&sql, &[(&after, Type::UUID), (&limit, Type::INT8)])
        .await?;
    let allowed =
        req.actor.role != Role::Student || super::student_question_scope(req).await?.is_some();
    Ok(rows
        .iter()
        .map(|row| {
            let mut item = summary(row);
            item.can_reply &= allowed;
            item
        })
        .collect())
}

/// 054: a view ordered by newest activity, for the one list, which pages by time.
pub(crate) async fn recent_threads(
    req: &Request<'_>,
    view: ThreadView,
    unread_only: bool,
    before: Option<DateTime<Utc>>,
    limit: i64,
) -> Result<Vec<ThreadSummary>, Refusal> {
    let inner = match view {
        ThreadView::Mine => format!("{PUBLISH_SCOPE}{THREAD_SCOPE},
            listed AS ({SUMMARY})"),
        ThreadView::Office => format!("{PUBLISH_SCOPE}{THREAD_SCOPE},
            listed AS ({SUMMARY} AND t.teacher_membership_id IS NULL AND t.assignee_id = ctx.membership_id)"),
        ThreadView::Handover => {
            if !req.actor.role.is_office() {
                return Ok(Vec::new());
            }
            format!("{PUBLISH_SCOPE}{THREAD_SCOPE}{OFFICE_DUTIES}{HANDOVER_SCOPE},
            listed AS (
                {}
            )", handover_summary())
        }
    };
    let sql = format!("{inner}
        SELECT * FROM listed WHERE ($1::timestamptz IS NULL OR updated_at < $1) AND (NOT $3 OR unread > 0)
        ORDER BY updated_at DESC, id DESC LIMIT $2");
    let rows = req
        .tx
        .query_typed(&sql, &[(&before, Type::TIMESTAMPTZ), (&limit, Type::INT8), (&unread_only, Type::BOOL)])
        .await?;
    let allowed =
        req.actor.role != Role::Student || super::student_question_scope(req).await?.is_some();
    Ok(rows
        .iter()
        .map(|row| {
            let mut item = summary(row);
            item.can_reply &= allowed;
            item
        })
        .collect())
}

pub async fn get_thread(
    req: &Request<'_>,
    id: Uuid,
    after: Option<Uuid>,
    limit: i64,
) -> Result<ThreadDetail, Refusal> {
    let mut thread = thread_summary(req, id).await?.ok_or(Refusal::Missing)?;
    if req.actor.role == Role::Student {
        thread.can_reply = super::student_question_scope(req).await?.is_some();
    }
    if let Some(notice) = thread.notice
        && super::get_notice(req, notice).await?.is_none()
    {
        thread.notice = None;
    }
    let (entries, next_cursor) = read_page(req, id, after, limit, None).await?;
    if after.is_none() {
        mark_read(req, id).await?;
        thread.unread = 0;
    }
    Ok(ThreadDetail {
        thread,
        entries,
        next_cursor,
    })
}

/// FR-043: the viewer has seen everything there is now. Row security keeps the row theirs alone.
async fn mark_read(req: &Request<'_>, id: Uuid) -> Result<(), Refusal> {
    req.tx
        .execute_typed(
            "INSERT INTO inbox_thread_reads (school_id, thread_id, membership_id, read_at)
             SELECT m.school_id, m.thread_id, app.current_membership_id(), max(m.sent_at) FROM inbox_messages m
             WHERE m.school_id = app.current_school_id() AND m.thread_id = $1 GROUP BY m.school_id, m.thread_id
             ON CONFLICT (school_id, thread_id, membership_id) DO UPDATE SET read_at = excluded.read_at
             WHERE inbox_thread_reads.read_at < excluded.read_at",
            &[(&id, Type::UUID)],
        )
        .await?;
    Ok(())
}

/// How many of the viewer's threads hold something they have not seen (054 FR-020).
pub(crate) async fn unread_threads(req: &Request<'_>) -> Result<i64, Refusal> {
    let sql = format!("{PUBLISH_SCOPE}{THREAD_SCOPE}, listed AS ({SUMMARY}) SELECT count(*) FROM listed WHERE unread > 0");
    Ok(req.tx.query_typed(&sql, &[]).await?[0].get(0))
}

/// FR-042: the viewer's own threads from this notice, with the child each one is about.
pub async fn reply_threads(req: &Request<'_>, notice: Uuid) -> Result<Vec<(Option<Uuid>, Uuid)>, Refusal> {
    let sql = format!(
        "{PUBLISH_SCOPE}{THREAD_SCOPE}
         SELECT t.child_id, t.id FROM thread_membership t JOIN context ctx ON ctx.school_id = t.school_id
         WHERE t.notice_id = $1 AND t.family_current
           AND t.participant_person_id = ctx.person_id AND t.participant_role::text = ctx.actor_role
         ORDER BY t.id"
    );
    Ok(req.tx.query_typed(&sql, &[(&notice, Type::UUID)]).await?.iter().map(|r| (r.get(0), r.get(1))).collect())
}

async fn read_page(
    req: &Request<'_>,
    id: Uuid,
    after: Option<Uuid>,
    limit: i64,
    review: Option<Uuid>,
) -> Result<(Vec<ThreadEntry>, Option<Uuid>), Refusal> {
    let sql = format!("{PUBLISH_SCOPE}{THREAD_SCOPE},
        permitted AS (
            SELECT t.*, review.recorded_at AS reviewed_at
            FROM thread_membership t JOIN context ctx ON ctx.school_id = t.school_id
            LEFT JOIN inbox_thread_events review ON review.school_id = t.school_id AND review.thread_id = t.id
              AND review.id = $4 AND review.actor_id = ctx.membership_id AND review.kind = 'reviewed'
              AND review.recorded_at > now() - interval '5 minutes'
              AND ctx.actor_role IN ('director', 'administrator')
            WHERE t.id = $1 AND (($4::uuid IS NULL AND t.participant AND t.family_current) OR review.id IS NOT NULL)
        ),
        entries AS (
            SELECT m.id, m.school_id, m.actor_id, 'message' AS kind, m.body AS text, m.sent_at AS at
            FROM permitted t JOIN inbox_messages m ON m.school_id = t.school_id AND m.thread_id = t.id
            WHERE t.reviewed_at IS NULL OR m.sent_at < t.reviewed_at
            UNION ALL
            SELECT e.id, e.school_id, e.actor_id, e.kind, CASE WHEN e.kind = 'reviewed' THEN e.reason END, e.recorded_at
            FROM permitted t JOIN inbox_thread_events e ON e.school_id = t.school_id AND e.thread_id = t.id
            WHERE (t.reviewed_at IS NULL OR e.recorded_at < t.reviewed_at)
              -- FR-043: a family reads the messages and who looked at them, not the office's handling.
              AND (e.kind = 'reviewed' OR app.current_actor_role() NOT IN ('guardian', 'student'))
        )
        SELECT e.id, e.kind, e.text, e.at, coalesce(p.name_ar, p.name_latin) AS actor,
               m.person_id = app.current_person_id() AND m.role::text = app.current_actor_role() AS mine
        FROM entries e JOIN memberships m ON m.school_id = e.school_id AND m.id = e.actor_id
        JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id
        WHERE $2::uuid IS NULL OR (e.at, e.id) < (SELECT x.at, x.id FROM entries x WHERE x.id = $2)
        ORDER BY e.at DESC, e.id DESC LIMIT $3");
    let rows = req
        .tx
        .query_typed(
            &sql,
            &[
                (&id, Type::UUID),
                (&after, Type::UUID),
                (&(limit + 1), Type::INT8),
                (&review, Type::UUID),
            ],
        )
        .await?;
    let entries = rows
        .iter()
        .take(limit as usize)
        .map(|r| ThreadEntry {
            id: r.get("id"),
            kind: r.get("kind"),
            actor: r.get("actor"),
            mine: r.get("mine"),
            text: r.get("text"),
            at: r.get("at"),
        })
        .collect();
    let next_cursor = (rows.len() > limit as usize).then(|| rows[limit as usize - 1].get("id"));
    Ok((entries, next_cursor))
}

pub async fn send_thread_message(
    req: &Request<'_>,
    id: Uuid,
    body: &str,
    key: Uuid,
) -> Result<(), Refusal> {
    if req.actor.role == Role::Student && super::student_question_scope(req).await?.is_none() {
        return Err(Refusal::Forbidden);
    }
    if !valid_message(body) {
        return Err(Refusal::Invalid);
    }
    let receipt = reserve(req, "inbox.reply", key, &json!([id, body]), Some(id), 1).await?;
    if receipt.replay {
        return thread_summary(req, id)
            .await?
            .map(|_| ())
            .ok_or(Refusal::Missing);
    }
    req.tx
        .query_typed(
            "SELECT pg_advisory_xact_lock(hashtextextended($1::uuid::text, 6178))",
            &[(&id, Type::UUID)],
        )
        .await?;
    let sql = format!("{PUBLISH_SCOPE}{THREAD_SCOPE},
        permitted AS (
            SELECT t.* FROM thread_membership t WHERE t.id = $1 AND t.participant AND t.family_current
        ), reopened AS (
            INSERT INTO inbox_thread_events (id, school_id, thread_id, sequence, kind, actor_id, reason, recorded_at)
            SELECT app.uuid_v7(), t.school_id, t.id, 1 + (SELECT max(e.sequence) FROM inbox_thread_events e
                WHERE e.school_id = t.school_id AND e.thread_id = t.id), 'opened', app.current_membership_id(), 'participant_replied', clock_timestamp()
            FROM permitted t JOIN context ctx ON ctx.school_id = t.school_id
            WHERE t.state = 'resolved' AND t.teacher_membership_id IS NULL
              AND t.participant_person_id = ctx.person_id AND t.participant_role::text = ctx.actor_role
        )
        INSERT INTO inbox_messages (id, school_id, thread_id, actor_id, body, sent_at)
        SELECT app.uuid_v7(), t.school_id, t.id, app.current_membership_id(), $2, clock_timestamp() FROM permitted t RETURNING id");
    let rows = req
        .tx
        .query_typed(&sql, &[(&id, Type::UUID), (&body, Type::TEXT)])
        .await?;
    if rows.is_empty() {
        return Err(Refusal::Missing);
    }
    Ok(())
}

pub enum ThreadAction {
    Assign(Uuid),
    Resolve,
}

pub async fn change_thread(
    req: &Request<'_>,
    id: Uuid,
    action: ThreadAction,
    key: Uuid,
) -> Result<(), Refusal> {
    let (kind, assignee, reason) = match action {
        ThreadAction::Assign(id) => ("assigned", Some(id), "assigned_by_office"),
        ThreadAction::Resolve => ("resolved", None, "resolved_by_assignee"),
    };
    let receipt = reserve(req, kind, key, &json!([id, assignee]), Some(id), 1).await?;
    if receipt.replay {
        return thread_summary(req, id)
            .await?
            .map(|_| ())
            .ok_or(Refusal::Missing);
    }
    req.tx
        .query_typed(
            "SELECT pg_advisory_xact_lock(hashtextextended($1::uuid::text, 6178))",
            &[(&id, Type::UUID)],
        )
        .await?;
    // FR-015: giving a thread to the person who has it changes nothing.
    if let Some(assignee) = assignee
        && thread_summary(req, id).await?.is_some_and(|t| t.can_assign && t.assignee_id == Some(assignee))
    {
        return Ok(());
    }
    let sql = format!("{PUBLISH_SCOPE}{THREAD_SCOPE}{OFFICE_DUTIES}{HANDOVER_SCOPE}
        INSERT INTO inbox_thread_events (id, school_id, thread_id, sequence, kind, assignee_id, actor_id, reason, recorded_at)
        SELECT app.uuid_v7(), t.school_id, t.id, 1 + (SELECT max(e.sequence) FROM inbox_thread_events e
                   WHERE e.school_id = t.school_id AND e.thread_id = t.id), $2, $3, ctx.membership_id,
                   coalesce(h.handover_reason, $4), clock_timestamp()
        FROM thread_membership t JOIN context ctx ON ctx.school_id = t.school_id
        LEFT JOIN handover_scope h ON h.school_id = t.school_id AND h.id = t.id
        WHERE t.id = $1 AND t.family_current AND t.teacher_membership_id IS NULL
          AND CASE $2
            WHEN 'assigned' THEN ctx.actor_role IN ('director', 'administrator')
              AND (t.assignee_id = ctx.membership_id OR (h.id IS NOT NULL AND $3 = ctx.membership_id))
              AND EXISTS (
                SELECT FROM memberships m WHERE m.school_id = ctx.school_id AND m.id = $3
                    AND m.status = 'active' AND m.role IN ('director', 'administrator', 'teacher', 'finance_officer')
                    AND daterange(m.starts_on, m.ends_on) @> ctx.school_day)
            WHEN 'resolved' THEN t.assignee_id = ctx.membership_id AND t.state <> 'resolved'
          END
        RETURNING reason");
    let rows = req
        .tx
        .query_typed(
            &sql,
            &[
                (&id, Type::UUID),
                (&kind, Type::TEXT),
                (&assignee, Type::UUID),
                (&reason, Type::TEXT),
            ],
        )
        .await?;
    let reason: &str = rows.first().ok_or(Refusal::Missing)?.get(0);
    let audit = crate::audit::AuditEvent::new(&format!("thread.{kind}"), "thread", id)
        .reason(reason)
        .change("assignee_id", serde_json::Value::Null, json!(assignee));
    crate::audit::audit(&req.tx, req, req.request_id, &audit).await?;
    Ok(())
}

/// Whom the actor gave this thread to, while theirs is still its latest assignment: they usually can no
/// longer open it (FR-015).
pub async fn assigned_to(req: &Request<'_>, id: Uuid) -> Result<Option<String>, Refusal> {
    let rows = req
        .tx
        .query_typed(
            "SELECT coalesce(p.name_ar, p.name_latin) FROM (
                 SELECT e.assignee_id, e.actor_id FROM inbox_thread_events e
                 WHERE e.school_id = app.current_school_id() AND e.thread_id = $1 AND e.kind = 'assigned'
                 ORDER BY e.sequence DESC LIMIT 1) latest
             JOIN memberships m ON m.school_id = app.current_school_id() AND m.id = latest.assignee_id
             JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id
             WHERE latest.actor_id = app.current_membership_id() AND app.current_actor_role() IN ('director', 'administrator')",
            &[(&id, Type::UUID)],
        )
        .await?;
    Ok(rows.first().map(|r| r.get(0)))
}

/// Records the reason before loading a private page. A duplicate command can only
/// fetch the original page under the same active office membership for five minutes.
pub async fn review_thread(
    req: &Request<'_>,
    id: Uuid,
    after: Option<Uuid>,
    reason: &str,
    key: Uuid,
) -> Result<ThreadDetail, Refusal> {
    if !req.actor.role.is_office() {
        return Err(Refusal::Forbidden);
    }
    if reason.trim().is_empty() || reason.contains('\0') || reason.chars().count() > 500 {
        return Err(Refusal::Invalid);
    }
    let receipt = reserve(
        req,
        "inbox.review_thread",
        key,
        &json!([id, after, reason]),
        None,
        1,
    )
    .await?;
    req.tx
        .query_typed(
            "SELECT pg_advisory_xact_lock(hashtextextended($1::uuid::text, 6178))",
            &[(&id, Type::UUID)],
        )
        .await?;
    if !receipt.replay {
        let changes = req.tx.execute_typed(
            "INSERT INTO inbox_thread_events (id, school_id, thread_id, sequence, kind, actor_id, reason, recorded_at)
             SELECT $2, t.school_id, t.id, 1 + (SELECT max(e.sequence) FROM inbox_thread_events e
                        WHERE e.school_id = t.school_id AND e.thread_id = t.id), 'reviewed',
                    app.current_membership_id(), $3, clock_timestamp()
             FROM inbox_threads t WHERE t.school_id = app.current_school_id() AND t.id = $1",
            &[(&id, Type::UUID), (&receipt.id, Type::UUID), (&reason, Type::TEXT)],
        ).await?;
        if changes != 1 {
            return Err(Refusal::Missing);
        }
        let audit = crate::audit::AuditEvent::new("thread.reviewed", "thread", id).reason(reason);
        crate::audit::audit(&req.tx, req, req.request_id, &audit).await?;
    }
    let sql = format!("{PUBLISH_SCOPE}{THREAD_SCOPE}
        SELECT t.id, t.title, t.participant_name, t.state, false AS can_resolve, false AS can_assign,
               false AS can_reply, {NOTHING_SHOWN}, e.recorded_at AS updated_at
        FROM thread_membership t JOIN inbox_thread_events e ON e.school_id = t.school_id AND e.thread_id = t.id
        WHERE t.id = $1 AND e.id = $2 AND e.kind = 'reviewed' AND e.actor_id = app.current_membership_id()
          AND e.recorded_at > now() - interval '5 minutes'");
    let rows = req
        .tx
        .query_typed(&sql, &[(&id, Type::UUID), (&receipt.id, Type::UUID)])
        .await?;
    let thread = rows.first().map(summary).ok_or(Refusal::Missing)?;
    let (entries, next_cursor) = read_page(req, id, after, 25, Some(receipt.id)).await?;
    Ok(ThreadDetail {
        thread,
        entries,
        next_cursor,
    })
}
