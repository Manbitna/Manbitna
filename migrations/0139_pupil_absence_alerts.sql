-- 0139: what the direction is told of a family's report (059 FR-011): the staff push of 037 and the entry of 041.
-- Both point to the pupil; neither holds the days or the reason.

ALTER TABLE staff_alerts DROP CONSTRAINT staff_alerts_event_check;
ALTER TABLE staff_alerts ADD CONSTRAINT staff_alerts_event_check CHECK (event IN ('urgent_request_escalated',
    'note_to_direction', 'note_answered_to_author', 'extra_session_by_teacher', 'extra_session_for_teacher',
    'session_cancelled_by_teacher', 'session_changed_by_office',
    'pupil_absence_reported', 'pupil_absence_changed', 'pupil_absence_cancelled'));
ALTER TABLE staff_alerts DROP CONSTRAINT staff_alerts_category_check;
ALTER TABLE staff_alerts ADD CONSTRAINT staff_alerts_category_check CHECK (category IN
    ('urgent_presence_requests', 'teacher_notes', 'extra_sessions', 'cover_action', 'attendance'));

ALTER TABLE notification_center_entries DROP CONSTRAINT notification_center_entries_event_kind_check;
ALTER TABLE notification_center_entries ADD CONSTRAINT notification_center_entries_event_kind_check CHECK (event_kind IN (
    'presence_escalation', 'cover_work', 'behaviour_note', 'suggestion_submitted', 'extra_session', 'activity_reply',
    'operator_access', 'pupil_absence'
));

-- 0093's function with the three events of 059.
CREATE OR REPLACE FUNCTION app.staff_web_alert_allowed(p_alert uuid) RETURNS boolean
LANGUAGE sql STABLE SECURITY DEFINER
SET search_path = pg_catalog, public, pg_temp AS $$
    SELECT coalesce((
        SELECT CASE a.event
          WHEN 'urgent_request_escalated' THEN m.role IN ('director', 'administrator') AND EXISTS (
            SELECT FROM public.presence_requests p
            JOIN public.presence_request_events e ON e.school_id = p.school_id AND e.request_id = p.id
              AND e.kind = 'escalated' AND e.level = p.escalation_level
            WHERE p.school_id = a.school_id AND p.id = a.target_id AND p.state = 'open'
              AND e.data->>'target' = m.id::text
              AND NOT EXISTS (SELECT FROM public.presence_request_events c WHERE c.school_id = p.school_id
                  AND c.request_id = p.id AND c.kind = 'called')
          )
          WHEN 'note_to_direction' THEN m.role = 'director' AND EXISTS (
            SELECT FROM public.behaviour_notes n WHERE n.school_id = a.school_id AND n.id = a.target_id
              AND n.audience IN ('direction', 'both')
              AND NOT EXISTS (SELECT FROM public.behaviour_note_events e WHERE e.school_id = n.school_id
                  AND e.note_id = n.id AND e.kind = 'withdrawn')
          )
          WHEN 'note_answered_to_author' THEN m.role = 'teacher' AND EXISTS (
            SELECT FROM public.behaviour_notes n
            JOIN public.group_enrolments enrol ON enrol.school_id = n.school_id AND enrol.student_id = n.student_id
              AND daterange(enrol.starts_on, enrol.ends_on) @> day.local_date
            JOIN public.staff st ON st.school_id = n.school_id AND st.person_id = m.person_id
              AND daterange(st.starts_on, st.ends_on) @> day.local_date
            WHERE n.school_id = a.school_id AND n.id = a.target_id AND n.author_membership_id = m.id
              AND (EXISTS (SELECT FROM public.teaching_assignments t WHERE t.school_id = n.school_id
                    AND t.group_id = enrol.group_id AND t.staff_id = st.id
                    AND daterange(t.starts_on, t.ends_on) @> day.local_date)
                OR EXISTS (SELECT FROM public.cover_assignments c JOIN public.sessions s
                    ON s.school_id = c.school_id AND s.id = c.session_id
                    WHERE c.school_id = n.school_id AND c.substitute_staff_id = st.id AND c.ended_at IS NULL
                      AND s.group_id = enrol.group_id AND s.session_date = day.local_date))
          )
          WHEN 'extra_session_by_teacher' THEN m.role IN ('director', 'administrator') AND EXISTS (
            SELECT FROM public.extra_sessions x WHERE x.school_id = a.school_id AND x.session_id = a.target_id
          )
          WHEN 'extra_session_for_teacher' THEN m.role = 'teacher' AND EXISTS (
            SELECT FROM public.extra_sessions x
            JOIN public.sessions s ON s.school_id = x.school_id AND s.id = x.session_id
            JOIN public.teaching_assignments t ON t.school_id = s.school_id AND t.group_id = s.group_id
              AND daterange(t.starts_on, t.ends_on) @> s.session_date
            JOIN public.staff st ON st.school_id = t.school_id AND st.id = t.staff_id AND st.person_id = m.person_id
            WHERE x.school_id = a.school_id AND x.session_id = a.target_id
          )
          -- 059: the pupil is still the school's.
          WHEN 'pupil_absence_reported' THEN m.role IN ('director', 'administrator') AND enrolled.yes
          WHEN 'pupil_absence_changed' THEN m.role IN ('director', 'administrator') AND enrolled.yes
          WHEN 'pupil_absence_cancelled' THEN m.role IN ('director', 'administrator') AND enrolled.yes
          ELSE false END
        FROM public.staff_alerts a
        JOIN public.schools school ON school.id = a.school_id AND school.status = 'active'
        CROSS JOIN LATERAL (SELECT (now() AT TIME ZONE school.timezone)::date AS local_date) day
        JOIN public.memberships m ON m.school_id = a.school_id AND m.id = a.membership_id AND m.status = 'active'
          AND daterange(m.starts_on, m.ends_on) @> day.local_date
        CROSS JOIN LATERAL (SELECT EXISTS (SELECT FROM public.students s WHERE s.school_id = a.school_id
            AND s.id = a.target_id AND s.status = 'enrolled') AS yes) enrolled
        WHERE a.school_id = app.current_school_id() AND a.id = p_alert
          AND (app.current_actor_kind() = 'system' OR a.membership_id = app.current_membership_id())
    ), false)
$$;
