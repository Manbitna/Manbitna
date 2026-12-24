//! What the product proposes after publishing, and the two group chats of an activity (047 US5;
//! research R5). A group is a 031 room whose one segment follows the activity, so there is nothing
//! to keep in step.

use domain::conversations::SegmentRule;

use super::invite::{published, uninvited};
use super::*;
use crate::conversations::{self, rooms};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GroupKind {
    Supervisors,
    Families,
}

impl GroupKind {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "supervisors" => Some(Self::Supervisors),
            "families" => Some(Self::Families),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Supervisors => "supervisors",
            Self::Families => "families",
        }
    }

    fn rule(self, activity: Uuid) -> SegmentRule {
        match self {
            Self::Supervisors => SegmentRule::ActivitySupervisors(activity),
            Self::Families => SegmentRule::ActivityGuardians(activity),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Group {
    pub kind: GroupKind,
    pub conversation_id: Uuid,
    pub name: String,
    pub members: i64,
}

#[derive(Clone, Debug, Default)]
pub struct Steps {
    /// Pupils an invitation would reach now, and those of them no guardian has the app for.
    pub invite: i64,
    pub invite_unreachable: i64,
    /// Supervisors not asked yet, and those of them without the app.
    pub ask: i64,
    pub ask_unreachable: i64,
    /// The school has group chat on.
    pub chat: bool,
    pub groups: Vec<Group>,
}

impl Steps {
    pub fn has_group(&self, kind: GroupKind) -> bool {
        self.groups.iter().any(|g| g.kind == kind)
    }
}

impl From<conversations::Refusal> for Refusal {
    fn from(e: conversations::Refusal) -> Self {
        match e {
            conversations::Refusal::Db(e) => Refusal::Db(e),
            conversations::Refusal::Forbidden => Refusal::Forbidden,
            conversations::Refusal::Disabled => Refusal::ChatOff,
            _ => Refusal::Send,
        }
    }
}

/// The activity's group chats, for the direction.
pub async fn groups(req: &Request<'_>, id: Uuid) -> Outcome<Vec<Group>> {
    direction(req)?;
    let rows = req
        .tx
        .query_typed(
            "SELECT seg.segment_kind, c.id, coalesce(c.name, '') FROM conversation_segments seg \
               JOIN conversations c ON c.school_id = seg.school_id AND c.id = seg.conversation_id \
              WHERE seg.activity_id = $1 ORDER BY seg.segment_kind DESC",
            &[(&id, Type::UUID)],
        )
        .await?;
    let mut out = Vec::new();
    for r in &rows {
        let kind = match r.try_get::<_, &str>(0)? {
            "activity_supervisors" => GroupKind::Supervisors,
            _ => GroupKind::Families,
        };
        let conversation_id = r.try_get(1)?;
        let members = conversations::access::eligible_membership_ids(&req.tx, conversation_id, false, None, 1000).await?.len() as i64;
        out.push(Group { kind, conversation_id, name: r.try_get(2)?, members });
    }
    Ok(out)
}

/// What could be done now (FR-019). Nothing is sent or created by reading it.
pub async fn next_steps(req: &Request<'_>, id: Uuid) -> Outcome<Steps> {
    direction(req)?;
    let activity = published(req, id).await?;
    let pupils = uninvited(req, id, activity.day).await?;
    let without_app = req
        .tx
        .query_typed(
            "SELECT count(*) FROM unnest($1::uuid[]) AS u(student_id) WHERE NOT EXISTS ( \
                SELECT FROM guardian_links l JOIN guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id \
                  JOIN memberships m ON m.school_id = g.school_id AND m.person_id = g.person_id AND m.role = 'guardian' AND m.status = 'active' \
                  JOIN inbox_devices d ON d.school_id = m.school_id AND d.membership_id = m.id AND d.revoked_at IS NULL AND d.expires_at > now() \
                 WHERE l.school_id = (SELECT app.current_school_id()) AND l.student_id = u.student_id \
                   AND l.verified_at IS NOT NULL AND daterange(l.starts_on, l.ends_on) @> $2)",
            &[(&pupils, Type::UUID_ARRAY), (&req.actor.school.today, Type::DATE)],
        )
        .await?;
    let asked = req
        .tx
        .query_typed(
            "SELECT count(*), count(*) FILTER (WHERE NOT EXISTS ( \
                SELECT FROM memberships m JOIN inbox_devices d ON d.school_id = m.school_id AND d.membership_id = m.id \
                 WHERE m.school_id = v.school_id AND m.person_id = v.person_id AND m.status = 'active' \
                   AND (m.role = 'guardian') = (v.kind = 'guardian') AND m.role <> 'student' \
                   AND d.revoked_at IS NULL AND d.expires_at > now())) \
               FROM activity_supervisors v WHERE v.activity_id = $1 AND v.removed_at IS NULL AND v.asked_at IS NULL",
            &[(&id, Type::UUID)],
        )
        .await?;
    Ok(Steps {
        invite: pupils.len() as i64,
        invite_unreachable: without_app[0].try_get(0)?,
        ask: asked[0].try_get(0)?,
        ask_unreachable: asked[0].try_get(1)?,
        chat: conversations::settings::get(req).await?.group_chat_enabled,
        groups: groups(req, id).await?,
    })
}

/// Creates one of the activity's groups, or gives back the one already there. The creator
/// moderates it (031 FR-002).
pub async fn create_group(req: &Request<'_>, id: Uuid, kind: GroupKind, name: &str, client_id: Uuid) -> Outcome<Uuid> {
    direction(req)?;
    published(req, id).await?;
    if let Some(found) = groups(req, id).await?.into_iter().find(|g| g.kind == kind) {
        return Ok(found.conversation_id);
    }
    let segments = vec![kind.rule(id)];
    let preview = rooms::preview_room(req, &segments, None).await?;
    let room = rooms::create_room(
        req,
        rooms::CreateRoomInput {
            client_id,
            name: name.chars().take(domain::conversations::MAX_ROOM_NAME).collect(),
            purpose: String::new(),
            segments,
            moderator_membership_id: None,
            preview_token: preview.preview_token,
        },
    )
    .await?;
    Ok(room.id)
}
