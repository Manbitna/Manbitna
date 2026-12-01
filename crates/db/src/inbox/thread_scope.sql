, thread_scope AS (
    SELECT t.*, coalesce(p.name_ar, p.name_latin) AS participant_name,
        coalesce((SELECT event.kind FROM inbox_thread_events event
                  WHERE event.school_id = t.school_id AND event.thread_id = t.id
                    AND event.kind IN ('opened', 'resolved') ORDER BY event.sequence DESC LIMIT 1), 'opened') AS state,
        (SELECT event.assignee_id FROM inbox_thread_events event
         WHERE event.school_id = t.school_id AND event.thread_id = t.id AND event.kind = 'assigned'
         ORDER BY event.sequence DESC LIMIT 1) AS assignee_id,
        CASE t.participant_role
            WHEN 'guardian' THEN EXISTS (
                SELECT FROM guardian_links anchor JOIN guardians ga
                    ON ga.school_id = anchor.school_id AND ga.id = anchor.guardian_id
                    AND ga.person_id = t.participant_person_id
                WHERE anchor.school_id = t.school_id AND anchor.id = t.guardian_link_id
                  AND anchor.student_id = t.child_id AND anchor.verified_at IS NOT NULL
                  AND anchor.starts_on <= ctx.school_day
                  AND (SELECT range_agg(daterange(gl.starts_on, gl.ends_on)) FROM guardian_links gl
                       WHERE gl.school_id = anchor.school_id AND gl.guardian_id = anchor.guardian_id
                         AND gl.student_id = anchor.student_id AND gl.verified_at IS NOT NULL)
                      @> daterange(anchor.starts_on, ctx.school_day + 1)
            )
            WHEN 'student' THEN EXISTS (
                SELECT FROM students s WHERE s.school_id = t.school_id AND s.id = t.child_id
                    AND s.person_id = t.participant_person_id AND s.status = 'enrolled'
            )
            ELSE true
        END AS family_current
    FROM context ctx JOIN inbox_threads t ON t.school_id = ctx.school_id
    JOIN persons p ON p.school_id = t.school_id AND p.id = t.participant_person_id
),
thread_membership AS (
    SELECT t.*, (t.participant_person_id = ctx.person_id AND t.participant_role::text = ctx.actor_role)
           OR coalesce(t.teacher_membership_id = ctx.membership_id, false)
           OR coalesce(t.assignee_id = ctx.membership_id, false) AS participant
    FROM context ctx JOIN thread_scope t ON t.school_id = ctx.school_id
)
