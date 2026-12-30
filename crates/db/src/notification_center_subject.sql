-- Who and what an entry `v` of `visible` is about (041 FR-006), for a page of entries already authorised:
-- a name, a second name, a date and a time. A suggestion has no row (FR-010), nor has a source that is gone.
LEFT JOIN LATERAL (
    SELECT coalesce(pe.name_ar, pe.name_latin) AS name, NULL::text AS other, NULL::date AS day, NULL::time AS starts
      FROM presence_requests r JOIN students st ON st.school_id = r.school_id AND st.id = r.student_id
      JOIN persons pe ON pe.school_id = st.school_id AND pe.id = st.person_id
     WHERE v.event_kind = 'presence_escalation' AND r.school_id = v.school_id AND r.id = v.target_id
    UNION ALL
    SELECT coalesce(pe.name_ar, pe.name_latin), NULL, NULL, NULL
      FROM behaviour_notes n JOIN students st ON st.school_id = n.school_id AND st.id = n.student_id
      JOIN persons pe ON pe.school_id = st.school_id AND pe.id = st.person_id
     WHERE v.event_kind = 'behaviour_note' AND n.school_id = v.school_id AND n.id = v.target_id
    UNION ALL
    SELECT coalesce(pe.name_ar, pe.name_latin), NULL, NULL, NULL
      FROM students st JOIN persons pe ON pe.school_id = st.school_id AND pe.id = st.person_id
     WHERE v.event_kind = 'pupil_absence' AND st.school_id = v.school_id AND st.id = v.target_id
    UNION ALL
    SELECT coalesce(pe.name_ar, pe.name_latin), NULL, (a.starts_at AT TIME ZONE sc.timezone)::date, NULL
      FROM teacher_absences a JOIN schools sc ON sc.id = a.school_id
      JOIN staff sf ON sf.school_id = a.school_id AND sf.id = a.staff_id
      JOIN persons pe ON pe.school_id = sf.school_id AND pe.id = sf.person_id
     WHERE v.event_kind = 'cover_work' AND a.school_id = v.school_id AND a.id = v.target_id
    UNION ALL
    SELECT g.label, NULL, se.session_date, se.start_time
      FROM sessions se JOIN groups g ON g.school_id = se.school_id AND g.id = se.group_id
     WHERE v.event_kind = 'cover_work' AND se.school_id = v.school_id AND se.id = v.cover_session_id
    UNION ALL
    SELECT g.label, coalesce(pe.name_ar, pe.name_latin), se.session_date, NULL
      FROM sessions se JOIN groups g ON g.school_id = se.school_id AND g.id = se.group_id
      LEFT JOIN app.session_teacher_of_record tr ON tr.school_id = se.school_id AND tr.session_id = se.id
      LEFT JOIN staff sf ON sf.school_id = se.school_id AND sf.id = tr.staff_id
      LEFT JOIN persons pe ON pe.school_id = sf.school_id AND pe.id = sf.person_id
     WHERE v.event_kind = 'extra_session' AND se.school_id = v.school_id AND se.id = v.target_id
    UNION ALL
    SELECT ac.name, NULL, NULL, NULL FROM activities ac
     WHERE v.event_kind = 'activity_reply' AND ac.school_id = v.school_id AND ac.id = v.target_id
    UNION ALL
    -- The address is for whoever manages the school (053); the function refuses anyone else, so it is asked last.
    SELECT CASE WHEN app.can_manage_school()
                THEN (SELECT oa.operator_email FROM app.school_operator_accesses() oa WHERE oa.access_id = o.id) END, NULL, NULL, NULL
      FROM operator_accesses o
     WHERE v.event_kind = 'operator_access' AND o.school_id = v.school_id AND o.id = v.target_id
) about ON true
