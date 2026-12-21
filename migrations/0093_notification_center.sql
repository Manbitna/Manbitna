-- 041 FR-006–010. Delivery attempts and source work remain in their own tables.
CREATE TABLE notification_center_entries (
    id uuid PRIMARY KEY DEFAULT app.uuid_v7(),
    school_id uuid NOT NULL REFERENCES schools (id),
    recipient_membership_id uuid NOT NULL,
    event_kind text NOT NULL CHECK (event_kind IN (
        'presence_escalation', 'cover_work', 'behaviour_note', 'suggestion_submitted', 'extra_session'
    )),
    occurrence_id uuid NOT NULL,
    target_id uuid NOT NULL,
    occurred_at timestamptz NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, recipient_membership_id, id),
    UNIQUE (school_id, recipient_membership_id, event_kind, occurrence_id),
    FOREIGN KEY (school_id, recipient_membership_id) REFERENCES memberships (school_id, id)
);
CREATE INDEX notification_center_entries_recent ON notification_center_entries
    (school_id, recipient_membership_id, occurred_at DESC, id DESC);

CREATE TABLE notification_center_reads (
    school_id uuid NOT NULL REFERENCES schools (id),
    recipient_membership_id uuid NOT NULL,
    alert_id uuid NOT NULL,
    read_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (school_id, recipient_membership_id, alert_id),
    FOREIGN KEY (school_id, recipient_membership_id, alert_id)
        REFERENCES notification_center_entries (school_id, recipient_membership_id, id)
);
SELECT app.enable_tenant_rls('notification_center_entries');
SELECT app.enable_tenant_rls('notification_center_reads');
GRANT SELECT, INSERT ON notification_center_entries, notification_center_reads TO manbitna_app;

CREATE POLICY notification_center_own_entries ON notification_center_entries
    AS RESTRICTIVE FOR SELECT TO manbitna_app
    USING (recipient_membership_id = (SELECT app.current_membership_id()));
CREATE POLICY notification_center_own_reads ON notification_center_reads
    AS RESTRICTIVE FOR ALL TO manbitna_app
    USING (recipient_membership_id = (SELECT app.current_membership_id()))
    WITH CHECK (recipient_membership_id = (SELECT app.current_membership_id()));

-- Events already queued at cutover still deliver through 005 without backfilling the center.
ALTER TABLE attendance_outbox ADD COLUMN center_eligible boolean NOT NULL DEFAULT false;
ALTER TABLE attendance_outbox ALTER COLUMN center_eligible SET DEFAULT true;

-- Live source recheck for a staff Web Push attempt or an authenticated browser link.
-- The result carries no school data and defence in depth requires the caller's entered school.
CREATE FUNCTION app.staff_web_alert_allowed(p_alert uuid) RETURNS boolean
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
          ELSE false END
        FROM public.staff_alerts a
        JOIN public.schools school ON school.id = a.school_id AND school.status = 'active'
        CROSS JOIN LATERAL (SELECT (now() AT TIME ZONE school.timezone)::date AS local_date) day
        JOIN public.memberships m ON m.school_id = a.school_id AND m.id = a.membership_id AND m.status = 'active'
          AND daterange(m.starts_on, m.ends_on) @> day.local_date
        WHERE a.school_id = app.current_school_id() AND a.id = p_alert
          AND (app.current_actor_kind() = 'system' OR a.membership_id = app.current_membership_id())
    ), false)
$$;
REVOKE EXECUTE ON FUNCTION app.staff_web_alert_allowed(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.staff_web_alert_allowed(uuid) TO manbitna_app;
