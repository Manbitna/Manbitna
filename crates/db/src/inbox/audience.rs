use serde_json::json;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::context::Request;
use crate::inbox::access::PUBLISH_SCOPE;
use crate::inbox::commands::reserve;
use crate::inbox::{NoticeRef, Refusal};

const AUDIENCE: &str = include_str!("audience.sql");
const PUBLISH: &str = include_str!("publish.sql");

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Preview {
    pub class_labels: Vec<String>,
    pub recipient_count: i64,
    pub draft_revision: i32,
    pub audience_digest: String,
}

pub async fn preview(req: &Request<'_>, id: Uuid) -> Result<Preview, Refusal> {
    let sql = format!(
        "{PUBLISH_SCOPE}{AUDIENCE}
        SELECT revision, labels, recipient_count, digest, selection_available, ready FROM resolved"
    );
    let rows = req.tx.query_typed(&sql, &[(&id, Type::UUID)]).await?;
    let row = rows.first().ok_or(Refusal::Missing)?;
    if !row.get::<_, bool>(5) {
        return Err(Refusal::Invalid);
    }
    if !row.get::<_, bool>(4) {
        return Err(Refusal::GroupUnavailable);
    }
    Ok(Preview {
        draft_revision: row.get(0),
        class_labels: row.get(1),
        recipient_count: row.get(2),
        audience_digest: row.get(3),
    })
}

/// The draft row is locked before resolving the same statement snapshot used to save the audience.
pub async fn publish(
    req: &Request<'_>,
    draft_id: Uuid,
    revision: i32,
    digest: &str,
    key: Uuid,
) -> Result<NoticeRef, Refusal> {
    if revision < 1
        || digest.len() != 64
        || !digest
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(Refusal::Invalid);
    }
    let payload = json!([draft_id, revision, digest]);
    let receipt = reserve(req, "inbox.publish", key, &payload, None, 1).await?;
    let draft_rows = req.tx.query_typed(
        "SELECT revision, published_notice_id FROM inbox_drafts
         WHERE id = $1 AND school_id = app.current_school_id() AND owner_id = app.current_membership_id()
         FOR UPDATE",
        &[(&draft_id, Type::UUID)],
    ).await?;
    let draft = draft_rows.first().ok_or(Refusal::Missing)?;

    let published: Option<Uuid> = draft.get(1);
    if receipt.replay {
        return (published == Some(receipt.id)
            && crate::inbox::get_notice(req, receipt.id).await?.is_some())
        .then_some(NoticeRef {
            id: receipt.id,
            sequence: receipt.revision,
        })
        .ok_or(Refusal::Missing);
    }
    if published.is_some() || draft.get::<_, i32>(0) != revision {
        return Err(Refusal::Revision);
    }

    let sql = format!("{PUBLISH_SCOPE}{AUDIENCE}{PUBLISH}");
    let rows = req
        .tx
        .query_typed(
            &sql,
            &[
                (&draft_id, Type::UUID),
                (&digest, Type::TEXT),
                (&receipt.id, Type::UUID),
                (&req.request_id, Type::UUID),
            ],
        )
        .await?;
    let row = rows.first().ok_or(Refusal::Missing)?;
    if !row.get::<_, bool>(0) {
        return Err(Refusal::Invalid);
    }
    if !row.get::<_, bool>(1) || !row.get::<_, bool>(2) {
        return Err(Refusal::AudienceChanged);
    }
    Ok(NoticeRef {
        id: receipt.id,
        sequence: 1,
    })
}
