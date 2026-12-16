, draft AS MATERIALIZED (
    SELECT d.*
    FROM context ctx JOIN inbox_drafts d ON d.school_id = ctx.school_id AND d.owner_id = ctx.membership_id
    WHERE d.id = $1 AND d.published_notice_id IS NULL
),
selected_groups AS MATERIALIZED (
    SELECT g.id, g.label
    FROM publishable_groups g JOIN draft d ON g.id = ANY (d.group_ids)
),
students_in_selected AS MATERIALIZED (
    SELECT s.id, s.person_id, g.id AS group_id, g.label AS class_label
    FROM selected_groups g
    JOIN group_enrolments e ON e.group_id = g.id
    JOIN context ctx ON ctx.school_id = e.school_id AND daterange(e.starts_on, e.ends_on) @> ctx.school_day
    JOIN students s ON s.school_id = e.school_id AND s.id = e.student_id AND s.status = 'enrolled'
),
current_family_links AS (
    SELECT gl.id, gl.student_id, ga.person_id
    FROM context ctx
    JOIN guardian_links gl ON gl.school_id = ctx.school_id
    JOIN guardians ga ON ga.school_id = gl.school_id AND ga.id = gl.guardian_id
    JOIN persons p ON p.school_id = ga.school_id AND p.id = ga.person_id AND p.archived_at IS NULL
    WHERE gl.verified_at IS NOT NULL AND daterange(gl.starts_on, gl.ends_on) @> ctx.school_day
),
matches AS MATERIALIZED (
    SELECT gl.person_id, 'guardian'::role AS addressed_role, NULL::uuid AS staff_membership_id,
           s.id AS student_id, gl.id AS guardian_link_id,
           s.group_id, s.class_label
    FROM draft d JOIN students_in_selected s ON d.mode = 'groups' AND d.group_recipients IN ('guardians', 'both')
    JOIN current_family_links gl ON gl.student_id = s.id
    UNION ALL
    SELECT gl.person_id, 'guardian'::role, NULL::uuid, gl.student_id, gl.id, NULL::uuid, NULL::text
    FROM draft d JOIN current_family_links gl ON d.mode = 'all_guardians'
    JOIN students s ON s.school_id = d.school_id AND s.id = gl.student_id AND s.status = 'enrolled'
    UNION ALL
    SELECT s.person_id, 'student'::role, NULL::uuid, s.id, NULL::uuid, s.group_id, s.class_label
    FROM draft d JOIN students_in_selected s ON d.mode = 'groups' AND d.group_recipients IN ('students', 'both')
    JOIN context ctx ON ctx.school_id = d.school_id
    WHERE EXISTS (
        SELECT FROM memberships m
        WHERE m.school_id = d.school_id AND m.person_id = s.person_id AND m.role = 'student'
          AND m.status = 'active' AND daterange(m.starts_on, m.ends_on) @> ctx.school_day
    )
    UNION ALL
    SELECT a.person_id, a.role, a.id, NULL::uuid, NULL::uuid, NULL::uuid, NULL::text
    FROM draft d JOIN addressable_staff a ON d.mode = 'all_staff'
        OR (d.mode = 'teachers_only' AND a.role = 'teacher')
        OR (d.mode = 'selected_staff' AND a.id = ANY (d.staff_ids))
),
resolved AS (
    SELECT d.id, d.revision, coalesce((SELECT array_agg(label ORDER BY id) FROM selected_groups), '{}') AS labels,
           (SELECT count(*) FROM (SELECT DISTINCT person_id, addressed_role FROM matches) p) AS recipient_count,
           cardinality(d.group_ids) = (SELECT count(*) FROM selected_groups)
               AND cardinality(d.staff_ids) = (SELECT count(*) FROM addressable_staff a WHERE a.id = ANY (d.staff_ids))
               AS selection_available,
           btrim(d.body) <> ''
               AND (d.mode <> 'groups' OR (d.group_recipients IS NOT NULL AND cardinality(d.group_ids) > 0))
               AND (d.mode <> 'selected_staff' OR cardinality(d.staff_ids) > 0)
               AND (ctx.actor_role IN ('director', 'administrator') OR (ctx.actor_role = 'teacher' AND d.mode = 'groups'))
               AND (NOT d.discussion_enabled OR (
                   coalesce((SELECT cs.notice_discussions_enabled FROM conversation_settings cs
                             WHERE cs.school_id = d.school_id), false)
                   AND coalesce(d.group_recipients, '') <> 'students'
               ))
               AS ready,
           encode(sha256(convert_to(jsonb_build_array(
               d.school_id, d.owner_id, d.id, d.revision, d.mode, d.group_recipients, d.discussion_enabled,
               ctx.name_ar, ctx.name_latin,
               (SELECT jsonb_agg(jsonb_build_array(id, label) ORDER BY id) FROM selected_groups),
               (SELECT jsonb_agg(to_jsonb(m) ORDER BY person_id, addressed_role, staff_membership_id, student_id,
                                  guardian_link_id, group_id) FROM matches m)
           )::text, 'UTF8')), 'hex') AS digest
    FROM draft d JOIN context ctx ON ctx.school_id = d.school_id
)
