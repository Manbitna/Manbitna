//! Live eligibility checks, member history-floor windows, and moderator liveness (031 FR-002, FR-004, FR-010–011).

use domain::conversations::{ConversationKind, ConversationState};
use tokio_postgres::GenericClient;
use tokio_postgres::types::Type;
use uuid::Uuid;

use crate::context::Request;
use crate::conversations::Refusal;

/// SQL CTE resolving every conversation the current adult actor is LIVE-eligible to access today.
/// Students always get 0 rows (`ctx.actor_role <> 'student'`).
/// Never relies on `conversation_member_windows` for granting access — live school relationships only.
pub(crate) const LIVE_ELIGIBLE_CTE: &str = r#"
WITH conv_ctx AS (
    SELECT s.id AS school_id,
           (now() AT TIME ZONE s.timezone)::date AS school_day,
           app.current_actor_role() AS actor_role,
           app.current_person_id() AS person_id,
           app.current_membership_id() AS membership_id
    FROM schools s
    WHERE s.id = (SELECT app.current_school_id())
),
live_eligible_conversations AS (
    SELECT c.id AS conversation_id,
           (
               (c.kind = 'notice_discussion' AND EXISTS (
                   SELECT FROM inbox_notices n
                   WHERE n.school_id = c.school_id AND n.id = c.notice_id
                     AND n.author_id = ctx.membership_id
               ))
               OR (c.kind = 'group_room' AND c.created_by_membership_id = ctx.membership_id)
           ) AS is_publisher,
           (
               c.moderator_membership_id = ctx.membership_id
               OR ctx.actor_role IN ('director', 'administrator')
           ) AS can_moderate
    FROM conv_ctx ctx
    JOIN conversations c ON c.school_id = ctx.school_id
    WHERE ctx.actor_role <> 'student'
      AND (
        -- Notice discussions: author, office, or still-live adult recipient via 005 inbox_live_paths
        (c.kind = 'notice_discussion' AND (
            EXISTS (
                SELECT FROM inbox_notices n
                WHERE n.school_id = c.school_id AND n.id = c.notice_id
                  AND (n.author_id = ctx.membership_id OR ctx.actor_role IN ('director', 'administrator'))
            )
            OR EXISTS (
                SELECT FROM inbox_live_paths lp
                WHERE lp.school_id = c.school_id
                  AND lp.notice_id = c.notice_id
                  AND lp.person_id = ctx.person_id
                  AND lp.addressed_role::text = ctx.actor_role
                  AND (lp.staff_membership_id IS NULL OR lp.staff_membership_id = ctx.membership_id)
            )
        ))
        OR
        -- Group rooms: active moderator or matching an active segment rule today
        (c.kind = 'group_room' AND (
            c.moderator_membership_id = ctx.membership_id
            OR EXISTS (
                SELECT FROM conversation_segments seg
                WHERE seg.school_id = c.school_id
                  AND seg.conversation_id = c.id
                  AND daterange(seg.starts_on, seg.ends_on) @> ctx.school_day
                  AND (
                    (seg.segment_kind = 'all_staff'
                     AND ctx.actor_role IN ('director', 'administrator', 'teacher', 'finance_officer'))
                    OR (seg.segment_kind = 'teachers_only'
                        AND ctx.actor_role = 'teacher'
                        AND EXISTS (
                            SELECT FROM staff st
                            WHERE st.school_id = ctx.school_id AND st.person_id = ctx.person_id
                              AND daterange(st.starts_on, st.ends_on) @> ctx.school_day
                        ))
                    OR (seg.segment_kind = 'group_teachers'
                        AND ctx.actor_role = 'teacher'
                        AND EXISTS (
                            SELECT FROM staff st
                            WHERE st.school_id = ctx.school_id AND st.person_id = ctx.person_id
                              AND daterange(st.starts_on, st.ends_on) @> ctx.school_day
                              AND (
                                EXISTS (
                                    SELECT FROM teaching_assignments ta
                                    WHERE ta.school_id = st.school_id AND ta.staff_id = st.id
                                      AND ta.group_id = seg.group_id
                                      AND daterange(ta.starts_on, ta.ends_on) @> ctx.school_day
                                )
                                OR EXISTS (
                                    SELECT FROM cover_assignments ca
                                    JOIN sessions cs ON cs.school_id = ca.school_id AND cs.id = ca.session_id
                                    WHERE ca.school_id = st.school_id
                                      AND ca.substitute_staff_id = st.id
                                      AND ca.ended_at IS NULL
                                      AND cs.group_id = seg.group_id
                                      AND cs.session_date = ctx.school_day
                                )
                              )
                        ))
                    OR (seg.segment_kind = 'group_guardians'
                        AND ctx.actor_role = 'guardian'
                        AND EXISTS (
                            SELECT FROM guardians ga
                            JOIN guardian_links gl ON gl.school_id = ga.school_id AND gl.guardian_id = ga.id
                            JOIN students s ON s.school_id = gl.school_id AND s.id = gl.student_id
                            JOIN group_enrolments ge ON ge.school_id = s.school_id AND ge.student_id = s.id
                            WHERE ga.school_id = ctx.school_id
                              AND ga.person_id = ctx.person_id
                              AND gl.verified_at IS NOT NULL
                              AND daterange(gl.starts_on, gl.ends_on) @> ctx.school_day
                              AND s.status = 'enrolled'
                              AND ge.group_id = seg.group_id
                              AND daterange(ge.starts_on, ge.ends_on) @> ctx.school_day
                        ))
                    OR (seg.segment_kind = 'committee_member'
                        AND seg.membership_id = ctx.membership_id)
                  )
            )
        ))
      )
)
"#;

#[derive(Clone, Debug)]
pub struct AccessContext {
    pub conversation_id: Uuid,
    pub kind: ConversationKind,
    pub notice_id: Option<Uuid>,
    pub state: ConversationState,
    pub moderator_membership_id: Uuid,
    pub moderator_active: bool,
    pub access_generation: i64,
    pub last_change_pos: i64,
    pub last_post_pos: i64,
    pub history_from_pos: i64,
    pub is_publisher: bool,
    pub can_moderate: bool,
}

/// Checks live access for `conversation_id`, stamps `ended_at` if previously eligible and now denied,
/// or updates/initializes `conversation_member_windows` (advancing `history_from_pos` on rejoin after a gap).
pub async fn require_access(
    req: &Request<'_>,
    conversation_id: Uuid,
) -> Result<AccessContext, Refusal> {
    if req.actor.role == domain::Role::Student {
        return Err(Refusal::Forbidden);
    }
    let sql = format!(
        "{LIVE_ELIGIBLE_CTE}
         SELECT c.id, c.kind, c.notice_id, c.state, c.moderator_membership_id,
                c.access_generation, c.last_change_pos, c.last_post_pos,
                e.is_publisher, e.can_moderate,
                EXISTS (
                    SELECT FROM memberships m
                    JOIN conv_ctx ctx ON ctx.school_id = m.school_id
                    WHERE m.id = c.moderator_membership_id
                      AND m.role IN ('director', 'administrator', 'teacher', 'finance_officer')
                      AND m.status = 'active'
                      AND daterange(m.starts_on, m.ends_on) @> ctx.school_day
                ) AS moderator_active
         FROM live_eligible_conversations e
         JOIN conversations c ON c.school_id = app.current_school_id() AND c.id = e.conversation_id
         WHERE c.id = $1"
    );
    let rows = req.tx.query_typed(&sql, &[(&conversation_id, Type::UUID)]).await?;
    let Some(row) = rows.first() else {
        let _ = req
            .tx
            .query_typed(
                "UPDATE conversation_member_windows
                 SET ended_at = coalesce(ended_at, now())
                 WHERE school_id = app.current_school_id()
                   AND conversation_id = $1
                   AND membership_id = app.current_membership_id()",
                &[(&conversation_id, Type::UUID)],
            )
            .await;
        return Err(Refusal::Missing);
    };

    let kind = ConversationKind::parse(row.get::<_, &str>(1)).ok_or(Refusal::Invalid)?;
    let state = ConversationState::parse(row.get::<_, &str>(3)).ok_or(Refusal::Invalid)?;
    let last_post_pos: i64 = row.get(7);

    let history_from_pos: i64 = if kind == ConversationKind::NoticeDiscussion {
        0
    } else {
        let win = req
            .tx
            .query_typed(
                "INSERT INTO conversation_member_windows (
                    school_id, conversation_id, membership_id, joined_at, history_from_pos, last_verified_at, ended_at
                 )
                 VALUES (app.current_school_id(), $1, app.current_membership_id(), now(), $2, now(), NULL)
                 ON CONFLICT (school_id, conversation_id, membership_id) DO UPDATE SET
                    history_from_pos = CASE
                        WHEN conversation_member_windows.ended_at IS NOT NULL THEN $2
                        ELSE conversation_member_windows.history_from_pos
                    END,
                    joined_at = CASE
                        WHEN conversation_member_windows.ended_at IS NOT NULL THEN now()
                        ELSE conversation_member_windows.joined_at
                    END,
                    ended_at = NULL,
                    last_verified_at = now()
                 RETURNING history_from_pos",
                &[(&conversation_id, Type::UUID), (&last_post_pos, Type::INT8)],
            )
            .await?;
        win.first().map_or(0, |r| r.get(0))
    };

    Ok(AccessContext {
        conversation_id: row.get(0),
        kind,
        notice_id: row.get(2),
        state,
        moderator_membership_id: row.get(4),
        access_generation: row.get(5),
        last_change_pos: row.get(6),
        last_post_pos,
        is_publisher: row.get(8),
        can_moderate: row.get(9),
        moderator_active: row.get(10),
        history_from_pos,
    })
}

/// Stamps `ended_at` on all room windows for `membership_id` and bumps `access_generation`
/// so cached cursors invalidate and a future rejoin starts with a fresh history floor.
pub async fn mark_membership_revoked(
    tx: &impl GenericClient,
    membership_id: Uuid,
) -> Result<(), Refusal> {
    tx.query_typed(
        "UPDATE conversation_member_windows
         SET ended_at = coalesce(ended_at, now())
         WHERE school_id = app.current_school_id()
           AND membership_id = $1
           AND ended_at IS NULL",
        &[(&membership_id, Type::UUID)],
    )
    .await?;
    tx.query_typed(
        "UPDATE conversations c
         SET access_generation = access_generation + 1
         WHERE c.school_id = app.current_school_id()
           AND EXISTS (
               SELECT FROM conversation_member_windows w
               WHERE w.school_id = c.school_id AND w.conversation_id = c.id AND w.membership_id = $1
           )",
        &[(&membership_id, Type::UUID)],
    )
    .await?;
    Ok(())
}

/// Auto-pauses an `active` conversation when its designated moderator is no longer an active staff
/// membership (FR-011), recording a system transition event and returning the effective state.
pub async fn enforce_active_moderator(
    req: &Request<'_>,
    access: &AccessContext,
) -> Result<ConversationState, Refusal> {
    if access.state != ConversationState::Active || access.moderator_active {
        return Ok(access.state);
    }
    let updated = req
        .tx
        .query_typed(
            "UPDATE conversations
             SET state = 'paused', last_change_pos = last_change_pos + 1, updated_at = now()
             WHERE school_id = app.current_school_id() AND id = $1 AND state = 'active'
             RETURNING last_change_pos",
            &[(&access.conversation_id, Type::UUID)],
        )
        .await?;
    if let Some(row) = updated.first() {
        let change_pos: i64 = row.get(0);
        req.tx
            .query_typed(
                "INSERT INTO conversation_changes (school_id, conversation_id, change_pos, change_kind)
                 VALUES (app.current_school_id(), $1, $2, 'state_changed')",
                &[(&access.conversation_id, Type::UUID), (&change_pos, Type::INT8)],
            )
            .await?;
        req.tx
            .query_typed(
                "INSERT INTO conversation_moderation_events (
                    id, school_id, conversation_id, action, actor_membership_id, reason
                 )
                 VALUES (app.uuid_v7(), app.current_school_id(), $1, 'pause', $2, 'moderator_inactive')",
                &[
                    (&access.conversation_id, Type::UUID),
                    (&access.moderator_membership_id, Type::UUID),
                ],
            )
            .await?;
    }
    Ok(ConversationState::Paused)
}

/// Resolves all currently eligible adult membership IDs for one conversation in the current school.
pub async fn eligible_membership_ids(
    tx: &impl GenericClient,
    conversation_id: Uuid,
    exclude_muted: bool,
    exclude_membership_id: Option<Uuid>,
    limit: i64,
) -> Result<Vec<Uuid>, Refusal> {
    let rows = tx
        .query_typed(
            "WITH school_ctx AS (
                SELECT s.id AS school_id, (now() AT TIME ZONE s.timezone)::date AS school_day
                FROM schools s WHERE s.id = (SELECT app.current_school_id())
            ),
            conv AS (
                SELECT c.id, c.school_id, c.kind, c.notice_id, c.moderator_membership_id
                FROM conversations c
                WHERE c.school_id = (SELECT school_id FROM school_ctx) AND c.id = $1
            ),
            candidates AS (
                SELECT m.id AS membership_id
                FROM conv c
                JOIN school_ctx ctx ON ctx.school_id = c.school_id
                JOIN memberships m ON m.school_id = c.school_id AND m.id = c.moderator_membership_id
                WHERE m.status = 'active' AND m.role <> 'student'
                  AND daterange(m.starts_on, m.ends_on) @> ctx.school_day
                UNION
                SELECT n.author_id
                FROM conv c
                JOIN school_ctx ctx ON ctx.school_id = c.school_id
                JOIN inbox_notices n ON n.school_id = c.school_id AND n.id = c.notice_id
                JOIN memberships m ON m.school_id = c.school_id AND m.id = n.author_id
                WHERE c.kind = 'notice_discussion' AND m.status = 'active' AND m.role <> 'student'
                  AND daterange(m.starts_on, m.ends_on) @> ctx.school_day
                UNION
                SELECT m.id
                FROM conv c
                JOIN school_ctx ctx ON ctx.school_id = c.school_id
                JOIN inbox_live_paths lp ON lp.school_id = c.school_id AND lp.notice_id = c.notice_id
                JOIN memberships m ON m.school_id = c.school_id AND m.person_id = lp.person_id
                  AND m.role = lp.addressed_role
                WHERE c.kind = 'notice_discussion' AND m.status = 'active' AND m.role <> 'student'
                  AND daterange(m.starts_on, m.ends_on) @> ctx.school_day
                  AND (lp.staff_membership_id IS NULL OR lp.staff_membership_id = m.id)
                UNION
                SELECT m.id
                FROM conv c
                JOIN school_ctx ctx ON ctx.school_id = c.school_id
                JOIN conversation_segments seg ON seg.school_id = c.school_id AND seg.conversation_id = c.id
                JOIN memberships m ON m.school_id = c.school_id
                WHERE c.kind = 'group_room'
                  AND daterange(seg.starts_on, seg.ends_on) @> ctx.school_day
                  AND m.status = 'active' AND m.role <> 'student'
                  AND daterange(m.starts_on, m.ends_on) @> ctx.school_day
                  AND (
                    (seg.segment_kind = 'all_staff'
                     AND m.role IN ('director', 'administrator', 'teacher', 'finance_officer'))
                    OR (seg.segment_kind = 'teachers_only'
                        AND m.role = 'teacher'
                        AND EXISTS (
                            SELECT FROM staff st
                            WHERE st.school_id = m.school_id AND st.person_id = m.person_id
                              AND daterange(st.starts_on, st.ends_on) @> ctx.school_day
                        ))
                    OR (seg.segment_kind = 'group_teachers'
                        AND m.role = 'teacher'
                        AND EXISTS (
                            SELECT FROM staff st
                            WHERE st.school_id = m.school_id AND st.person_id = m.person_id
                              AND daterange(st.starts_on, st.ends_on) @> ctx.school_day
                              AND (
                                EXISTS (
                                    SELECT FROM teaching_assignments ta
                                    WHERE ta.school_id = st.school_id AND ta.staff_id = st.id
                                      AND ta.group_id = seg.group_id
                                      AND daterange(ta.starts_on, ta.ends_on) @> ctx.school_day
                                )
                                OR EXISTS (
                                    SELECT FROM cover_assignments ca
                                    JOIN sessions cs ON cs.school_id = ca.school_id AND cs.id = ca.session_id
                                    WHERE ca.school_id = st.school_id
                                      AND ca.substitute_staff_id = st.id
                                      AND ca.ended_at IS NULL
                                      AND cs.group_id = seg.group_id
                                      AND cs.session_date = ctx.school_day
                                )
                              )
                        ))
                    OR (seg.segment_kind = 'group_guardians'
                        AND m.role = 'guardian'
                        AND EXISTS (
                            SELECT FROM guardians ga
                            JOIN guardian_links gl ON gl.school_id = ga.school_id AND gl.guardian_id = ga.id
                            JOIN students s ON s.school_id = gl.school_id AND s.id = gl.student_id
                            JOIN group_enrolments ge ON ge.school_id = s.school_id AND ge.student_id = s.id
                            WHERE ga.school_id = m.school_id AND ga.person_id = m.person_id
                              AND gl.verified_at IS NOT NULL
                              AND daterange(gl.starts_on, gl.ends_on) @> ctx.school_day
                              AND s.status = 'enrolled'
                              AND ge.group_id = seg.group_id
                              AND daterange(ge.starts_on, ge.ends_on) @> ctx.school_day
                        ))
                    OR (seg.segment_kind = 'committee_member' AND seg.membership_id = m.id)
                  )
            )
            SELECT c.membership_id
            FROM candidates c
            LEFT JOIN conversation_participation cp
              ON cp.school_id = app.current_school_id()
             AND cp.conversation_id = $1
             AND cp.membership_id = c.membership_id
            WHERE ($2::bool = false OR coalesce(cp.muted, false) = false)
              AND ($3::uuid IS NULL OR c.membership_id <> $3)
            ORDER BY c.membership_id
            LIMIT $4",
            &[
                (&conversation_id, Type::UUID),
                (&exclude_muted, Type::BOOL),
                (&exclude_membership_id, Type::UUID),
                (&limit, Type::INT8),
            ],
        )
        .await?;
    Ok(rows.into_iter().map(|r| r.get(0)).collect())
}
