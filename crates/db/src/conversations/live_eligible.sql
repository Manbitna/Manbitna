
, live_eligible_conversations AS (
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
