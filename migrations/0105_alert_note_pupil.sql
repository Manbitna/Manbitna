-- 050 FR-019: a staff push about a behaviour note names the pupil. The sender runs as `system`, which
-- reads no note, so this returns the pupil id of one note and nothing else.
CREATE FUNCTION app.behaviour_note_alert_pupil(p_note_id uuid) RETURNS uuid
    LANGUAGE sql STABLE SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
        SELECT n.student_id FROM public.behaviour_notes n
        WHERE (SELECT app.current_actor_kind()) = 'system'
          AND n.school_id = (SELECT app.current_school_id()) AND n.id = p_note_id
    $$;
REVOKE EXECUTE ON FUNCTION app.behaviour_note_alert_pupil(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.behaviour_note_alert_pupil(uuid) TO manbitna_app;
