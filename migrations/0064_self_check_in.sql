-- 0064: QR self check-in (feature 020; data-model.md). School settings, the source of a mark, the
-- arrival event and the append-only log of scans.

-- Settings (020 FR-004, FR-007, FR-014). Self check-in still reaches only students with an account.
ALTER TABLE attendance_settings
    ADD COLUMN self_check_in boolean NOT NULL DEFAULT true,
    ADD COLUMN arrival_notifications boolean NOT NULL DEFAULT true,
    ADD COLUMN check_in_lead_minutes smallint NOT NULL DEFAULT 15
        CONSTRAINT attendance_settings_check_in_lead CHECK (check_in_lead_minutes BETWEEN 0 AND 60);
GRANT UPDATE (self_check_in, arrival_notifications, check_in_lead_minutes) ON attendance_settings TO manbitna_app;

-- Where a mark's value came from (research R5): a scan never beats the teacher.
CREATE TYPE mark_source AS ENUM ('teacher', 'check_in_phone', 'check_in_print');
ALTER TABLE attendance_marks ADD COLUMN source mark_source NOT NULL DEFAULT 'teacher';
GRANT UPDATE (source) ON attendance_marks TO manbitna_app;

CREATE FUNCTION app.attendance_marks_source_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF app.in_maintenance(NEW.school_id) THEN
        RETURN NEW;
    END IF;
    IF NEW.source IS DISTINCT FROM OLD.source
       AND NOT (OLD.source <> 'teacher' AND NEW.source = 'teacher') THEN
        RAISE EXCEPTION 'a mark''s source only moves from a check-in to the teacher'
            USING ERRCODE = '23514', CONSTRAINT = 'attendance_marks_source';
    END IF;
    RETURN NEW;
END
$$;
REVOKE EXECUTE ON FUNCTION app.attendance_marks_source_guard() FROM PUBLIC;
CREATE TRIGGER attendance_marks_source_guard BEFORE UPDATE OF source ON attendance_marks
    FOR EACH ROW EXECUTE FUNCTION app.attendance_marks_source_guard();

-- The arrival event (020 FR-014). Not used in this file: a value added here is usable once committed.
ALTER TYPE outbox_kind ADD VALUE 'attendance.arrived';

-- The log of scans, accepted or refused (020 FR-008; research R6). Kept 120 days.
CREATE TYPE check_in_code_kind AS ENUM ('phone', 'print');
CREATE TYPE check_in_outcome AS ENUM (
    'accepted', 'already_recorded', 'already_taken', 'not_on_roster', 'expired', 'invalid',
    'not_in_charge', 'closed', 'disabled');

CREATE TABLE check_in_attempts (
    id                     uuid PRIMARY KEY,
    school_id              uuid NOT NULL REFERENCES schools (id),
    scan_id                uuid NOT NULL,
    membership_id          uuid NOT NULL,
    student_id             uuid NOT NULL,
    session_id             uuid,
    register_id            uuid,
    code_kind              check_in_code_kind,
    code_step              bigint,
    teacher_membership_id  uuid,
    scanned_at             timestamptz NOT NULL,
    received_at            timestamptz NOT NULL DEFAULT now(),
    outcome                check_in_outcome NOT NULL,
    -- SHA-256 of the request: the same scan_id with another body is scan_id_reused.
    request_hash           bytea NOT NULL CONSTRAINT check_in_attempts_hash CHECK (octet_length(request_hash) = 32),
    UNIQUE (school_id, id),
    UNIQUE (school_id, scan_id),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, student_id) REFERENCES students (school_id, id),
    FOREIGN KEY (school_id, session_id) REFERENCES sessions (school_id, id),
    FOREIGN KEY (school_id, register_id) REFERENCES registers (school_id, id),
    FOREIGN KEY (school_id, teacher_membership_id) REFERENCES memberships (school_id, id),
    CONSTRAINT check_in_attempts_phone CHECK (
        (code_kind = 'phone') = (code_step IS NOT NULL)
        AND (code_kind = 'phone') = (teacher_membership_id IS NOT NULL)),
    CONSTRAINT check_in_attempts_accepted CHECK (
        outcome <> 'accepted' OR (session_id IS NOT NULL AND register_id IS NOT NULL AND code_kind IS NOT NULL))
);
CREATE INDEX check_in_attempts_register ON check_in_attempts (school_id, register_id) WHERE register_id IS NOT NULL;
CREATE INDEX check_in_attempts_received ON check_in_attempts (school_id, received_at);

SELECT app.enable_tenant_rls('check_in_attempts');
GRANT SELECT, INSERT ON check_in_attempts TO manbitna_app;
CREATE TRIGGER check_in_attempts_append_only BEFORE UPDATE ON check_in_attempts
    FOR EACH ROW EXECUTE FUNCTION app.reject_append_only_change();

-- The retention purge, run by the system job of one school (like app.purge_register_syncs).
CREATE FUNCTION app.purge_check_in_attempts() RETURNS integer
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_school uuid := app.current_school_id();
    v_count integer;
BEGIN
    IF v_school IS NULL OR coalesce(app.current_actor_kind(), '') <> 'system' THEN
        RAISE EXCEPTION 'check-ins are purged by the system job of one school' USING ERRCODE = '42501';
    END IF;
    WITH doomed AS (
        SELECT a.id FROM public.check_in_attempts a
         WHERE a.school_id = v_school AND a.received_at < now() - interval '120 days'
         ORDER BY a.received_at
         LIMIT 2000)
    DELETE FROM public.check_in_attempts a USING doomed d
     WHERE a.school_id = v_school AND a.id = d.id;
    GET DIAGNOSTICS v_count = ROW_COUNT;
    RETURN v_count;
END
$$;
REVOKE EXECUTE ON FUNCTION app.purge_check_in_attempts() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.purge_check_in_attempts() TO manbitna_app;

-- app.lock_session refuses students, so a scan that opens a register locks its session here: only for a
-- student enrolled in the session's group on its date. It also serialises the scans of one session with
-- the teacher's sync, which locks the same row.
CREATE FUNCTION app.lock_session_for_check_in(p_session_id uuid) RETURNS boolean
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_school uuid := app.current_school_id();
    v_session public.sessions;
BEGIN
    IF v_school IS NULL OR coalesce(app.current_actor_role(), '') <> 'student' THEN
        RAISE EXCEPTION 'no student context' USING ERRCODE = '42501';
    END IF;
    SELECT * INTO v_session FROM public.sessions s
     WHERE s.school_id = v_school AND s.id = p_session_id
       FOR UPDATE;
    IF NOT FOUND OR NOT EXISTS (
        SELECT FROM public.students st
          JOIN public.group_enrolments ge ON ge.school_id = st.school_id AND ge.student_id = st.id
         WHERE st.school_id = v_school AND st.person_id = app.current_person_id() AND st.status = 'enrolled'
           AND ge.group_id = v_session.group_id AND ge.starts_on <= v_session.session_date
           AND (ge.ends_on IS NULL OR v_session.session_date < ge.ends_on)) THEN
        RAISE EXCEPTION 'not a session of this student' USING ERRCODE = '42501';
    END IF;
    IF v_session.status NOT IN ('scheduled', 'changed') OR v_session.locked_at IS NOT NULL THEN
        RETURN false;
    END IF;
    UPDATE public.sessions s SET locked_at = now(), updated_at = now()
     WHERE s.school_id = v_school AND s.id = p_session_id;
    RETURN true;
END
$$;
REVOKE EXECUTE ON FUNCTION app.lock_session_for_check_in(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.lock_session_for_check_in(uuid) TO manbitna_app;
