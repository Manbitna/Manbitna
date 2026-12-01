-- 0022: the functions and the view of feature 003 other than app.desired_sessions (T015;
-- data-model.md of 003 "Functions and triggers"). Forward-only.
--
-- app.desired_sessions (the one rule of what sessions should exist) comes with the timetable story.
-- The two guard triggers (app.sessions_guard, app.timetable_slots_guard) are with their tables
-- (0020, 0019).
--
-- Every function here is revoked from PUBLIC and granted to manbitna_app by name, and each one that
-- is granted is in access_tests::APP_CALLABLE_FUNCTIONS (AGENTS.md). The school is always the one
-- of the request context (app.current_school_id()), never a parameter.

-- ---------------------------------------------------------------------------------------------
-- app.lock_session: the only locking mechanism (research R7)
-- ---------------------------------------------------------------------------------------------

-- Called by feature 004: with `false` when a register row is first created (a first sync, or the
-- office starting a register), with `true` when the register is submitted, which also sets
-- taught_at and the status `taught`. Neither call can be undone and there is no nightly job that
-- marks sessions taught. Returns whether anything changed: locking a locked session, or locking a
-- taught one, is a no-op and returns false.
--
-- SECURITY DEFINER, because manbitna_app has no UPDATE on locked_at and taught_at (0020): this
-- function is the only way to write them. It acts on the school of the request context only, and
-- not for a student or a guardian. Only a scheduled or changed session can be locked.
CREATE FUNCTION app.lock_session(p_session_id uuid, p_taught boolean) RETURNS boolean
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_school uuid := app.current_school_id();
    v_session public.sessions;
BEGIN
    IF v_school IS NULL OR app.current_actor_role() IN ('student', 'guardian') THEN
        RAISE EXCEPTION 'no request context that may lock a session' USING ERRCODE = '42501';
    END IF;
    SELECT * INTO v_session FROM public.sessions s
     WHERE s.school_id = v_school AND s.id = p_session_id
       FOR UPDATE;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'no such session' USING ERRCODE = 'P0002';
    END IF;
    IF v_session.status = 'taught' OR (NOT p_taught AND v_session.locked_at IS NOT NULL) THEN
        RETURN false;
    END IF;
    IF v_session.status NOT IN ('scheduled', 'changed') THEN
        RAISE EXCEPTION 'a % session cannot be locked', v_session.status
            USING ERRCODE = '55000', CONSTRAINT = 'sessions_locked';
    END IF;
    UPDATE public.sessions s
       SET locked_at = coalesce(s.locked_at, now()),
           taught_at = CASE WHEN p_taught THEN now() ELSE s.taught_at END,
           status = CASE WHEN p_taught THEN 'taught'::public.session_status ELSE s.status END,
           updated_at = now()
     WHERE s.school_id = v_school AND s.id = p_session_id;
    RETURN true;
END
$$;
REVOKE EXECUTE ON FUNCTION app.lock_session(uuid, boolean) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.lock_session(uuid, boolean) TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- app.session_teacher_of_record: who actually teaches a session
-- ---------------------------------------------------------------------------------------------

-- One row per session. In 003 the teacher of record is the planned teacher and the source is
-- `regular`. Feature 004's migration replaces the view (CREATE OR REPLACE, the same columns) to
-- prefer the active cover substitute, with source `cover`. The teacher timetable, "needs a teacher"
-- and the session views read this view, so cover appears with no change to them. SECURITY INVOKER:
-- the row-level security of sessions applies to the reader.
CREATE VIEW app.session_teacher_of_record WITH (security_invoker = true) AS
SELECT s.school_id,
       s.id AS session_id,
       s.teacher_id AS staff_id,
       'regular'::text AS source
  FROM public.sessions s;
GRANT SELECT ON app.session_teacher_of_record TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- app.next_teaching_day
-- ---------------------------------------------------------------------------------------------

-- The first date after p_after that is a school teaching day: not in schools.weekend_days and not
-- covered by a published calendar exception for all programmes. Feature 004 uses it for the
-- correction window. Looks at most 400 days ahead and returns NULL beyond that (a school closed
-- for more than a year has no next day).
CREATE FUNCTION app.next_teaching_day(p_after date) RETURNS date
    LANGUAGE sql STABLE
    AS $$
        SELECT p_after + g.i
          FROM public.schools s
         CROSS JOIN generate_series(1, 400) AS g (i)
         WHERE s.id = (SELECT app.current_school_id())
           AND NOT (extract(isodow FROM p_after + g.i)::smallint = ANY (s.weekend_days))
           AND NOT EXISTS (
                SELECT FROM public.calendar_exceptions e
                 WHERE e.school_id = s.id
                   AND e.status = 'published'
                   AND e.programme_id IS NULL
                   AND e.starts_on <= p_after + g.i
                   AND p_after + g.i < e.ends_on)
         ORDER BY g.i
         LIMIT 1
    $$;
REVOKE EXECUTE ON FUNCTION app.next_teaching_day(date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.next_teaching_day(date) TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- app.end_staff
-- ---------------------------------------------------------------------------------------------

-- Ends a staff stint from p_ends_on (exclusive) and the person's open teaching assignments on the
-- same date, in one statement-pair of the caller's transaction. An assignment that has not started
-- by then is ended at its own start (an empty period kept for history). A stint can be ended
-- earlier than planned but not later: the new end must not pass the current one. Returns the number
-- of assignments ended. The sessions on or after p_ends_on keep their teacher and are reported as
-- `teacher_ended`; they are not rewritten. The effective-date rule (not before today) is the
-- caller's, and so is the audit entry. SECURITY INVOKER: RLS and the column grants apply.
CREATE FUNCTION app.end_staff(p_staff_id uuid, p_ends_on date, p_reason text) RETURNS integer
    LANGUAGE plpgsql
    AS $$
DECLARE
    v_school uuid := (SELECT app.current_school_id());
    v_count integer;
BEGIN
    UPDATE public.staff s
       SET ends_on = p_ends_on, ended_reason = p_reason
     WHERE s.school_id = v_school AND s.id = p_staff_id
       AND (s.ends_on IS NULL OR p_ends_on <= s.ends_on);
    IF NOT FOUND THEN
        IF EXISTS (SELECT FROM public.staff s WHERE s.school_id = v_school AND s.id = p_staff_id) THEN
            RAISE EXCEPTION 'a stint cannot be ended later than its current end'
                USING ERRCODE = '23514', CONSTRAINT = 'staff_range';
        END IF;
        RAISE EXCEPTION 'no such staff member' USING ERRCODE = 'P0002';
    END IF;
    UPDATE public.teaching_assignments a
       SET ends_on = greatest(a.starts_on, p_ends_on), ended_reason = p_reason
     WHERE a.school_id = v_school AND a.staff_id = p_staff_id
       AND (a.ends_on IS NULL OR a.ends_on > p_ends_on);
    GET DIAGNOSTICS v_count = ROW_COUNT;
    RETURN v_count;
END
$$;
REVOKE EXECUTE ON FUNCTION app.end_staff(uuid, date, text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.end_staff(uuid, date, text) TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- app.student_ids_in_reach: replaces 002's stub with teaching-assignment reach
-- ---------------------------------------------------------------------------------------------

-- The students a teacher membership may see on p_on: the students on the roster on that date, whose
-- 002 status is `enrolled`, of the groups the membership's staff stint is assigned to on that date.
-- Every range is half-open and read against p_on, never against now(), so an ended assignment or an
-- ended stint removes reach at once (constitution III). The membership must be an active teacher
-- membership of the caller's school. Feature 004 extends this with cover reach for the covered
-- session only. Same signature as the stub; SECURITY INVOKER, so RLS applies to every table read.
CREATE OR REPLACE FUNCTION app.student_ids_in_reach(p_membership_id uuid, p_on date) RETURNS SETOF uuid
    LANGUAGE sql STABLE
    AS $$
        SELECT DISTINCT e.student_id
          FROM public.memberships m
          JOIN public.staff st ON st.school_id = m.school_id AND st.person_id = m.person_id
               AND st.starts_on <= p_on AND (st.ends_on IS NULL OR p_on < st.ends_on)
          JOIN public.teaching_assignments a ON a.school_id = st.school_id AND a.staff_id = st.id
               AND a.starts_on <= p_on AND (a.ends_on IS NULL OR p_on < a.ends_on)
          JOIN public.group_enrolments e ON e.school_id = a.school_id AND e.group_id = a.group_id
               AND e.starts_on <= p_on AND (e.ends_on IS NULL OR p_on < e.ends_on)
          JOIN public.students s ON s.school_id = e.school_id AND s.id = e.student_id
               AND s.status = 'enrolled'
         WHERE m.school_id = (SELECT app.current_school_id())
           AND m.id = p_membership_id
           AND m.role = 'teacher'
           AND m.status = 'active'
           AND m.starts_on <= p_on
           AND (m.ends_on IS NULL OR p_on < m.ends_on)
    $$;
REVOKE EXECUTE ON FUNCTION app.student_ids_in_reach(uuid, date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.student_ids_in_reach(uuid, date) TO manbitna_app;
