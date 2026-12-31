, feature_intent AS (
    SELECT i.school_id, i.id, i.feature_kind, i.event, i.actor_id, coalesce((
               SELECT l.deadline FROM inbox_feature_sources f
               JOIN voice_lessons l ON (l.school_id, l.id) = (f.school_id, f.source_id)
               WHERE (f.school_id, f.intent_id) = (i.school_id, i.id)
                 AND i.feature_kind = 'voice_lesson' AND f.source_table = 'voice_lessons'
           ), i.created_at + interval '23 hours') AS deadline,
           school.school_day, school.name_ar, school.name_latin, school.default_language,
           school.enabled_languages, school.digit_system,
           coalesce(i.category, CASE i.feature_kind
               -- 054: a direct message follows the private-message switches.
               WHEN 'conversation' THEN CASE WHEN EXISTS (
                       SELECT FROM inbox_feature_sources f
                       JOIN conversation_posts post ON post.school_id = f.school_id AND post.id = f.source_id
                       JOIN conversations c ON c.school_id = post.school_id AND c.id = post.conversation_id
                       WHERE f.school_id = i.school_id AND f.intent_id = i.id AND c.kind = 'direct'
                   ) THEN 'private_messages' ELSE 'conversations' END
               WHEN 'message' THEN 'private_messages'
               WHEN 'assignment' THEN 'private_messages'
               WHEN 'progress' THEN 'student_progress'
               WHEN 'activity_reply' THEN 'school_notices'
               WHEN 'tuition_payment' THEN 'tuition'
               ELSE 'suggestions'
           END) AS category
    FROM inbox_alert_intents i JOIN job_school school ON school.id = i.school_id
    WHERE i.id = FEATURE_INTENT_ID AND i.feature_kind IS NOT NULL
      AND (NOT FEATURE_DISPATCH OR (i.feature_ready_at <= now() AND i.created_at > now() - interval '23 hours'))
), feature_sources AS MATERIALIZED (
    SELECT f.*, i.feature_kind, i.school_day
    FROM feature_intent i JOIN inbox_feature_sources f ON f.school_id = i.school_id AND f.intent_id = i.id
), feature_members AS (
    SELECT m.id, m.school_id, m.role, m.person_id, i.school_day,
           coalesce(pref.enabled, true) AS push_enabled, coalesce(mail.enabled, false) AS email_enabled
    FROM feature_intent i JOIN memberships m ON m.school_id = i.school_id
    JOIN persons p ON p.school_id = m.school_id AND p.id = m.person_id AND p.archived_at IS NULL
    LEFT JOIN notification_preferences pref ON pref.school_id = m.school_id AND pref.membership_id = m.id
      AND pref.category = i.category
    LEFT JOIN notification_email_preferences mail ON mail.school_id = m.school_id AND mail.membership_id = m.id
      AND mail.category = i.category
    WHERE m.status = 'active' AND m.account_id IS NOT NULL AND daterange(m.starts_on, m.ends_on) @> i.school_day
      AND FEATURE_MEMBER_FILTER
), feature_threads AS (
    SELECT f.school_id, f.feature_kind, msg.thread_id, msg.actor_id, NULL::uuid AS assignee_id
    FROM feature_sources f JOIN inbox_messages msg ON msg.school_id = f.school_id AND msg.id = f.source_id
    WHERE f.feature_kind = 'message'
    UNION ALL
    SELECT f.school_id, f.feature_kind, ev.thread_id, ev.actor_id, ev.assignee_id
    FROM feature_sources f JOIN inbox_thread_events ev ON ev.school_id = f.school_id AND ev.id = f.source_id
    WHERE f.feature_kind = 'assignment' AND ev.kind = 'assigned'
      AND NOT EXISTS (SELECT FROM inbox_thread_events newer WHERE newer.school_id = ev.school_id
          AND newer.thread_id = ev.thread_id AND newer.kind = 'assigned' AND newer.sequence > ev.sequence)
), progress_targets AS (
    SELECT l.school_id, l.student_id, l.actor_membership_id
    FROM feature_sources f JOIN progress_lessons l ON l.school_id = f.school_id AND l.id = f.source_id
    WHERE f.source_table = 'progress_lessons'
      AND (NOT FEATURE_DISPATCH OR l.voided OR NOT (
          SELECT latest.voided FROM progress_lessons latest WHERE latest.school_id = l.school_id
            AND latest.root_id = l.root_id ORDER BY latest.position DESC LIMIT 1
      ))
    UNION ALL
    SELECT p.school_id, l.student_id, p.actor_membership_id
    FROM feature_sources f JOIN progress_practice p ON p.school_id = f.school_id AND p.id = f.source_id
    JOIN progress_lessons l ON l.school_id = p.school_id AND l.id = p.lesson_root_id
    WHERE f.source_table = 'progress_practice'
      AND (NOT FEATURE_DISPATCH OR NOT (
          SELECT latest.voided FROM progress_lessons latest WHERE latest.school_id = l.school_id
            AND latest.root_id = l.root_id ORDER BY latest.position DESC LIMIT 1
      ))
    UNION ALL
    SELECT h.school_id, h.student_id, h.actor_membership_id
    FROM feature_sources f JOIN progress_handins h ON h.school_id = f.school_id AND h.id = f.source_id
    WHERE f.source_table = 'progress_handins'
      AND (NOT FEATURE_DISPATCH OR NOT (
          SELECT latest.withdrawn FROM progress_exercises latest WHERE latest.school_id = h.school_id
            AND latest.root_id = h.exercise_root_id ORDER BY latest.position DESC LIMIT 1
      ))
    UNION ALL
    SELECT n.school_id, n.student_id, n.actor_membership_id
    FROM feature_sources f JOIN progress_notes n ON n.school_id = f.school_id AND n.id = f.source_id
    WHERE f.source_table = 'progress_notes'
    UNION ALL
    SELECT e.school_id, enrol.student_id, e.actor_membership_id
    FROM feature_sources f JOIN progress_exercises e ON e.school_id = f.school_id AND e.id = f.source_id
    JOIN group_enrolments enrol ON enrol.school_id = e.school_id AND enrol.group_id = e.group_id
      AND daterange(enrol.starts_on, enrol.ends_on) @> f.school_day
    JOIN students s ON s.school_id = enrol.school_id AND s.id = enrol.student_id AND s.status = 'enrolled'
    WHERE f.source_table = 'progress_exercises'
      AND daterange(enrol.starts_on, enrol.ends_on) @> e.due_on
      AND (NOT FEATURE_DISPATCH OR e.withdrawn OR NOT EXISTS (SELECT FROM progress_exercises newer
          WHERE newer.school_id = e.school_id AND newer.root_id = e.root_id AND newer.position > e.position AND newer.withdrawn))
)TIMETABLE_CHANGE_SCOPE, feature_audience AS (
    SELECT fm.id AS membership_id, 'voice_lesson'::text AS destination_kind,
           eligible.lesson_id AS destination_id, eligible.pupil_id
    FROM feature_sources f
    JOIN feature_members fm ON fm.school_id = f.school_id
    JOIN LATERAL (
        SELECT l.id AS lesson_id, v.pupil_id
        VOICE_ROOM_BASE VOICE_RECIPIENT_JOINS
        JOIN memberships hm ON (hm.school_id, hm.id) = (l.school_id, l.host_membership_id)
        WHERE (l.school_id, l.id) = (f.school_id, f.source_id)
          AND r.membership_id = fm.id AND m.account_id <> hm.account_id
          AND l.realtime AND l.media_live_at IS NOT NULL AND NOT (VOICE_CLOSED)
          AND (VOICE_INVITEE_CURRENT) AND (VOICE_RECIPIENT_CURRENT) AND (VOICE_HOST_CURRENT)
    ) eligible ON true
    WHERE f.feature_kind = 'voice_lesson' AND f.source_table = 'voice_lessons'
    UNION ALL
    SELECT m.id AS membership_id, 'conversation'::text AS destination_kind, c.id AS destination_id, NULL::uuid AS pupil_id
    FROM feature_sources f JOIN conversation_posts post ON post.school_id = f.school_id AND post.id = f.source_id
    JOIN conversations c ON c.school_id = post.school_id AND c.id = post.conversation_id
    JOIN memberships author ON author.school_id = c.school_id AND author.id = post.author_membership_id
    JOIN feature_members m ON m.school_id = c.school_id AND m.person_id <> author.person_id
    LEFT JOIN conversation_participation cp ON cp.school_id = c.school_id AND cp.conversation_id = c.id AND cp.membership_id = m.id
    WHERE f.feature_kind = 'conversation' AND post.hidden_at IS NULL AND c.state <> 'archived'
      AND (NOT FEATURE_DISPATCH OR (NOT coalesce(cp.muted, false)
          AND (c.kind <> 'notice_discussion' OR cp.push_opted_in)))
      AND NOT EXISTS (SELECT FROM conversation_member_windows w WHERE w.school_id = c.school_id
          AND w.conversation_id = c.id AND w.membership_id = m.id AND
          (w.ended_at IS NOT NULL OR w.history_from_pos > post.post_pos))
      AND EXISTS (
          WITH conv_ctx AS (
              SELECT m.school_id, m.school_day, m.role::text AS actor_role, m.person_id, m.id AS membership_id
          )
          CONVERSATION_SCOPE
          SELECT FROM live_eligible_conversations eligible WHERE eligible.conversation_id = c.id
      )
    UNION
    SELECT m.id, target.kind, target.destination_id, NULL::uuid
    FROM feature_threads f JOIN memberships actor ON actor.school_id = f.school_id AND actor.id = f.actor_id
    JOIN feature_members m ON m.school_id = f.school_id AND m.person_id <> actor.person_id
    CROSS JOIN LATERAL (
        WITH context AS (
            SELECT m.school_id, m.school_day, m.role::text AS actor_role, m.person_id, m.id AS membership_id
        )
        THREAD_SCOPE
        SELECT 'thread'::text AS kind, t.id AS destination_id
        FROM thread_membership t WHERE t.id = f.thread_id AND t.family_current AND t.participant
          AND (f.feature_kind <> 'assignment' OR m.id = f.assignee_id)
        UNION ALL
        SELECT 'handover', NULL::uuid FROM handover_scope t WHERE t.id = f.thread_id AND f.feature_kind = 'message'
    ) target
    UNION
    SELECT m.id, 'suggestions', NULL::uuid, NULL::uuid
    FROM feature_members m JOIN feature_sources f ON f.school_id = m.school_id
    JOIN suggestions s ON s.school_id = f.school_id AND s.id = f.source_id
    WHERE f.feature_kind = 'suggestion_submission' AND m.role = 'director' AND (NOT FEATURE_DISPATCH OR s.decided_version IS NULL)
    UNION
    -- 047: a supervisor still on the activity, in the role their row names; never the sender.
    SELECT m.id, 'activity', v.activity_id, NULL::uuid
    FROM feature_sources f
    JOIN activity_supervisors v ON v.school_id = f.school_id AND v.id = f.source_id AND v.removed_at IS NULL
    JOIN feature_members m ON m.school_id = v.school_id AND m.person_id = v.person_id AND (m.role = 'guardian') = (v.kind = 'guardian')
    WHERE f.feature_kind = 'activity' AND NOT EXISTS (SELECT FROM feature_intent i JOIN memberships actor
        ON actor.school_id = i.school_id AND actor.id = i.actor_id WHERE actor.person_id = m.person_id)
    UNION
    -- 047 (2026-12-30): guardian or supervisor replied to an activity; batched to direction.
    SELECT m.id, 'activity_office', a.id, NULL::uuid
    FROM feature_sources f
    JOIN activities a ON a.school_id = f.school_id AND a.id = f.source_id AND a.state <> 'discarded'
    JOIN feature_members m ON m.school_id = a.school_id AND m.role IN ('director', 'administrator')
    WHERE f.feature_kind = 'activity_reply' AND NOT EXISTS (SELECT FROM feature_intent i JOIN memberships actor
        ON actor.school_id = i.school_id AND actor.id = i.actor_id WHERE actor.person_id = m.person_id)
    UNION
    -- 006 (2026-12-30): tuition payment recorded; verified payer guardian memberships only, never other payers.
    SELECT m.id, 'statement', pay.id, NULL::uuid
    FROM feature_sources f
    JOIN payments pay ON pay.school_id = f.school_id AND pay.id = f.source_id AND pay.kind = 'payment'
    JOIN guardians g ON g.school_id = pay.school_id AND g.id = pay.payer_guardian_id
    JOIN feature_members m ON m.school_id = g.school_id AND m.person_id = g.person_id AND m.role = 'guardian'
    WHERE f.feature_kind = 'tuition_payment' AND NOT EXISTS (SELECT FROM feature_intent i JOIN memberships actor
        ON actor.school_id = i.school_id AND actor.id = i.actor_id WHERE actor.person_id = m.person_id)
    UNION
    SELECT m.id, 'suggestions', NULL::uuid, NULL::uuid
    FROM feature_members m JOIN feature_sources f ON f.school_id = m.school_id
    JOIN suggestions s ON s.school_id = f.school_id AND s.id = f.source_id
        AND s.author_person_id = m.person_id AND s.author_role = m.role
    WHERE f.feature_kind = 'suggestion_decision' AND (NOT FEATURE_DISPATCH OR (s.decided_version = f.source_version AND s.seen_version < f.source_version))
      AND CASE m.role
          WHEN 'guardian' THEN EXISTS (
              SELECT FROM guardians g JOIN guardian_links l ON l.school_id = g.school_id AND l.guardian_id = g.id
              WHERE g.school_id = m.school_id AND g.person_id = m.person_id AND l.verified_at IS NOT NULL
                AND daterange(l.starts_on, l.ends_on) @> m.school_day
          )
          WHEN 'teacher' THEN EXISTS (
              SELECT FROM staff st WHERE st.school_id = m.school_id AND st.person_id = m.person_id
                AND daterange(st.starts_on, st.ends_on) @> m.school_day
                AND (EXISTS (SELECT FROM teaching_assignments t WHERE t.school_id = st.school_id AND t.staff_id = st.id
                          AND daterange(t.starts_on, t.ends_on) @> m.school_day)
                     OR EXISTS (SELECT FROM cover_assignments ca JOIN sessions cs ON cs.school_id = ca.school_id AND cs.id = ca.session_id
                          WHERE ca.school_id = st.school_id AND ca.substitute_staff_id = st.id
                            AND ca.ended_at IS NULL AND cs.session_date = m.school_day))
          )
          ELSE m.role IN ('administrator', 'finance_officer')
      END
    UNION
    SELECT m.id, 'progress', p.student_id, p.student_id
    FROM progress_targets p JOIN memberships actor ON actor.school_id = p.school_id AND actor.id = p.actor_membership_id
    JOIN feature_members m ON m.school_id = p.school_id AND m.role = 'guardian' AND m.person_id <> actor.person_id
    WHERE EXISTS (
        SELECT FROM guardians g JOIN guardian_links l ON l.school_id = g.school_id AND l.guardian_id = g.id
        WHERE g.school_id = m.school_id AND g.person_id = m.person_id AND l.student_id = p.student_id
          AND l.verified_at IS NOT NULL AND daterange(l.starts_on, l.ends_on) @> m.school_day
    )
    UNION
    -- 064: the guardians of the pupils of a changed lesson's group on its date, one row for each child.
    SELECT m.id, 'family_week', e.student_id, e.student_id
    FROM feature_intent i
    JOIN lesson_told l ON l.intent_id = i.id
    JOIN group_enrolments e ON e.school_id = l.school_id AND e.group_id = l.group_id AND daterange(e.starts_on, e.ends_on) @> l.date
    JOIN students st ON st.school_id = e.school_id AND st.id = e.student_id AND st.status = 'enrolled'
    JOIN guardian_links g_l ON g_l.school_id = e.school_id AND g_l.student_id = e.student_id AND g_l.verified_at IS NOT NULL
      AND daterange(g_l.starts_on, g_l.ends_on) @> l.date
    JOIN guardians g ON g.school_id = g_l.school_id AND g.id = g_l.guardian_id
    JOIN feature_members m ON m.school_id = g.school_id AND m.person_id = g.person_id AND m.role = 'guardian'
    WHERE i.feature_kind = 'timetable_change' AND i.event <> 'session_changed_by_office'
      AND daterange(g_l.starts_on, g_l.ends_on) @> m.school_day
      AND NOT EXISTS (SELECT FROM memberships actor WHERE actor.school_id = l.school_id AND actor.id = l.created_by AND actor.person_id = m.person_id)
    UNION
    -- 064: the teachers who had or now have a changed lesson; never the person who changed it.
    SELECT m.id, 'teacher_week', NULL::uuid, NULL::uuid
    FROM feature_intent i
    JOIN lesson_told l ON l.intent_id = i.id
    CROSS JOIN LATERAL (
        SELECT l.teacher_id AS staff_id
        UNION SELECT l.old_teacher_id
        UNION SELECT ca.substitute_staff_id FROM cover_assignments ca
            WHERE ca.school_id = l.school_id AND ca.session_id = l.session_id AND ca.ended_at IS NULL
    ) t
    JOIN staff st ON st.school_id = l.school_id AND st.id = t.staff_id
    JOIN feature_members m ON m.school_id = st.school_id AND m.person_id = st.person_id AND m.role = 'teacher'
    WHERE i.feature_kind = 'timetable_change' AND i.event = 'session_changed_by_office'
      AND NOT EXISTS (SELECT FROM memberships actor WHERE actor.school_id = l.school_id AND actor.id = l.created_by AND actor.person_id = m.person_id)
)
