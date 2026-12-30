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
family_links AS (
    SELECT gl.verified_at IS NOT NULL AS verified, gl.id, gl.student_id, ga.person_id, gl.guardian_id, gl.relationship, gl.receives_attendance,
           coalesce(p.name_ar, p.name_latin) AS label
    FROM context ctx
    JOIN guardian_links gl ON gl.school_id = ctx.school_id
    JOIN guardians ga ON ga.school_id = gl.school_id AND ga.id = gl.guardian_id
    JOIN persons p ON p.school_id = ga.school_id AND p.id = ga.person_id AND p.archived_at IS NULL
    WHERE daterange(gl.starts_on, gl.ends_on) @> ctx.school_day
),
current_family_links AS (
    SELECT * FROM family_links WHERE verified
),
selected_pupils AS MATERIALIZED (
    SELECT s.id, coalesce(p.name_ar, p.name_latin) AS label
    FROM draft d JOIN pupil_reach r ON d.mode = 'pupils' AND r.id = ANY (d.student_ids)
    JOIN students s ON s.school_id = d.school_id AND s.id = r.id
    JOIN persons p ON p.school_id = s.school_id AND p.id = s.person_id
),
pupil_choices AS MATERIALIZED (
    SELECT DISTINCT ON (c.student_id, c.guardian_id) c.student_id, c.guardian_id, c.ticked
    FROM draft d JOIN inbox_pupil_choices c ON c.school_id = d.school_id AND c.draft_id = d.id
    ORDER BY c.student_id, c.guardian_id, c.recorded_at DESC, c.id DESC
),
-- FR-029/FR-030: every current verified link, ticked by default unless the item type narrows the
-- default to attendance-update guardians; the office's latest tick or untick wins.
pupil_links AS MATERIALIZED (
    SELECT p.id AS student_id, gl.id AS link_id, gl.guardian_id, gl.person_id, gl.label,
           gl.relationship::text AS relationship,
           coalesce(c.ticked, NOT coalesce((d.item ->> 'attendanceGuardiansOnly')::boolean, false)
               OR gl.receives_attendance) AS ticked
    FROM draft d JOIN selected_pupils p ON true
    JOIN current_family_links gl ON gl.student_id = p.id
    LEFT JOIN pupil_choices c ON c.student_id = p.id AND c.guardian_id = gl.guardian_id
),
-- FR-036: a copy carries only its own pupil's class labels.
pupil_labels AS MATERIALIZED (
    SELECT p.id AS student_id, g.id AS group_id, g.label
    FROM selected_pupils p
    JOIN context ctx ON true
    JOIN group_enrolments e ON e.school_id = ctx.school_id AND e.student_id = p.id
        AND daterange(e.starts_on, e.ends_on) @> ctx.school_day
    JOIN groups g ON g.school_id = e.school_id AND g.id = e.group_id AND g.archived_at IS NULL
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
    UNION ALL
    -- FR-035: guardians only, in the guardian context.
    SELECT l.person_id, 'guardian'::role, NULL::uuid, l.student_id, l.link_id, lb.group_id, lb.label
    FROM pupil_links l LEFT JOIN pupil_labels lb ON lb.student_id = l.student_id
    WHERE l.ticked
),
resolved AS (
    SELECT d.id, d.revision,
           -- FR-037: guardians of the selection who receive nothing because no link of theirs is verified.
           (SELECT count(DISTINCT l.person_id) FROM family_links l
            JOIN students s ON s.school_id = d.school_id AND s.id = l.student_id AND s.status = 'enrolled'
            WHERE NOT l.verified AND NOT EXISTS (SELECT FROM matches m WHERE m.person_id = l.person_id AND m.addressed_role = 'guardian')
              AND CASE d.mode
                    WHEN 'all_guardians' THEN true
                    WHEN 'groups' THEN d.group_recipients IN ('guardians', 'both') AND l.student_id IN (SELECT id FROM students_in_selected)
                    WHEN 'pupils' THEN l.student_id IN (SELECT id FROM selected_pupils)
                    ELSE false END) AS excluded_unverified,
           CASE WHEN d.mode = 'pupils'
               THEN coalesce((SELECT array_agg(DISTINCT label ORDER BY label) FROM pupil_labels), '{}')
               ELSE coalesce((SELECT array_agg(label ORDER BY id) FROM selected_groups), '{}') END AS labels,
           -- A child-specific item sends one copy per pupil (FR-031), so a sibling's guardian counts twice.
           CASE WHEN d.item IS NOT NULL
               THEN (SELECT count(*) FROM (SELECT DISTINCT person_id, student_id FROM matches) p)
               ELSE (SELECT count(*) FROM (SELECT DISTINCT person_id, addressed_role FROM matches) p) END AS recipient_count,
           cardinality(d.group_ids) = (SELECT count(*) FROM selected_groups)
               AND cardinality(d.staff_ids) = (SELECT count(*) FROM addressable_staff a WHERE a.id = ANY (d.staff_ids))
               AND cardinality(d.student_ids) = (SELECT count(*) FROM selected_pupils)
               AS selection_available,
           (SELECT count(*) FROM selected_pupils p
            WHERE NOT EXISTS (SELECT FROM pupil_links l WHERE l.student_id = p.id AND l.ticked)) AS empty_pupils,
           btrim(d.body) <> ''
               AND (d.mode <> 'groups' OR (d.group_recipients IS NOT NULL AND cardinality(d.group_ids) > 0))
               AND (d.mode <> 'selected_staff' OR cardinality(d.staff_ids) > 0)
               AND (d.mode <> 'pupils' OR cardinality(d.student_ids) > 0)
               AND (ctx.actor_role IN ('director', 'administrator')
                    OR (ctx.actor_role = 'teacher' AND (d.mode = 'groups' OR (d.mode = 'pupils'
                        AND (d.item IS NULL OR coalesce((d.item ->> 'teachersMaySend')::boolean, false))))))
               AND (NOT d.discussion_enabled OR (d.mode <> 'pupils' AND
                   coalesce((SELECT cs.notice_discussions_enabled FROM conversation_settings cs
                             WHERE cs.school_id = d.school_id), false)
                   AND coalesce(d.group_recipients, '') <> 'students'
               ))
               AS ready,
           encode(sha256(convert_to(jsonb_build_array(
               d.school_id, d.owner_id, d.id, d.revision, d.mode, d.group_recipients, d.discussion_enabled,
               d.student_ids, d.item,
               ctx.name_ar, ctx.name_latin,
               (SELECT jsonb_agg(jsonb_build_array(id, label) ORDER BY id) FROM selected_groups),
               (SELECT jsonb_agg(to_jsonb(m) ORDER BY person_id, addressed_role, staff_membership_id, student_id,
                                  guardian_link_id, group_id) FROM matches m)
           )::text, 'UTF8')), 'hex') AS digest
    FROM draft d JOIN context ctx ON ctx.school_id = d.school_id
)
