//! Child-specific items (005 FR-032, FR-033): the guardian's Home cards and child's-page list.
//! Each read goes through the notice scope, so a copy needs a current link to its own pupil.

use chrono::{DateTime, Utc};
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::context::Request;
use crate::inbox::{Refusal, access::PUBLISH_SCOPE, notices::NOTICE_SCOPE};

#[derive(Clone, Debug)]
pub struct ChildItemRow {
    pub notice_id: Uuid,
    pub student_id: Uuid,
    pub item_type: String,
    pub urgent: bool,
    pub open: bool,
    /// First non-empty line of the current body, at most 80 characters.
    pub title: String,
    pub sent_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
    pub acknowledgement_requested: bool,
    pub acknowledged: bool,
    pub last_reminded_at: Option<DateTime<Utc>>,
}

/// 040 behaviour notes: item types whose item closes for the family once acknowledged (040 FR-014)
/// and disappears when closed before the family opened it (040 FR-029).
const CLOSES_ON_ACKNOWLEDGEMENT: [&str; 1] = ["behaviour_note"];

/// Guardian context only. Open urgent first, then open newest first, then closed newest first.
pub async fn child_items(
    req: &Request<'_>,
    student: Option<Uuid>,
    open_only: bool,
) -> Result<Vec<ChildItemRow>, Refusal> {
    if req.actor.role != domain::Role::Guardian {
        return Err(Refusal::Forbidden);
    }
    let sql = format!(
        "{PUBLISH_SCOPE}{NOTICE_SCOPE}
        , items AS (
            SELECT r.id, ci.student_id, ci.item_type, ci.urgent,
                   ci.closed_at IS NULL AND NOT r.archived
                     AND NOT (ci.item_type = ANY ($3) AND r.state = 'acknowledged') AS open,
                   r.title, r.body, r.published_at, ci.closed_at,
                   r.request_acknowledgement, r.state = 'acknowledged' AS acknowledged, r.last_reminded_at
            FROM readable r
            JOIN inbox_child_items ci ON ci.school_id = app.current_school_id() AND ci.notice_id = r.id
            WHERE r.is_recipient AND ci.student_id = ANY (r.children)
              AND ($1::uuid IS NULL OR ci.student_id = $1)
              -- 040 behaviour notes: a withdrawn note the family never opened is gone (040 FR-029).
              AND NOT (ci.item_type = ANY ($3) AND ci.closed_at IS NOT NULL AND r.state = 'not_opened')
        )
        SELECT * FROM items WHERE open OR NOT $2
        ORDER BY open DESC, (open AND urgent) DESC, published_at DESC, id DESC"
    );
    let rows = req
        .tx
        .query_typed(
            &sql,
            &[(&student, Type::UUID), (&open_only, Type::BOOL), (&CLOSES_ON_ACKNOWLEDGEMENT.as_slice(), Type::TEXT_ARRAY)],
        )
        .await?;
    Ok(rows
        .iter()
        .map(|r| ChildItemRow {
            notice_id: r.get("id"),
            student_id: r.get("student_id"),
            item_type: r.get("item_type"),
            urgent: r.get("urgent"),
            open: r.get("open"),
            title: r.get::<_, Option<String>>("title").unwrap_or_else(|| title(r.get("body"))),
            sent_at: r.get("published_at"),
            closed_at: r.get("closed_at"),
            acknowledgement_requested: r.get("request_acknowledgement"),
            acknowledged: r.get("acknowledged"),
            last_reminded_at: r.get("last_reminded_at"),
        })
        .collect())
}

fn title(body: &str) -> String {
    body.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default()
        .chars()
        .take(80)
        .collect()
}

/// The pupil and type of a notice that is a child-specific item (the push link, FR-034). The
/// caller has already resolved the notice through the notice scope.
pub async fn child_item_ref(
    req: &Request<'_>,
    notice: Uuid,
) -> Result<Option<(Uuid, String)>, Refusal> {
    Ok(req
        .tx
        .query_typed(
            "SELECT student_id, item_type FROM inbox_child_items
             WHERE school_id = app.current_school_id() AND notice_id = $1",
            &[(&notice, Type::UUID)],
        )
        .await?
        .first()
        .map(|r| (r.get(0), r.get(1))))
}

/// Closes an open item once (the item type decides when): school administration or its sender.
pub async fn close_child_item(req: &Request<'_>, notice: Uuid) -> Result<(), Refusal> {
    let rows = req
        .tx
        .query_typed(
            "UPDATE inbox_child_items ci SET closed_at = now(), closed_by = app.current_membership_id()
             FROM inbox_notices n
             WHERE ci.school_id = app.current_school_id() AND ci.notice_id = $1 AND ci.closed_at IS NULL
               AND n.school_id = ci.school_id AND n.id = ci.notice_id
               AND (app.current_actor_role() IN ('director', 'administrator')
                    OR n.author_id = app.current_membership_id())
             RETURNING ci.id",
            &[(&notice, Type::UUID)],
        )
        .await?;
    rows.first().map(|_| ()).ok_or(Refusal::Missing)
}

/// Closes every one of these items that is still open (047 FR-031). School administration only.
pub async fn close_child_items(req: &Request<'_>, notices: &[Uuid]) -> Result<(), Refusal> {
    req.tx
        .query_typed(
            "UPDATE inbox_child_items ci SET closed_at = now(), closed_by = app.current_membership_id()
             WHERE ci.school_id = app.current_school_id() AND ci.notice_id = ANY($1) AND ci.closed_at IS NULL
               AND app.current_actor_role() IN ('director', 'administrator')",
            &[(&notices, Type::UUID_ARRAY)],
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn title_is_the_first_line_cut_to_80() {
        assert_eq!(super::title("\n  سطر أول \nثاني"), "سطر أول");
        assert_eq!(super::title(&"ب".repeat(100)).chars().count(), 80);
        assert_eq!(super::title(""), "");
    }
}
