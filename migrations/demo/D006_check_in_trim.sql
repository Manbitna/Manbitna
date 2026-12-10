-- D006: the visit-time trim of D004 also removes the self check-in scans (feature 020) of the sessions
-- it puts back to scheduled. Applied only by `migrate up --demo`. CREATE OR REPLACE keeps the grants
-- D004 revoked.

CREATE OR REPLACE FUNCTION app.demo_trim_copy(p_copy uuid, p_now timestamptz) RETURNS integer
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    SET timezone = 'UTC'
    AS $$
DECLARE
    v_registers uuid[];
    v_sessions uuid[];
BEGIN
    PERFORM app.begin_school_maintenance(p_copy);
    SELECT array_agg(r.id), array_agg(r.session_id) INTO v_registers, v_sessions
      FROM registers r
      JOIN sessions s ON s.school_id = r.school_id AND s.id = r.session_id
      JOIN schools sc ON sc.id = r.school_id
     WHERE r.school_id = p_copy
       AND (s.session_date + s.end_time) AT TIME ZONE sc.timezone >= p_now;
    IF v_registers IS NULL THEN
        RETURN 0;
    END IF;
    -- What hangs from the marks goes first: a correction of one, the office's call about one.
    DELETE FROM attendance_corrections WHERE school_id = p_copy AND register_id = ANY (v_registers);
    DELETE FROM family_contact_attempts
     WHERE school_id = p_copy
       AND attendance_mark_id IN (SELECT m.id FROM attendance_marks m
                                   WHERE m.school_id = p_copy AND m.register_id = ANY (v_registers));
    DELETE FROM attendance_marks WHERE school_id = p_copy AND register_id = ANY (v_registers);
    -- The scans of those sessions (feature 020): a session nobody has opened has none.
    DELETE FROM check_in_attempts WHERE school_id = p_copy AND session_id = ANY (v_sessions);
    DELETE FROM register_syncs WHERE school_id = p_copy AND session_id = ANY (v_sessions);
    DELETE FROM registers WHERE school_id = p_copy AND id = ANY (v_registers);
    UPDATE sessions
       SET status = 'scheduled', locked_at = NULL, taught_at = NULL
     WHERE school_id = p_copy AND id = ANY (v_sessions) AND status = 'taught';
    RETURN cardinality(v_registers);
END
$$;
