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
    /// FR-037: guardians of the selection left out because their link to the pupil is not verified.
    pub excluded_unverified: i64,
    pub draft_revision: i32,
    pub audience_digest: String,
    /// FR-030: one row per selected pupil, empty for the other audiences.
    pub pupils: Vec<PupilPreview>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PupilPreview {
    pub student_id: Uuid,
    pub label: String,
    pub recipient_count: i64,
    /// Guardian names and relationships for school administration only; `None` for a teacher.
    pub guardians: Option<Vec<GuardianChoice>>,
}

impl PupilPreview {
    /// A pupil with no recipient needs the sender's confirmation before publishing.
    pub fn flagged(&self) -> bool {
        self.recipient_count == 0
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GuardianChoice {
    pub guardian_id: Uuid,
    pub label: String,
    pub relationship: String,
    pub ticked: bool,
}

pub async fn preview(req: &Request<'_>, id: Uuid) -> Result<Preview, Refusal> {
    let sql = format!(
        "{PUBLISH_SCOPE}{AUDIENCE}
        SELECT revision, labels, recipient_count, digest, selection_available, ready,
               ARRAY(SELECT jsonb_build_object('id', p.id, 'label', p.label, 'guardians', coalesce((
                   SELECT jsonb_agg(jsonb_build_object('id', l.guardian_id, 'label', l.label,
                       'relationship', l.relationship, 'ticked', l.ticked) ORDER BY l.label, l.guardian_id)
                   FROM pupil_links l WHERE l.student_id = p.id), '[]'))
                   FROM selected_pupils p ORDER BY p.label, p.id),
               excluded_unverified
        FROM resolved"
    );
    let rows = req.tx.query_typed(&sql, &[(&id, Type::UUID)]).await?;
    let row = rows.first().ok_or(Refusal::Missing)?;
    if !row.get::<_, bool>(5) {
        return Err(Refusal::Invalid);
    }
    if !row.get::<_, bool>(4) {
        return Err(Refusal::GroupUnavailable);
    }
    let office = req.actor.role.is_office();
    let pupils = row
        .get::<_, Vec<serde_json::Value>>(6)
        .into_iter()
        .map(|pupil| {
            let guardians: Vec<GuardianChoice> = pupil["guardians"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|g| GuardianChoice {
                    guardian_id: g["id"].as_str().and_then(|v| v.parse().ok()).unwrap_or_default(),
                    label: g["label"].as_str().unwrap_or_default().into(),
                    relationship: g["relationship"].as_str().unwrap_or_default().into(),
                    ticked: g["ticked"].as_bool().unwrap_or(false),
                })
                .collect();
            PupilPreview {
                student_id: pupil["id"].as_str().and_then(|v| v.parse().ok()).unwrap_or_default(),
                label: pupil["label"].as_str().unwrap_or_default().into(),
                recipient_count: guardians.iter().filter(|g| g.ticked).count() as i64,
                // A teacher sees counts only (FR-030, Access Boundaries).
                guardians: office.then_some(guardians),
            }
        })
        .collect();
    Ok(Preview {
        draft_revision: row.get(0),
        class_labels: row.get(1),
        recipient_count: row.get(2),
        excluded_unverified: row.get(7),
        audience_digest: row.get(3),
        pupils,
    })
}

/// FR-030: school administration ticks or unticks one currently linked guardian of a selected pupil.
/// Each change is a new row with actor and time; the preview's digest then changes.
pub async fn choose_guardian(
    req: &Request<'_>,
    draft_id: Uuid,
    student_id: Uuid,
    guardian_id: Uuid,
    ticked: bool,
) -> Result<(), Refusal> {
    if !req.actor.role.is_office() {
        return Err(Refusal::Forbidden);
    }
    let sql = format!(
        "{PUBLISH_SCOPE}{AUDIENCE}
        , locked AS (
            SELECT d.id FROM inbox_drafts d JOIN draft ON draft.id = d.id
            WHERE d.school_id = app.current_school_id() FOR UPDATE OF d
        ), written AS (
            INSERT INTO inbox_pupil_choices (id, school_id, draft_id, student_id, guardian_id, ticked, actor_id)
            SELECT app.uuid_v7(), app.current_school_id(), locked.id, $2, $3, $4, app.current_membership_id()
            FROM locked
            WHERE EXISTS (SELECT FROM pupil_links l WHERE l.student_id = $2 AND l.guardian_id = $3)
            RETURNING id
        ) SELECT EXISTS (SELECT FROM draft), EXISTS (SELECT FROM written)"
    );
    let rows = req
        .tx
        .query_typed(
            &sql,
            &[
                (&draft_id, Type::UUID),
                (&student_id, Type::UUID),
                (&guardian_id, Type::UUID),
                (&ticked, Type::BOOL),
            ],
        )
        .await?;
    match (rows[0].get::<_, bool>(0), rows[0].get::<_, bool>(1)) {
        (false, _) => Err(Refusal::Missing),
        (true, false) => Err(Refusal::Invalid),
        (true, true) => Ok(()),
    }
}

pub async fn publish(
    req: &Request<'_>,
    draft_id: Uuid,
    revision: i32,
    digest: &str,
    key: Uuid,
) -> Result<NoticeRef, Refusal> {
    publish_confirmed(req, draft_id, revision, digest, key, false).await
}

/// The draft row is locked before resolving the same statement snapshot used to save the audience.
/// `confirm_empty_pupils` is the sender's confirmation that a selected pupil has no recipient (FR-030).
pub async fn publish_confirmed(
    req: &Request<'_>,
    draft_id: Uuid,
    revision: i32,
    digest: &str,
    key: Uuid,
    confirm_empty_pupils: bool,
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
                (&confirm_empty_pupils, Type::BOOL),
            ],
        )
        .await?;
    let row = rows.first().ok_or(Refusal::Missing)?;
    if !row.get::<_, bool>(0) {
        return Err(Refusal::Invalid);
    }
    if !row.get::<_, bool>(3) {
        return Err(Refusal::PupilsUnconfirmed);
    }
    if !row.get::<_, bool>(4) {
        return Err(Refusal::NoRecipients);
    }
    if !row.get::<_, bool>(1) || !row.get::<_, bool>(2) {
        return Err(Refusal::AudienceChanged);
    }
    Ok(NoticeRef {
        id: receipt.id,
        sequence: 1,
    })
}
