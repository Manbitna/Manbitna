WITH recipient_entries AS MATERIALIZED (
    SELECT e.*, s.timezone, (now() AT TIME ZONE s.timezone)::date AS school_day
    FROM notification_center_entries e JOIN schools s ON s.id = e.school_id
    WHERE e.school_id = app.current_school_id()
      AND e.recipient_membership_id = app.current_membership_id()
      AND app.current_actor_role() IN ('director', 'administrator')
), authorized AS (
    SELECT e.*, CASE e.event_kind
        WHEN 'presence_escalation' THEN p.state = 'open'
          AND NOT EXISTS (SELECT FROM presence_request_events call
          WHERE call.school_id = e.school_id AND call.request_id = p.id AND call.kind = 'called')
          AND EXISTS (SELECT FROM presence_request_events event
          WHERE event.school_id = e.school_id AND event.id = e.occurrence_id
            AND event.level = p.escalation_level)
        WHEN 'behaviour_note' THEN NOT coalesce(note_state.withdrawn, false)
          AND ((note_kind.kind = 'incident' AND NOT coalesce(note_state.acknowledged, false))
            OR note_due.follow_up_on <= e.school_day)
        WHEN 'suggestion_submitted' THEN s.decided_version IS NULL
        WHEN 'operator_access' THEN oa.ended_at IS NULL
        WHEN 'cover_work' THEN a.status = 'reported' OR (a.status = 'confirmed' AND EXISTS (
            SELECT FROM sessions session
            JOIN app.session_teacher_of_record teacher
              ON teacher.school_id = session.school_id AND teacher.session_id = session.id
            WHERE session.school_id = e.school_id AND teacher.staff_id = a.staff_id
              AND session.status IN ('scheduled', 'changed')
              AND tstzrange(
                  (session.session_date + session.start_time) AT TIME ZONE e.timezone,
                  (session.session_date + session.end_time) AT TIME ZONE e.timezone
              ) && tstzrange(a.starts_at, a.ends_at)
              AND NOT EXISTS (SELECT FROM cover_decisions choice
                  WHERE choice.school_id = e.school_id AND choice.session_id = session.id
                    AND choice.absence_id = a.id AND choice.superseded_at IS NULL)))
        ELSE false
      END AS pending,
      d.session_id AS cover_session_id,
      r.alert_id IS NULL AS unread
    FROM recipient_entries e
    LEFT JOIN notification_center_reads r ON r.school_id = e.school_id
      AND r.recipient_membership_id = e.recipient_membership_id AND r.alert_id = e.id
    LEFT JOIN presence_requests p ON e.event_kind = 'presence_escalation' AND p.school_id = e.school_id AND p.id = e.target_id
    LEFT JOIN behaviour_notes n ON e.event_kind = 'behaviour_note' AND n.school_id = e.school_id AND n.id = e.target_id
      AND app.current_actor_role() = 'director'
    LEFT JOIN LATERAL (
        SELECT v.kind FROM behaviour_note_versions v
        WHERE v.school_id = e.school_id AND v.note_id = n.id ORDER BY v.version DESC LIMIT 1
    ) note_kind ON true
    LEFT JOIN LATERAL (
        SELECT bool_or(v.kind = 'withdrawn') AS withdrawn,
               bool_or(v.kind = 'direction_acknowledged') AS acknowledged
        FROM behaviour_note_events v WHERE v.school_id = e.school_id AND v.note_id = n.id
    ) note_state ON n.id IS NOT NULL
    LEFT JOIN LATERAL (
        SELECT v.follow_up_on FROM behaviour_note_events v WHERE v.school_id = e.school_id AND v.note_id = n.id
          AND v.kind IN ('follow_up_set', 'follow_up_done', 'follow_up_cleared') ORDER BY v.at DESC, v.id DESC LIMIT 1
    ) note_due ON true
    LEFT JOIN suggestions s ON e.event_kind = 'suggestion_submitted' AND s.school_id = e.school_id AND s.id = e.target_id
      AND app.current_actor_role() = 'director'
    LEFT JOIN activities ac ON e.event_kind = 'activity_reply' AND ac.school_id = e.school_id AND ac.id = e.target_id
    LEFT JOIN teacher_absences a ON e.event_kind = 'cover_work' AND a.school_id = e.school_id AND a.id = e.target_id
    LEFT JOIN cover_decisions d ON e.event_kind = 'cover_work' AND d.school_id = e.school_id AND d.id = e.target_id
    LEFT JOIN extra_sessions x ON e.event_kind = 'extra_session' AND x.school_id = e.school_id AND x.session_id = e.target_id
    LEFT JOIN operator_accesses oa ON e.event_kind = 'operator_access' AND oa.school_id = e.school_id AND oa.id = e.target_id
    LEFT JOIN students pupil ON e.event_kind = 'pupil_absence' AND pupil.school_id = e.school_id AND pupil.id = e.target_id
      AND pupil.status = 'enrolled'
    WHERE pupil.id IS NOT NULL OR oa.id IS NOT NULL OR p.id IS NOT NULL OR n.id IS NOT NULL OR s.id IS NOT NULL OR a.id IS NOT NULL
       OR d.id IS NOT NULL OR x.session_id IS NOT NULL OR ac.id IS NOT NULL
), visible AS (
    SELECT id, school_id, recipient_membership_id, event_kind, target_id, cover_session_id,
           occurred_at, unread, coalesce(pending, false) AS pending
    FROM authorized WHERE pending OR occurred_at >= now() - interval '30 days'
)
