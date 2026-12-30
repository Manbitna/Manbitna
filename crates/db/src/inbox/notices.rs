use chrono::{DateTime, Utc};
use domain::{
    Role,
    inbox::{ChildItem, Content, Flags, GroupRecipients, Selection},
    notifications::Event,
};
use serde_json::{Value, json};
use tokio_postgres::{
    Row,
    types::{ToSql, Type},
};
use uuid::Uuid;

use crate::inbox::{Refusal, access::PUBLISH_SCOPE, commands::reserve};
use crate::{Error, context::Request};

const DRAFT_FIELDS: &str = "id, revision, title, body, mode, group_ids, staff_ids, group_recipients,
    important, request_acknowledgement, pin_until, discussion_enabled, student_ids, item";
pub(super) const NOTICE_SCOPE: &str = include_str!("read_notice.sql");

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Draft {
    pub id: Uuid,
    pub revision: i32,
    pub content: Content,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NoticeRef {
    pub id: Uuid,
    pub sequence: i32,
}

#[derive(Clone, Debug)]
pub struct Notice {
    pub reference: NoticeRef,
    pub title: Option<String>,
    pub body: String,
    pub published_at: DateTime<Utc>,
    pub attribution_kind: String,
    pub attribution_label: String,
    /// Who wrote an office notice, for school administration only (FR-041).
    pub author: Option<String>,
    pub flags: Flags,
    pub class_labels: Vec<String>,
    pub children: Vec<Uuid>,
    pub pinned: bool,
    pub is_recipient: bool,
    pub is_sender: bool,
    pub can_correct: bool,
    pub state: String,
    pub archived: bool,
    pub corrected_at: Option<DateTime<Utc>>,
    pub last_reminded_at: Option<DateTime<Utc>>,
    pub discussion_conversation_id: Option<Uuid>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoticeView {
    #[default]
    Received,
    /// The received notices not opened yet.
    Unread,
    Sent,
    Archived,
}

impl NoticeView {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Received => "received",
            Self::Unread => "unread",
            Self::Sent => "sent",
            Self::Archived => "archived",
        }
    }
}

pub struct NoticeList {
    pub items: Vec<Notice>,
    /// Every notice of the view, whatever the page.
    pub total: i64,
    pub unread_count: i64,
    pub next_cursor: Option<Uuid>,
}

fn draft_from(row: &Row) -> Result<Draft, Refusal> {
    let selection = match row.get::<_, &str>("mode") {
        "all_staff" => Selection::AllStaff,
        "teachers_only" => Selection::TeachersOnly,
        "selected_staff" => Selection::SelectedStaff(row.get("staff_ids")),
        "all_guardians" => Selection::AllGuardians,
        "groups" => Selection::Groups {
            ids: row.get("group_ids"),
            recipients: row
                .get::<_, Option<&str>>("group_recipients")
                .and_then(GroupRecipients::parse),
        },
        "pupils" => Selection::Pupils {
            ids: row.get("student_ids"),
            item: row
                .get::<_, Option<Value>>("item")
                .map(|item| item_from(&item))
                .transpose()?,
        },
        _ => return Err(Error::Data("unknown inbox audience mode".into()).into()),
    };
    Ok(Draft {
        id: row.get("id"),
        revision: row.get("revision"),
        content: Content {
            title: row.get("title"),
            body: row.get("body"),
            selection,
            flags: flags(row),
        },
    })
}

/// The draft keeps the item type's settings as one object; the publication copies them per pupil.
fn item_json(item: &ChildItem) -> Value {
    json!({
        "type": item.item_type, "urgent": item.urgent, "event": item.event.code(),
        "category": item.event.category().code(),
        "attendanceGuardiansOnly": item.attendance_guardians_only,
        "teachersMaySend": item.teachers_may_send, "replyTo": item.reply_to,
    })
}

fn item_from(value: &Value) -> Result<ChildItem, Refusal> {
    let invalid = || Refusal::Db(Error::Data("invalid child item on a draft".into()));
    Ok(ChildItem {
        item_type: value["type"].as_str().ok_or_else(invalid)?.into(),
        urgent: value["urgent"].as_bool().ok_or_else(invalid)?,
        event: value["event"]
            .as_str()
            .and_then(Event::parse)
            .ok_or_else(invalid)?,
        attendance_guardians_only: value["attendanceGuardiansOnly"].as_bool().unwrap_or(false),
        teachers_may_send: value["teachersMaySend"].as_bool().unwrap_or(false),
        reply_to: value["replyTo"].as_str().and_then(|v| v.parse().ok()),
    })
}

fn flags(row: &Row) -> Flags {
    Flags {
        important: row.get("important"),
        request_acknowledgement: row.get("request_acknowledgement"),
        pin_until: row.get("pin_until"),
        discussion_enabled: row.get("discussion_enabled"),
    }
}

fn publisher(req: &Request<'_>, content: &Content) -> Result<(), Refusal> {
    let role = req.actor.role;
    let teacher_may = match &content.selection {
        Selection::Groups { .. } => true,
        Selection::Pupils { item, .. } => item.as_ref().is_none_or(|i| i.teachers_may_send),
        _ => false,
    };
    if !role.is_office() && (role != Role::Teacher || !teacher_may) {
        return Err(Refusal::Forbidden);
    }
    if !content.fits_draft() || content.selection.item().is_some_and(|i| !i.valid_type()) {
        return Err(Refusal::Invalid);
    }
    // A per-pupil audience is always private to each family (FR-031).
    if content.flags.discussion_enabled && matches!(content.selection, Selection::Pupils { .. }) {
        return Err(Refusal::Invalid);
    }
    if content.flags.discussion_enabled
        && content.selection.group_recipients() == Some(GroupRecipients::Students)
    {
        return Err(Refusal::Invalid);
    }
    Ok(())
}

pub async fn get_draft(req: &Request<'_>, id: Uuid) -> Result<Draft, Refusal> {
    let sql = format!("SELECT {DRAFT_FIELDS} FROM inbox_drafts
        WHERE id = $1 AND school_id = app.current_school_id() AND owner_id = app.current_membership_id()
          AND published_notice_id IS NULL");
    let rows = req.tx.query_typed(&sql, &[(&id, Type::UUID)]).await?;
    draft_from(rows.first().ok_or(Refusal::Missing)?)
}

pub async fn list_drafts(
    req: &Request<'_>,
    after: Option<Uuid>,
    limit: i64,
) -> Result<Vec<Draft>, Refusal> {
    let sql = format!(
        "SELECT {DRAFT_FIELDS} FROM inbox_drafts
        WHERE school_id = app.current_school_id() AND owner_id = app.current_membership_id()
          AND published_notice_id IS NULL AND ($1::uuid IS NULL OR id > $1)
        ORDER BY id LIMIT $2"
    );
    let rows = req
        .tx
        .query_typed(&sql, &[(&after, Type::UUID), (&limit, Type::INT8)])
        .await?;
    rows.iter().map(draft_from).collect()
}

fn command_payload(content: &Content) -> Value {
    json!([
        content.body,
        content.selection.mode(),
        content.selection.group_ids(),
        content.selection.staff_ids(),
        content
            .selection
            .group_recipients()
            .map(GroupRecipients::as_str),
        content.flags.important,
        content.flags.request_acknowledgement,
        content.flags.pin_until.map(|d| d.to_string()),
        content.flags.discussion_enabled,
        content.selection.student_ids(),
        content.selection.item().map(item_json),
        content.title
    ])
}

pub async fn create_draft(
    req: &Request<'_>,
    key: Uuid,
    content: &Content,
) -> Result<Draft, Refusal> {
    publisher(req, content)?;
    let mut content = content.clone();
    content.selection.canonicalise();
    let receipt = reserve(
        req,
        "inbox.create_draft",
        key,
        &command_payload(&content),
        None,
        1,
    )
    .await?;
    if receipt.replay {
        get_draft(req, receipt.id).await?;
    } else {
        write_draft(req, receipt.id, None, &content).await?;
    }
    Ok(Draft {
        id: receipt.id,
        revision: receipt.revision,
        content,
    })
}

pub async fn save_draft(
    req: &Request<'_>,
    id: Uuid,
    expected: i32,
    key: Uuid,
    content: &Content,
) -> Result<Draft, Refusal> {
    publisher(req, content)?;
    let revision = expected
        .checked_add(1)
        .filter(|n| *n > 1)
        .ok_or(Refusal::Invalid)?;
    let mut content = content.clone();
    content.selection.canonicalise();
    let payload = json!([id, expected, command_payload(&content)]);
    let receipt = reserve(req, "inbox.save_draft", key, &payload, Some(id), revision).await?;
    let draft = get_draft(req, id).await?;
    if !receipt.replay {
        if draft.revision != expected {
            return Err(Refusal::Revision);
        }
        write_draft(req, id, Some(expected), &content).await?;
    }
    Ok(Draft {
        id,
        revision: receipt.revision,
        content,
    })
}

async fn write_draft(
    req: &Request<'_>,
    id: Uuid,
    expected: Option<i32>,
    content: &Content,
) -> Result<(), Refusal> {
    let group_ids = content.selection.group_ids();
    let staff_ids = content.selection.staff_ids();
    let recipient_kind = content
        .selection
        .group_recipients()
        .map(GroupRecipients::as_str);
    let student_ids = content.selection.student_ids();
    let item = content.selection.item().map(item_json);
    let params: [(&(dyn ToSql + Sync), Type); 13] = [
        (&id, Type::UUID),
        (&content.body, Type::TEXT),
        (&content.selection.mode(), Type::TEXT),
        (&group_ids, Type::UUID_ARRAY),
        (&staff_ids, Type::UUID_ARRAY),
        (&recipient_kind, Type::TEXT),
        (&content.flags.important, Type::BOOL),
        (&content.flags.request_acknowledgement, Type::BOOL),
        (&content.flags.pin_until, Type::DATE),
        (&content.flags.discussion_enabled, Type::BOOL),
        (&student_ids, Type::UUID_ARRAY),
        (&item, Type::JSONB),
        (&content.title, Type::TEXT),
    ];
    let changed = if let Some(expected) = expected {
        let mut params = params.to_vec();
        params.push((&expected, Type::INT4));
        req.tx.query_typed(
            "UPDATE inbox_drafts SET body = $2, mode = $3, group_ids = $4, staff_ids = $5, group_recipients = $6,
                    important = $7, request_acknowledgement = $8, pin_until = $9, discussion_enabled = $10,
                    student_ids = $11, item = $12, title = $13, revision = revision + 1
             WHERE id = $1 AND school_id = app.current_school_id() AND owner_id = app.current_membership_id()
               AND published_notice_id IS NULL AND revision = $14 RETURNING id",
            &params,
        ).await?
    } else {
        req.tx.query_typed(
            "INSERT INTO inbox_drafts (id, school_id, owner_id, body, mode, group_ids, staff_ids,
                 group_recipients, important, request_acknowledgement, pin_until, discussion_enabled, student_ids, item, title)
             VALUES ($1, app.current_school_id(), app.current_membership_id(), $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
             RETURNING id",
            &params,
        ).await?
    };
    if changed.is_empty() {
        return Err(Refusal::Revision);
    }
    Ok(())
}

fn read_notice(row: &Row) -> Notice {
    Notice {
        reference: NoticeRef {
            id: row.get("id"),
            sequence: row.get("sequence"),
        },
        title: row.get("title"),
        body: row.get("body"),
        published_at: row.get("published_at"),
        attribution_kind: row.get("attribution_kind"),
        attribution_label: row.get("attribution_label"),
        author: row.get("author_name"),
        flags: flags(row),
        class_labels: row.get("class_labels"),
        children: row.get("children"),
        pinned: row.get("pinned"),
        is_recipient: row.get("is_recipient"),
        is_sender: row.get("is_sender"),
        can_correct: row.get("can_correct"),
        state: row.get("state"),
        archived: row.get("archived"),
        corrected_at: row.get("corrected_at"),
        last_reminded_at: row.get("last_reminded_at"),
        discussion_conversation_id: row.get("discussion_conversation_id"),
    }
}

pub async fn get_notice(req: &Request<'_>, id: Uuid) -> Result<Option<Notice>, Refusal> {
    let query = format!(
        "{PUBLISH_SCOPE}{NOTICE_SCOPE}
        SELECT * FROM readable WHERE id = $1 AND (is_recipient OR is_sender)"
    );
    Ok(req
        .tx
        .query_typed(&query, &[(&id, Type::UUID)])
        .await?
        .first()
        .map(read_notice))
}

pub async fn list_notices(
    req: &Request<'_>,
    view: NoticeView,
    child: Option<Uuid>,
    after: Option<Uuid>,
    limit: i64,
) -> Result<NoticeList, Refusal> {
    let query = format!("{PUBLISH_SCOPE}{NOTICE_SCOPE}
        , selected AS MATERIALIZED (
            SELECT * FROM readable r
            -- FR-033: child-specific items live on Home and the child's page, never in الرسائل.
            WHERE NOT EXISTS (SELECT FROM inbox_child_items ci
                              WHERE ci.school_id = app.current_school_id() AND ci.notice_id = r.id)
            AND CASE $1
                WHEN 'received' THEN r.is_recipient AND NOT r.archived
                WHEN 'unread' THEN r.is_recipient AND NOT r.archived AND r.state = 'not_opened'
                -- FR-041: only what a person wrote in the composer, which keeps the draft it came from.
                WHEN 'sent' THEN r.is_sender AND NOT r.archived AND EXISTS (SELECT FROM inbox_drafts d
                    WHERE d.school_id = app.current_school_id() AND d.published_notice_id = r.id)
                WHEN 'archived' THEN (r.is_recipient OR r.is_sender) AND r.archived
            END
            AND ($2::uuid IS NULL OR (r.is_recipient AND EXISTS (
                SELECT FROM context ctx
                JOIN guardians ga ON ga.school_id = ctx.school_id AND ga.person_id = ctx.person_id
                JOIN guardian_links gl ON gl.school_id = ga.school_id AND gl.guardian_id = ga.id
                WHERE ctx.actor_role = 'guardian' AND gl.student_id = $2 AND gl.verified_at IS NOT NULL
                  AND daterange(gl.starts_on, gl.ends_on) @> ctx.school_day
                  AND (r.is_school_wide OR $2 = ANY (r.children))
            )))
        ), counts AS (
            SELECT count(*) FILTER (WHERE is_recipient AND NOT archived AND state = 'not_opened') AS unread_count,
                   count(*) AS total FROM selected
        ), page AS (
            SELECT r.* FROM selected r
            WHERE $3::uuid IS NULL OR (r.pinned, r.published_at, r.id)
                < (SELECT p.pinned, p.published_at, p.id FROM selected p WHERE p.id = $3)
            ORDER BY r.pinned DESC, r.published_at DESC, r.id DESC
            LIMIT $4
        ) SELECT page.*, counts.unread_count, counts.total FROM counts LEFT JOIN page ON true
            ORDER BY page.pinned DESC, page.published_at DESC, page.id DESC");
    let rows = req
        .tx
        .query_typed(
            &query,
            &[
                (&view.as_str(), Type::TEXT),
                (&child, Type::UUID),
                (&after, Type::UUID),
                (&(limit + 1), Type::INT8),
            ],
        )
        .await?;
    let unread_count = rows.first().map_or(0, |row| row.get("unread_count"));
    let total = rows.first().map_or(0, |row| row.get("total"));
    let mut items: Vec<_> = rows
        .iter()
        .filter(|row| row.get::<_, Option<Uuid>>("id").is_some())
        .map(read_notice)
        .collect();
    let next_cursor = if items.len() > limit as usize {
        items.pop();
        items.last().map(|n| n.reference.id)
    } else {
        None
    };
    Ok(NoticeList {
        total,
        items,
        unread_count,
        next_cursor,
    })
}

pub(super) async fn lock_revision(req: &Request<'_>, id: Uuid) -> Result<(), Refusal> {
    req.tx
        .query_typed(
            "SELECT pg_advisory_xact_lock(hashtextextended($1::uuid::text, 6179))",
            &[(&id, Type::UUID)],
        )
        .await?;
    Ok(())
}
