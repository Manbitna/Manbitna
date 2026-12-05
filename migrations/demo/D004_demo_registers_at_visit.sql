-- D004: a copy holds only the registers of sessions that have ended (feature 012 FR-043; research R16).
-- Applied only by `migrate up --demo`, like D001 to D003.
--
-- The template stores a submitted register for every group-day of its anchor week, so that whatever the
-- hour of the visit, the home blocks that count today's marks have something to show. A visitor who comes
-- on Monday at 09:30 must not find the register of Monday's 13:30 session already taken, though: the copy
-- keeps a register only when its session ended before the copy was made, and leaves the later ones with
-- no register and no marks, their sessions scheduled and open, as an ordinary school's are.
--
-- How, without rewriting the copy function of D001: it is renamed `app.demo_copy_template` and keeps its
-- body, and a new `app.demo_make_copy` calls it and then trims the copy. The trim runs in the copy's
-- maintenance window (the guards of registers, marks and sessions honour it, as the erase function relies
-- on): it deletes the marks (with the corrections and the calls to a family that hang from them), the sync
-- receipts and the registers of the sessions that end at or after the moment, and puts each of those sessions back as the product leaves a session nobody has opened
-- (`scheduled`, not locked, not taught). Only registers of the copy are touched, never the template's.
--
-- `app.demo_make_copy_at` takes the moment explicitly, for the tests; `app.demo_make_copy` is the same at
-- `now()`. The sessions' end is read in the school's own time zone.
--
-- All of them are SECURITY DEFINER with an explicit search_path and none is granted to anyone: the
-- application reaches them only through app.demo_new_copy and app.demo_start_over (D001).

ALTER FUNCTION app.demo_make_copy(bytea, date) RENAME TO demo_copy_template;

-- Removes from the copy the registers of the sessions that end at or after p_now, and returns how many.
CREATE FUNCTION app.demo_trim_copy(p_copy uuid, p_now timestamptz) RETURNS integer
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
    DELETE FROM register_syncs WHERE school_id = p_copy AND session_id = ANY (v_sessions);
    DELETE FROM registers WHERE school_id = p_copy AND id = ANY (v_registers);
    UPDATE sessions
       SET status = 'scheduled', locked_at = NULL, taught_at = NULL
     WHERE school_id = p_copy AND id = ANY (v_sessions) AND status = 'taught';
    RETURN cardinality(v_registers);
END
$$;

-- A copy as it would be made at p_now: the template moved to p_today's week, then trimmed. Private.
CREATE FUNCTION app.demo_make_copy_at(p_visit_hash bytea, p_today date, p_now timestamptz) RETURNS uuid
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    SET timezone = 'UTC'
    AS $$
DECLARE
    v_copy uuid;
BEGIN
    v_copy := app.demo_copy_template(p_visit_hash, p_today);
    PERFORM app.demo_trim_copy(v_copy, p_now);
    RETURN v_copy;
END
$$;

-- The copy of D001's contract (the entrance and start over call it), made now. Private.
CREATE FUNCTION app.demo_make_copy(p_visit_hash bytea, p_today date) RETURNS uuid
    LANGUAGE sql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    SET timezone = 'UTC'
    AS $$
        SELECT app.demo_make_copy_at(p_visit_hash, p_today, now())
    $$;

REVOKE EXECUTE ON FUNCTION app.demo_trim_copy(uuid, timestamptz) FROM PUBLIC;
REVOKE EXECUTE ON FUNCTION app.demo_make_copy_at(bytea, date, timestamptz) FROM PUBLIC;
REVOKE EXECUTE ON FUNCTION app.demo_make_copy(bytea, date) FROM PUBLIC;
REVOKE EXECUTE ON FUNCTION app.demo_trim_copy(uuid, timestamptz) FROM manbitna_app;
REVOKE EXECUTE ON FUNCTION app.demo_make_copy_at(bytea, date, timestamptz) FROM manbitna_app;
REVOKE EXECUTE ON FUNCTION app.demo_make_copy(bytea, date) FROM manbitna_app;
