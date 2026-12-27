//! Arabic-normalised search strictly scoped to current eligibility and history floor (031 FR-005, FR-007).

use chrono::{DateTime, Utc};
use domain::Role;
use domain::conversations::{ConversationKind, format_author_label};
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::context::Request;
use crate::conversations::Refusal;
use crate::conversations::access::{LIVE_ELIGIBLE_CTE, LIVE_ELIGIBLE_RELATIONSHIPS};

#[derive(Clone, Debug)]
pub struct SearchHit {
    pub conversation_id: Uuid,
    pub conversation_name: String,
    pub conversation_kind: ConversationKind,
    pub post_id: Uuid,
    pub post_pos: i64,
    pub author_label: String,
    pub excerpt: String,
    pub created_at: DateTime<Utc>,
}

pub async fn search(
    req: &Request<'_>,
    query: &str,
    limit: i64,
    guardian_label: &str,
) -> Result<Vec<SearchHit>, Refusal> {
    if req.actor.role == Role::Student {
        return Err(Refusal::Forbidden);
    }
    let norm = arabic::normalise(query.trim());
    if norm.is_empty() {
        return Ok(vec![]);
    }
    let pattern = format!("%{}%", norm.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
    let lim = limit.clamp(1, 50);

    // Apply live eligibility and history floor BEFORE matching, counting, or paginating.
    let sql = format!(
        "{LIVE_ELIGIBLE_CTE}{LIVE_ELIGIBLE_RELATIONSHIPS}
         SELECT c.id, coalesce(c.name, (SELECT coalesce(pp.name_ar, pp.name_latin, '') FROM memberships pm
                    JOIN persons pp ON pp.school_id = pm.school_id AND pp.id = pm.person_id
                    WHERE pm.school_id = c.school_id
                      AND pm.id = CASE WHEN c.direct_low = app.current_membership_id() THEN c.direct_high ELSE c.direct_low END), ''),
                c.kind, p.id, p.post_pos,
                p.author_role::text, p.author_name_snapshot, left(p.body, 220), p.created_at
         FROM live_eligible_conversations e
         JOIN conversations c ON c.school_id = app.current_school_id() AND c.id = e.conversation_id
         LEFT JOIN conversation_member_windows w
           ON w.school_id = c.school_id AND w.conversation_id = c.id
          AND w.membership_id = app.current_membership_id()
          AND w.ended_at IS NULL
         JOIN conversation_posts p
           ON p.school_id = c.school_id AND p.conversation_id = c.id
         WHERE p.hidden_at IS NULL
           AND p.post_pos >= coalesce(CASE WHEN c.kind <> 'group_room' THEN 0 ELSE w.history_from_pos END, c.last_post_pos + 1)
           AND p.body_norm LIKE $1 ESCAPE '\\'
         ORDER BY p.created_at DESC, p.id DESC
         LIMIT $2"
    );
    let rows = req
        .tx
        .query_typed(&sql, &[(&pattern, Type::TEXT), (&lim, Type::INT8)])
        .await?;

    let mut hits = Vec::with_capacity(rows.len());
    for r in rows {
        let conv_kind = ConversationKind::parse(r.get::<_, &str>(2)).ok_or(Refusal::Invalid)?;
        let author_role = Role::parse(r.get::<_, &str>(5)).ok_or(Refusal::Invalid)?;
        let author_name: String = r.get(6);
        hits.push(SearchHit {
            conversation_id: r.get(0),
            conversation_name: r.get(1),
            conversation_kind: conv_kind,
            post_id: r.get(3),
            post_pos: r.get(4),
            author_label: format_author_label(&author_name, author_role, req.actor.role, guardian_label),
            excerpt: r.get(7),
            created_at: r.get(8),
        });
    }
    Ok(hits)
}
