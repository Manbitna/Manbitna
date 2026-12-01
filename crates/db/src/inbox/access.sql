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
