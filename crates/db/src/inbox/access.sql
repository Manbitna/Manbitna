WITH context AS (
    SELECT s.id AS school_id, (now() AT TIME ZONE s.timezone)::date AS school_day,
           app.current_actor_role() AS actor_role, app.current_person_id() AS person_id,
           app.current_membership_id() AS membership_id, s.name_ar, s.name_latin
    FROM schools s WHERE s.id = (SELECT app.current_school_id())
),
publishable_groups AS (
    SELECT g.id, g.label
    FROM context ctx
    JOIN groups g ON g.school_id = ctx.school_id AND g.archived_at IS NULL
    WHERE ctx.actor_role IN ('director', 'administrator')
       OR (ctx.actor_role = 'teacher' AND (
            EXISTS (
                SELECT FROM staff st JOIN teaching_assignments a
                    ON a.school_id = st.school_id AND a.staff_id = st.id
                WHERE st.school_id = g.school_id AND st.person_id = ctx.person_id AND a.group_id = g.id
                  AND daterange(st.starts_on, st.ends_on) @> ctx.school_day
                  AND daterange(a.starts_on, a.ends_on) @> ctx.school_day
            )
            OR EXISTS (
                SELECT FROM permission_grants grant_row
                WHERE grant_row.school_id = ctx.school_id AND grant_row.membership_id = ctx.membership_id
                  AND grant_row.permission = 'cover_announcements'
                  AND grant_row.scope ->> 'group_id' = g.id::text
                  AND grant_row.granted_at <= now() AND grant_row.ends_at > now()
                  AND grant_row.revoked_at IS NULL
            )
       ))
),
addressable_staff AS (
    SELECT m.id, m.person_id, m.role, coalesce(p.name_ar, p.name_latin) AS label
    FROM context ctx
    JOIN memberships m ON m.school_id = ctx.school_id
    JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id AND p.archived_at IS NULL
    WHERE m.role IN ('director', 'administrator', 'teacher', 'finance_officer')
      AND m.status = 'active' AND daterange(m.starts_on, m.ends_on) @> ctx.school_day
      AND ctx.actor_role IN ('director', 'administrator')
)
,
-- 005 FR-029: pupils the sender may address by name. The office reaches every enrolled pupil; a
-- teacher the pupils of a currently assigned group, or of a group whose session today they cover
-- under a 004 cover assignment that has not ended.
pupil_reach AS (
    SELECT s.id
    FROM context ctx JOIN students s ON s.school_id = ctx.school_id AND s.status = 'enrolled'
    WHERE ctx.actor_role IN ('director', 'administrator')
       OR (ctx.actor_role = 'teacher' AND EXISTS (
            SELECT FROM staff st
            JOIN group_enrolments e ON e.school_id = st.school_id AND e.student_id = s.id
                AND daterange(e.starts_on, e.ends_on) @> ctx.school_day
            WHERE st.school_id = ctx.school_id AND st.person_id = ctx.person_id
              AND daterange(st.starts_on, st.ends_on) @> ctx.school_day
              AND (EXISTS (
                    SELECT FROM teaching_assignments a
                    WHERE a.school_id = st.school_id AND a.staff_id = st.id AND a.group_id = e.group_id
                      AND daterange(a.starts_on, a.ends_on) @> ctx.school_day)
                OR EXISTS (
                    SELECT FROM cover_assignments ca
                    JOIN sessions cs ON cs.school_id = ca.school_id AND cs.id = ca.session_id
                    WHERE ca.school_id = st.school_id AND ca.substitute_staff_id = st.id AND ca.ended_at IS NULL
                      AND cs.session_date = ctx.school_day AND cs.group_id = e.group_id))
       ))
),
-- A teacher's own per-pupil notices, and whether some or all of their pupils are still in reach.
teacher_pupil_notices AS (
    SELECT np.notice_id, bool_or(r.id IS NOT NULL) AS some_in_reach, bool_and(r.id IS NOT NULL) AS all_in_reach
    FROM (
        SELECT n.id AS notice_id, coalesce(ci.student_id, s.id) AS student_id
        FROM context ctx
        JOIN inbox_notices n ON n.school_id = ctx.school_id AND n.author_id = ctx.membership_id
            AND n.audience_kind = 'pupils'
        LEFT JOIN inbox_child_items ci ON ci.school_id = n.school_id AND ci.notice_id = n.id
        LEFT JOIN inbox_drafts d ON ci.notice_id IS NULL AND d.school_id = n.school_id AND d.published_notice_id = n.id
        LEFT JOIN LATERAL unnest(d.student_ids) s(id) ON true
        WHERE ctx.actor_role = 'teacher'
    ) np LEFT JOIN pupil_reach r ON r.id = np.student_id
    GROUP BY np.notice_id
)
