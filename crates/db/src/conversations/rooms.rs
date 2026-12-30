//! Group room options, deduplicated reach preview, creation, and conversation summaries (031 FR-004, FR-011).

use chrono::{DateTime, Utc};
use domain::Role;
use domain::conversations::{
    ConversationKind, ConversationState, SegmentRule, can_organise_room, canonicalise_segments,
    valid_room_name, valid_room_purpose,
};
use serde_json::json;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::audit::{AuditEvent, audit};
use crate::context::Request;
use crate::conversations::direct::{self, Peer, Review};
use crate::conversations::access::{LIVE_ELIGIBLE_CTE, LIVE_ELIGIBLE_RELATIONSHIPS, eligible_membership_ids};
use crate::conversations::{Refusal, actions, reserve_receipt, settings};

#[derive(Clone, Debug)]
pub struct GroupOption {
    pub id: Uuid,
    pub label: String,
}

#[derive(Clone, Debug)]
pub struct StaffMemberOption {
    pub membership_id: Uuid,
    pub label: String,
    pub role: String,
}

#[derive(Clone, Debug)]
pub struct OrganiserOptions {
    pub can_create_room: bool,
    pub can_target_all_staff: bool,
    pub can_target_teachers_only: bool,
    pub groups: Vec<GroupOption>,
    pub staff: Vec<StaffMemberOption>,
    pub settings: settings::Settings,
}

#[derive(Clone, Debug)]
pub struct RoomPreview {
    pub unique_reach: i64,
    pub segment_labels: Vec<String>,
    pub moderator_membership_id: Uuid,
    pub moderator_label: String,
    pub includes_guardians: bool,
    pub preview_token: String,
    pub member_ids: Vec<Uuid>,
}

#[derive(Clone, Debug)]
pub struct ConversationSummary {
    pub id: Uuid,
    pub kind: ConversationKind,
    pub notice_id: Option<Uuid>,
    pub name: String,
    pub purpose: String,
    pub state: ConversationState,
    pub moderator_label: String,
    pub member_count: i64,
    pub unread_count: i64,
    pub muted: bool,
    pub can_post: bool,
    pub can_moderate: bool,
    pub is_publisher: bool,
    pub includes_guardians: bool,
    pub pinned_post_id: Option<Uuid>,
    pub pinned_text: Option<String>,
    pub latest_excerpt: Option<String>,
    pub last_post_pos: i64,
    pub last_change_pos: i64,
    pub updated_at: DateTime<Utc>,
    /// 054: the other person of a direct conversation; `name` is theirs.
    pub peer: Option<Peer>,
    /// 054: the office's reviews of this direct conversation, filled for a single conversation only.
    pub reviews: Vec<Review>,
}

pub struct CreateRoomInput {
    pub client_id: Uuid,
    pub name: String,
    pub purpose: String,
    pub segments: Vec<SegmentRule>,
    pub moderator_membership_id: Option<Uuid>,
    pub preview_token: String,
}

pub async fn get_options(req: &Request<'_>) -> Result<OrganiserOptions, Refusal> {
    if req.actor.role == Role::Student {
        return Err(Refusal::Forbidden);
    }
    let cfg = settings::get(req).await?;
    let can_create = can_organise_room(req.actor.role);
    if !can_create {
        return Ok(OrganiserOptions {
            can_create_room: false,
            can_target_all_staff: false,
            can_target_teachers_only: false,
            groups: vec![],
            staff: vec![],
            settings: cfg,
        });
    }

    let groups_rows = req
        .tx
        .query_typed(
            "WITH ctx AS (
                SELECT s.id AS school_id, (now() AT TIME ZONE s.timezone)::date AS school_day,
                       app.current_actor_role() AS actor_role, app.current_person_id() AS person_id,
                       app.current_membership_id() AS membership_id
                FROM schools s WHERE s.id = (SELECT app.current_school_id())
            )
            SELECT g.id, g.label
            FROM ctx
            JOIN groups g ON g.school_id = ctx.school_id AND g.archived_at IS NULL
            WHERE ctx.actor_role IN ('director', 'administrator')
               OR (ctx.actor_role = 'teacher' AND EXISTS (
                   SELECT FROM staff st
                   JOIN teaching_assignments ta ON ta.school_id = st.school_id AND ta.staff_id = st.id
                   WHERE st.school_id = g.school_id AND st.person_id = ctx.person_id
                     AND ta.group_id = g.id
                     AND daterange(st.starts_on, st.ends_on) @> ctx.school_day
                     AND daterange(ta.starts_on, ta.ends_on) @> ctx.school_day
               ))
            ORDER BY g.label, g.id",
            &[],
        )
        .await?;

    let staff_rows = req
        .tx
        .query_typed(
            "WITH ctx AS (
                SELECT s.id AS school_id, (now() AT TIME ZONE s.timezone)::date AS school_day
                FROM schools s WHERE s.id = (SELECT app.current_school_id())
            )
            SELECT m.id, coalesce(p.name_ar, p.name_latin), m.role::text
            FROM ctx
            JOIN memberships m ON m.school_id = ctx.school_id
            JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id AND p.archived_at IS NULL
            WHERE m.role IN ('director', 'administrator', 'teacher', 'finance_officer')
              AND m.status = 'active'
              AND daterange(m.starts_on, m.ends_on) @> ctx.school_day
            ORDER BY coalesce(p.name_ar, p.name_latin), m.id",
            &[],
        )
        .await?;

    Ok(OrganiserOptions {
        can_create_room: true,
        can_target_all_staff: req.actor.role.is_office(),
        can_target_teachers_only: req.actor.role.is_office(),
        groups: groups_rows
            .into_iter()
            .map(|r| GroupOption {
                id: r.get(0),
                label: r.get(1),
            })
            .collect(),
        staff: staff_rows
            .into_iter()
            .map(|r| StaffMemberOption {
                membership_id: r.get(0),
                label: r.get(1),
                role: r.get(2),
            })
            .collect(),
        settings: cfg,
    })
}

pub async fn preview_room(
    req: &Request<'_>,
    segments: &[SegmentRule],
    moderator_membership_id: Option<Uuid>,
) -> Result<RoomPreview, Refusal> {
    if !can_organise_room(req.actor.role) {
        return Err(Refusal::Forbidden);
    }
    let mut segs = segments.to_vec();
    canonicalise_segments(&mut segs);
    if segs.is_empty() || segs.len() > 30 {
        return Err(Refusal::Invalid);
    }
    for s in &segs {
        if !s.permitted_for_organiser(req.actor.role) {
            return Err(Refusal::Forbidden);
        }
    }

    let opts = get_options(req).await?;
    let moderator_id = moderator_membership_id.unwrap_or(req.actor.membership_id);
    // Teachers designate themselves as moderator; office can designate any active staff member.
    if !req.actor.role.is_office() && moderator_id != req.actor.membership_id {
        return Err(Refusal::Forbidden);
    }
    let moderator_label = opts
        .staff
        .iter()
        .find(|s| s.membership_id == moderator_id)
        .map(|s| s.label.clone())
        .ok_or(Refusal::Invalid)?;

    // Validate group and staff IDs are within caller's permitted options
    let mut segment_labels = Vec::with_capacity(segs.len());
    let mut includes_guardians = false;
    let mut group_teacher_ids = Vec::new();
    let mut group_guardian_ids = Vec::new();
    let mut committee_ids = Vec::new();
    let mut activity_supervisors = Vec::new();
    let mut activity_families = Vec::new();
    let mut has_all_staff = false;
    let mut has_teachers_only = false;

    for s in &segs {
        match s {
            SegmentRule::AllStaff => {
                has_all_staff = true;
                segment_labels.push("all_staff".to_string());
            }
            SegmentRule::TeachersOnly => {
                has_teachers_only = true;
                segment_labels.push("teachers_only".to_string());
            }
            SegmentRule::GroupTeachers(gid) => {
                let g = opts.groups.iter().find(|x| x.id == *gid).ok_or(Refusal::Forbidden)?;
                group_teacher_ids.push(*gid);
                segment_labels.push(format!("group_teachers:{}", g.label));
            }
            SegmentRule::GroupGuardians(gid) => {
                let g = opts.groups.iter().find(|x| x.id == *gid).ok_or(Refusal::Forbidden)?;
                includes_guardians = true;
                group_guardian_ids.push(*gid);
                segment_labels.push(format!("group_guardians:{}", g.label));
            }
            SegmentRule::ActivitySupervisors(id) => {
                activity_supervisors.push(*id);
                segment_labels.push(format!("activity_supervisors:{id}"));
            }
            SegmentRule::ActivityGuardians(id) => {
                includes_guardians = true;
                activity_families.push(*id);
                segment_labels.push(format!("activity_guardians:{id}"));
            }
            SegmentRule::CommitteeMember(mid) => {
                let st = opts
                    .staff
                    .iter()
                    .find(|x| x.membership_id == *mid)
                    .ok_or(Refusal::Invalid)?;
                committee_ids.push(*mid);
                segment_labels.push(format!("committee:{}", st.label));
            }
        }
    }

    let member_rows = req
        .tx
        .query_typed(
            "WITH ctx AS (
                SELECT s.id AS school_id, (now() AT TIME ZONE s.timezone)::date AS school_day
                FROM schools s WHERE s.id = (SELECT app.current_school_id())
            ),
            resolved AS (
                SELECT m.id AS membership_id
                FROM ctx JOIN memberships m ON m.school_id = ctx.school_id AND m.id = $1
                WHERE m.status = 'active' AND m.role <> 'student'
                  AND daterange(m.starts_on, m.ends_on) @> ctx.school_day
                UNION
                SELECT m.id
                FROM ctx JOIN memberships m ON m.school_id = ctx.school_id
                WHERE $2::bool
                  AND m.role IN ('director', 'administrator', 'teacher', 'finance_officer')
                  AND m.status = 'active' AND daterange(m.starts_on, m.ends_on) @> ctx.school_day
                UNION
                SELECT m.id
                FROM ctx JOIN memberships m ON m.school_id = ctx.school_id
                JOIN staff st ON st.school_id = m.school_id AND st.person_id = m.person_id
                WHERE $3::bool
                  AND m.role = 'teacher' AND m.status = 'active'
                  AND daterange(m.starts_on, m.ends_on) @> ctx.school_day
                  AND daterange(st.starts_on, st.ends_on) @> ctx.school_day
                UNION
                SELECT m.id
                FROM ctx JOIN memberships m ON m.school_id = ctx.school_id
                JOIN staff st ON st.school_id = m.school_id AND st.person_id = m.person_id
                WHERE cardinality($4::uuid[]) > 0
                  AND m.role = 'teacher' AND m.status = 'active'
                  AND daterange(m.starts_on, m.ends_on) @> ctx.school_day
                  AND daterange(st.starts_on, st.ends_on) @> ctx.school_day
                  AND (
                    EXISTS (
                        SELECT FROM teaching_assignments ta
                        WHERE ta.school_id = st.school_id AND ta.staff_id = st.id
                          AND ta.group_id = ANY($4::uuid[])
                          AND daterange(ta.starts_on, ta.ends_on) @> ctx.school_day
                    )
                    OR EXISTS (
                        SELECT FROM cover_assignments ca
                        JOIN sessions cs ON cs.school_id = ca.school_id AND cs.id = ca.session_id
                        WHERE ca.school_id = st.school_id AND ca.substitute_staff_id = st.id
                          AND ca.ended_at IS NULL AND cs.group_id = ANY($4::uuid[])
                          AND cs.session_date = ctx.school_day
                    )
                  )
                UNION
                SELECT m.id
                FROM ctx JOIN memberships m ON m.school_id = ctx.school_id
                JOIN guardians ga ON ga.school_id = m.school_id AND ga.person_id = m.person_id
                JOIN guardian_links gl ON gl.school_id = ga.school_id AND gl.guardian_id = ga.id
                JOIN students s ON s.school_id = gl.school_id AND s.id = gl.student_id
                JOIN group_enrolments ge ON ge.school_id = s.school_id AND ge.student_id = s.id
                WHERE cardinality($5::uuid[]) > 0
                  AND m.role = 'guardian' AND m.status = 'active'
                  AND daterange(m.starts_on, m.ends_on) @> ctx.school_day
                  AND gl.verified_at IS NOT NULL
                  AND daterange(gl.starts_on, gl.ends_on) @> ctx.school_day
                  AND s.status = 'enrolled'
                  AND ge.group_id = ANY($5::uuid[])
                  AND daterange(ge.starts_on, ge.ends_on) @> ctx.school_day
                UNION
                SELECT m.id
                FROM ctx JOIN memberships m ON m.school_id = ctx.school_id
                WHERE cardinality($6::uuid[]) > 0
                  AND m.id = ANY($6::uuid[])
                  AND m.status = 'active' AND m.role <> 'student'
                  AND daterange(m.starts_on, m.ends_on) @> ctx.school_day
                UNION
                SELECT m.id
                FROM ctx JOIN memberships m ON m.school_id = ctx.school_id
                JOIN activity_supervisors v ON v.school_id = m.school_id AND v.person_id = m.person_id
                WHERE v.activity_id = ANY($7::uuid[]) AND v.removed_at IS NULL
                  AND (v.kind = 'guardian') = (m.role = 'guardian')
                  AND m.status = 'active' AND m.role <> 'student'
                  AND daterange(m.starts_on, m.ends_on) @> ctx.school_day
                UNION
                SELECT m.id
                FROM ctx JOIN memberships m ON m.school_id = ctx.school_id
                JOIN guardians ga ON ga.school_id = m.school_id AND ga.person_id = m.person_id
                JOIN guardian_links gl ON gl.school_id = ga.school_id AND gl.guardian_id = ga.id
                JOIN students s ON s.school_id = gl.school_id AND s.id = gl.student_id AND s.status = 'enrolled'
                JOIN activity_students x ON x.school_id = s.school_id AND x.student_id = s.id AND x.removed_at IS NULL
                JOIN activities a ON a.school_id = x.school_id AND a.id = x.activity_id
                WHERE x.activity_id = ANY($8::uuid[])
                  AND m.role = 'guardian' AND m.status = 'active'
                  AND daterange(m.starts_on, m.ends_on) @> ctx.school_day
                  AND gl.verified_at IS NOT NULL
                  AND daterange(gl.starts_on, gl.ends_on) @> ctx.school_day
                  AND s.date_of_birth > a.day - interval '18 years'
                  AND (NOT a.consent_required OR 'agree' = (
                      SELECT y.answer FROM activity_answers y
                      WHERE y.school_id = x.school_id AND y.activity_id = x.activity_id AND y.student_id = x.student_id
                        AND y.round = a.round
                      ORDER BY y.at DESC, y.id DESC LIMIT 1))
            )
            SELECT membership_id FROM resolved ORDER BY membership_id",
            &[
                (&moderator_id, Type::UUID),
                (&has_all_staff, Type::BOOL),
                (&has_teachers_only, Type::BOOL),
                (&group_teacher_ids, Type::UUID_ARRAY),
                (&group_guardian_ids, Type::UUID_ARRAY),
                (&committee_ids, Type::UUID_ARRAY),
                (&activity_supervisors, Type::UUID_ARRAY),
                (&activity_families, Type::UUID_ARRAY),
            ],
        )
        .await?;

    let member_ids: Vec<Uuid> = member_rows.into_iter().map(|r| r.get(0)).collect();
    let unique_reach = member_ids.len() as i64;
    let token_payload = json!([
        req.actor.school_id,
        req.actor.membership_id,
        moderator_id,
        segment_labels,
        member_ids
    ]);
    let token_row = req
        .tx
        .query_typed(
            "SELECT encode(sha256(convert_to($1::jsonb::text, 'UTF8')), 'hex')",
            &[(&token_payload, Type::JSONB)],
        )
        .await?;
    let preview_token: String = token_row[0].get(0);

    Ok(RoomPreview {
        unique_reach,
        segment_labels,
        moderator_membership_id: moderator_id,
        moderator_label,
        includes_guardians,
        preview_token,
        member_ids,
    })
}

pub async fn create_room(
    req: &Request<'_>,
    input: CreateRoomInput,
) -> Result<ConversationSummary, Refusal> {
    if !can_organise_room(req.actor.role) {
        return Err(Refusal::Forbidden);
    }
    let cfg = settings::get(req).await?;
    if !cfg.group_chat_enabled {
        return Err(Refusal::Disabled);
    }
    if !valid_room_name(&input.name) || !valid_room_purpose(&input.purpose) {
        return Err(Refusal::Invalid);
    }

    let mut segs = input.segments.clone();
    canonicalise_segments(&mut segs);
    let preview = preview_room(req, &segs, input.moderator_membership_id).await?;
    let payload = json!([
        input.name.trim(),
        input.purpose.trim(),
        preview.moderator_membership_id,
        preview.segment_labels,
        input.preview_token
    ]);
    let new_id = req
        .tx
        .query_typed("SELECT app.uuid_v7()", &[])
        .await?[0]
        .get::<_, Uuid>(0);
    let receipt = reserve_receipt(
        req,
        input.client_id,
        "conversations.create_room",
        None,
        &payload,
        new_id,
    )
    .await?;

    if receipt.replay {
        return get_summary(req, receipt.id).await;
    }

    if preview.preview_token != input.preview_token {
        return Err(Refusal::PreviewChanged);
    }

    req.tx
        .query_typed(
            "INSERT INTO conversations (
                id, school_id, kind, notice_id, name, purpose,
                created_by_membership_id, moderator_membership_id, state
             )
             VALUES ($1, app.current_school_id(), 'group_room', NULL, $2, $3,
                     app.current_membership_id(), $4, 'active')",
            &[
                (&receipt.id, Type::UUID),
                (&input.name.trim(), Type::TEXT),
                (&input.purpose.trim(), Type::TEXT),
                (&preview.moderator_membership_id, Type::UUID),
            ],
        )
        .await?;

    for s in &segs {
        req.tx
            .query_typed(
                "INSERT INTO conversation_segments (
                    id, school_id, conversation_id, segment_kind, group_id, membership_id, activity_id,
                    starts_on, added_by_membership_id
                 )
                 SELECT app.uuid_v7(), s.id, $1, $2, $3, $4, $5,
                        (now() AT TIME ZONE s.timezone)::date, app.current_membership_id()
                 FROM schools s WHERE s.id = app.current_school_id()",
                &[
                    (&receipt.id, Type::UUID),
                    (&s.kind_str(), Type::TEXT),
                    (&s.group_id(), Type::UUID),
                    (&s.membership_id(), Type::UUID),
                    (&s.activity_id(), Type::UUID),
                ],
            )
            .await?;
    }

    // Seed initial member windows at history_from_pos = 0 for every currently qualifying member.
    if !preview.member_ids.is_empty() {
        req.tx
            .query_typed(
                "INSERT INTO conversation_member_windows (
                    school_id, conversation_id, membership_id, joined_at, history_from_pos, last_verified_at
                 )
                 SELECT app.current_school_id(), $1, mid, now(), 0, now()
                 FROM unnest($2::uuid[]) AS mid
                 ON CONFLICT (school_id, conversation_id, membership_id) DO NOTHING",
                &[(&receipt.id, Type::UUID), (&preview.member_ids, Type::UUID_ARRAY)],
            )
            .await?;
    }

    let event = AuditEvent::new(actions::ROOM_CREATED, "conversation", receipt.id)
        .change("name", serde_json::Value::Null, json!(input.name.trim()))
        .change("unique_reach", serde_json::Value::Null, json!(preview.unique_reach))
        .change(
            "moderator_membership_id",
            serde_json::Value::Null,
            json!(preview.moderator_membership_id),
        );
    audit(&req.tx, req, req.request_id, &event).await?;

    get_summary(req, receipt.id).await
}

pub async fn wake_members(req: &Request<'_>, conversation_id: Uuid) -> Result<Vec<Uuid>, Refusal> {
    eligible_membership_ids(&req.tx, conversation_id, false, None, 1000).await
}

pub async fn get_summary(req: &Request<'_>, conversation_id: Uuid) -> Result<ConversationSummary, Refusal> {
    let items = list_inner(req, None, true, Some(conversation_id), true).await?;
    items.into_iter().next().ok_or(Refusal::Missing)
}

/// Unread posts of one room for the current member; `c`, `cp` and `w` are the room, their participation
/// and their open membership window.
const UNREAD_POSTS: &str = r"(
                    SELECT count(*) FROM conversation_posts p
                    WHERE p.school_id = c.school_id AND p.conversation_id = c.id
                      AND p.hidden_at IS NULL
                      AND p.post_pos >= coalesce(CASE WHEN c.kind <> 'group_room' THEN 0 ELSE w.history_from_pos END, c.last_post_pos)
                      AND p.post_pos > coalesce(cp.last_read_pos, 0)
                )";

/// The unread conversations of the person, muted and archived ones left out, and their unread private
/// threads (054 FR-020).
pub async fn unread_total(req: &Request<'_>) -> Result<i64, Refusal> {
    let threads = crate::inbox::unread_threads(req).await.map_err(crate::conversations::messages::refused)?;
    if req.actor.role == Role::Student {
        return Ok(threads);
    }
    let sql = format!(
        "{LIVE_ELIGIBLE_CTE}{LIVE_ELIGIBLE_RELATIONSHIPS}
         SELECT count(*) FILTER (WHERE {UNREAD_POSTS} > 0)
         FROM live_eligible_conversations e
         JOIN conversations c ON c.school_id = app.current_school_id() AND c.id = e.conversation_id
         LEFT JOIN conversation_participation cp
           ON cp.school_id = c.school_id AND cp.conversation_id = c.id
          AND cp.membership_id = app.current_membership_id()
         LEFT JOIN conversation_member_windows w
           ON w.school_id = c.school_id AND w.conversation_id = c.id
          AND w.membership_id = app.current_membership_id()
          AND w.ended_at IS NULL
         WHERE c.state <> 'archived'
           AND NOT (coalesce(cp.muted, false) OR (c.kind = 'notice_discussion' AND NOT coalesce(cp.push_opted_in, false)))"
    );
    let rows = req.tx.query_typed(&sql, &[]).await?;
    Ok(threads + rows.first().map_or(0, |r| r.get(0)))
}

pub async fn list(
    req: &Request<'_>,
    kind: Option<ConversationKind>,
    include_archived: bool,
) -> Result<Vec<ConversationSummary>, Refusal> {
    list_inner(req, kind, include_archived, None, true).await
}

/// 054 research R6: the rows of the one list, without resolving the members of each room.
pub(crate) async fn list_rows(req: &Request<'_>) -> Result<Vec<ConversationSummary>, Refusal> {
    list_inner(req, None, false, None, false).await
}

async fn list_inner(
    req: &Request<'_>,
    kind: Option<ConversationKind>,
    include_archived: bool,
    only_id: Option<Uuid>,
    count_members: bool,
) -> Result<Vec<ConversationSummary>, Refusal> {
    if req.actor.role == Role::Student {
        return Err(Refusal::Forbidden);
    }
    let cfg = settings::get(req).await?;
    let kind_str = kind.map(ConversationKind::as_str);

    let sql = format!(
        "{LIVE_ELIGIBLE_CTE}{LIVE_ELIGIBLE_RELATIONSHIPS}
         SELECT c.id, c.kind, c.notice_id, coalesce(c.name, '') AS name, c.purpose, c.state,
                coalesce(mp.name_ar, mp.name_latin, '') AS moderator_label,
                e.is_publisher, e.can_moderate,
                (coalesce(cp.muted, false) OR (c.kind = 'notice_discussion' AND NOT coalesce(cp.push_opted_in, false))) AS muted,
                coalesce(cp.last_read_pos, 0) AS last_read_pos,
                coalesce(CASE WHEN c.kind <> 'group_room' THEN 0 ELSE w.history_from_pos END, c.last_post_pos) AS floor_pos,
                c.pinned_post_id, c.pinned_text,
                c.last_post_pos, c.last_change_pos, c.updated_at,
                c.kind = 'direct' OR EXISTS (
                    SELECT FROM memberships m
                    JOIN conv_ctx ctx ON ctx.school_id = m.school_id
                    WHERE m.id = c.moderator_membership_id
                      AND m.role IN ('director', 'administrator', 'teacher', 'finance_officer')
                      AND m.status = 'active'
                      AND daterange(m.starts_on, m.ends_on) @> ctx.school_day
                ) AS moderator_active,
                (
                    (c.kind = 'group_room' AND EXISTS (
                        SELECT FROM conversation_segments seg
                        JOIN conv_ctx ctx ON ctx.school_id = seg.school_id
                        WHERE seg.school_id = c.school_id AND seg.conversation_id = c.id
                          AND seg.segment_kind IN ('group_guardians', 'activity_guardians')
                          AND daterange(seg.starts_on, seg.ends_on) @> ctx.school_day
                    ))
                    OR (c.kind = 'notice_discussion' AND EXISTS (
                        SELECT FROM inbox_recipients ir
                        WHERE ir.school_id = c.school_id AND ir.notice_id = c.notice_id
                          AND ir.addressed_role = 'guardian'
                    ))
                ) AS includes_guardians,
{UNREAD_POSTS} AS unread_count,
                (
                    SELECT p.body FROM conversation_posts p
                    WHERE p.school_id = c.school_id AND p.conversation_id = c.id
                      AND p.hidden_at IS NULL
                      AND p.post_pos >= coalesce(CASE WHEN c.kind <> 'group_room' THEN 0 ELSE w.history_from_pos END, c.last_post_pos)
                    ORDER BY p.post_pos DESC LIMIT 1
                ) AS latest_excerpt,
                (
                    SELECT p.id FROM conversation_posts p
                    WHERE p.school_id = c.school_id AND p.id = c.pinned_post_id
                      AND p.hidden_at IS NULL
                      AND p.post_pos >= coalesce(CASE WHEN c.kind <> 'group_room' THEN 0 ELSE w.history_from_pos END, c.last_post_pos)
                ) AS visible_pinned_id,
                pm.id AS peer_membership, pm.person_id AS peer_person,
                coalesce(pp.name_ar, pp.name_latin, '') AS peer_name, pm.role::text AS peer_role, pp.form_of_address AS peer_form,
                (SELECT st.id FROM staff st WHERE st.school_id = pm.school_id AND st.person_id = pm.person_id
                  ORDER BY st.starts_on DESC LIMIT 1) AS peer_staff,
                (SELECT g.id FROM guardians g WHERE g.school_id = pm.school_id AND g.person_id = pm.person_id LIMIT 1) AS peer_guardian
         FROM live_eligible_conversations e
         JOIN conversations c ON c.school_id = app.current_school_id() AND c.id = e.conversation_id
         LEFT JOIN memberships mm ON mm.school_id = c.school_id AND mm.id = c.moderator_membership_id
         LEFT JOIN persons mp ON mp.school_id = mm.school_id AND mp.id = mm.person_id
         LEFT JOIN conversation_participation cp
           ON cp.school_id = c.school_id AND cp.conversation_id = c.id
          AND cp.membership_id = app.current_membership_id()
         LEFT JOIN conversation_member_windows w
           ON w.school_id = c.school_id AND w.conversation_id = c.id
          AND w.membership_id = app.current_membership_id()
          AND w.ended_at IS NULL
         LEFT JOIN memberships pm ON pm.school_id = c.school_id AND c.kind = 'direct'
           AND pm.id = CASE WHEN c.direct_low = app.current_membership_id() THEN c.direct_high ELSE c.direct_low END
         LEFT JOIN persons pp ON pp.school_id = pm.school_id AND pp.id = pm.person_id
         WHERE ($1::text IS NULL OR c.kind = $1)
           -- 054 FR-007: an empty direct conversation is listed for nobody; its opener reaches it by id.
           AND (c.kind <> 'direct' OR c.last_post_pos > 0 OR c.id = $3)
           AND ($2::bool OR c.state <> 'archived')
           AND ($3::uuid IS NULL OR c.id = $3)
         ORDER BY c.updated_at DESC, c.id DESC
         LIMIT 100"
    );

    let rows = req
        .tx
        .query_typed(
            &sql,
            &[
                (&kind_str, Type::TEXT),
                (&include_archived, Type::BOOL),
                (&only_id, Type::UUID),
            ],
        )
        .await?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let id: Uuid = row.get(0);
        let conv_kind = ConversationKind::parse(row.get::<_, &str>(1)).ok_or(Refusal::Invalid)?;
        let raw_state = ConversationState::parse(row.get::<_, &str>(5)).ok_or(Refusal::Invalid)?;
        let moderator_active: bool = row.get(17);
        let effective_state = if raw_state == ConversationState::Active && !moderator_active {
            ConversationState::Paused
        } else {
            raw_state
        };
        let setting_on = match conv_kind {
            ConversationKind::GroupRoom => cfg.group_chat_enabled,
            ConversationKind::NoticeDiscussion => cfg.notice_discussions_enabled,
            ConversationKind::Direct => true,
        };
        // A direct row never resolves members: there are two (research R6).
        let peer = match conv_kind {
            ConversationKind::Direct => Some(direct::Peer {
                membership_id: row.get("peer_membership"),
                person_id: row.get("peer_person"),
                name: row.get("peer_name"),
                role: Role::parse(row.get::<_, &str>("peer_role")).ok_or(Refusal::Invalid)?,
                form_of_address: row.get("peer_form"),
                staff_id: row.get("peer_staff"),
                guardian_id: row.get("peer_guardian"),
            }),
            _ => None,
        };
        let visible_pinned_id: Option<Uuid> = row.get(21);
        let pinned_text: Option<String> = row.get(13);
        let member_count = match peer {
            Some(_) => 2,
            None if count_members => eligible_membership_ids(&req.tx, id, false, None, 500).await?.len() as i64,
            None => 0,
        };
        let (may_write, reviews) = match &peer {
            Some(p) if only_id.is_some() => (direct::may_converse(req, p).await?, direct::reviews(req, id).await?),
            _ => (true, Vec::new()),
        };

        out.push(ConversationSummary {
            id,
            kind: conv_kind,
            notice_id: row.get(2),
            name: peer.as_ref().map_or_else(|| row.get(3), |p| p.name.clone()),
            purpose: row.get(4),
            state: effective_state,
            moderator_label: row.get(6),
            member_count,
            unread_count: row.get(19),
            muted: row.get(9),
            can_post: effective_state == ConversationState::Active && setting_on && may_write,
            can_moderate: row.get(8),
            is_publisher: row.get(7),
            includes_guardians: row.get(18),
            pinned_post_id: visible_pinned_id,
            pinned_text: if visible_pinned_id.is_some() {
                pinned_text
            } else {
                None
            },
            latest_excerpt: row.get(20),
            last_post_pos: row.get(14),
            last_change_pos: row.get(15),
            updated_at: row.get(16),
            peer,
            reviews,
        });
    }
    Ok(out)
}
