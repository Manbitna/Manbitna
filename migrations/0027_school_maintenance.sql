-- 0027: the school maintenance mark (feature 010 T005; research R4, data-model.md "Product migration
-- 0027"). Forward-only.
--
-- Why. The append-only and guard triggers of features 001 to 003 protect history from every role,
-- the owner included. Copying a whole school (the demo, feature 010) and deleting one (the demo's
-- expiry, and feature 008's deletion after the export window) meet those guards through no wrong:
-- a published timetable takes its slots in one go, and the records of a school leave together.
-- Disabling triggers needs DDL locks or a superuser, and soft deletes do not erase. So the guards
-- honour a mark, built like the request context of 0008:
--
--   * app.school_maintenance (xid, school_id): an owner-only UNLOGGED table keyed by the id of the
--     transaction that opened the window;
--   * app.begin_school_maintenance(school_id): the only writer. It is revoked from every role and is
--     called by other owner-level SECURITY DEFINER functions only (feature 010's copy and erase
--     functions, feature 008's deletion later);
--   * app.in_maintenance(school_id): true only inside the transaction that opened the window, for
--     that school. manbitna_app may call it, because the guard triggers run as the invoker; it
--     reveals nothing but the answer for the caller's own transaction, and the caller cannot write
--     the mark.
--
-- The guard trigger functions below are those of 0006, 0010, 0016, 0018, 0019, 0020, 0021 and 0024,
-- each with one new first statement and nothing else changed. Outside a window their behaviour is
-- exactly what it was. tests/access/tests/school_maintenance.rs reads pg_proc and fails when a
-- later migration replaces one of them (or adds another guard) without the line.

CREATE UNLOGGED TABLE app.school_maintenance (
    xid        xid8 NOT NULL,
    school_id  uuid NOT NULL,
    PRIMARY KEY (xid, school_id)
);
REVOKE ALL ON app.school_maintenance FROM PUBLIC;
REVOKE ALL ON app.school_maintenance FROM manbitna_app;
ALTER TABLE app.school_maintenance ENABLE ROW LEVEL SECURITY;

-- Opens a maintenance window for one school in the current transaction. Private: no role may call
-- it. It also sweeps the rows of finished transactions (any transaction that is no longer in
-- progress; rows another sweeper has locked are skipped), as app.set_request_context does, so the
-- table holds about one row per window in flight.
CREATE FUNCTION app.begin_school_maintenance(p_school_id uuid) RETURNS void
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, pg_temp
    AS $$
DECLARE
    v_xid xid8 := pg_current_xact_id();
BEGIN
    IF p_school_id IS NULL THEN
        RAISE EXCEPTION 'a maintenance window needs a school' USING ERRCODE = '22004';
    END IF;
    DELETE FROM app.school_maintenance
     WHERE (xid, school_id) IN (SELECT m.xid, m.school_id FROM app.school_maintenance m
                                 WHERE m.xid <> v_xid
                                   AND pg_xact_status(m.xid) IS DISTINCT FROM 'in progress'
                                 FOR UPDATE SKIP LOCKED);
    INSERT INTO app.school_maintenance (xid, school_id) VALUES (v_xid, p_school_id)
    ON CONFLICT DO NOTHING;
END
$$;
REVOKE EXECUTE ON FUNCTION app.begin_school_maintenance(uuid) FROM PUBLIC;
REVOKE EXECUTE ON FUNCTION app.begin_school_maintenance(uuid) FROM manbitna_app;

-- True inside the transaction that opened a window for this school. NULL school: false. PARALLEL
-- UNSAFE like the context readers (pg_current_xact_id_if_assigned is).
CREATE FUNCTION app.in_maintenance(p_school_id uuid) RETURNS boolean
    LANGUAGE sql STABLE PARALLEL UNSAFE SECURITY DEFINER
    SET search_path = pg_catalog, pg_temp
    AS $$
        SELECT p_school_id IS NOT NULL
           AND EXISTS (SELECT FROM app.school_maintenance m
                        WHERE m.xid = pg_current_xact_id_if_assigned() AND m.school_id = p_school_id)
    $$;
REVOKE EXECUTE ON FUNCTION app.in_maintenance(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.in_maintenance(uuid) TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- The guards, each with the bypass as its first statement
-- ---------------------------------------------------------------------------------------------

-- 0006: audit_events is append-only.
CREATE OR REPLACE FUNCTION app.reject_audit_change() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF TG_LEVEL = 'ROW' AND app.in_maintenance(OLD.school_id) THEN
        RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
    END IF;
    RAISE EXCEPTION 'audit_events is append-only: % is not allowed', TG_OP
        USING ERRCODE = '42501', HINT = 'Record a correction as a new event.';
END
$$;

-- 0010: the append-only pattern of student_status_changes.
CREATE OR REPLACE FUNCTION app.reject_append_only_change() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF TG_LEVEL = 'ROW' AND app.in_maintenance(OLD.school_id) THEN
        RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
    END IF;
    RAISE EXCEPTION '% is append-only: % is not allowed', TG_TABLE_NAME, TG_OP
        USING ERRCODE = '42501', HINT = 'Record a correction as a new row.';
END
$$;

-- 0016: a calendar exception that has left draft is frozen.
CREATE OR REPLACE FUNCTION app.calendar_exceptions_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF app.in_maintenance(OLD.school_id) THEN
        RETURN NEW;
    END IF;
    IF OLD.status <> 'draft' THEN
        IF NEW.kind IS DISTINCT FROM OLD.kind OR NEW.label IS DISTINCT FROM OLD.label
           OR NEW.starts_on IS DISTINCT FROM OLD.starts_on OR NEW.ends_on IS DISTINCT FROM OLD.ends_on
           OR NEW.programme_id IS DISTINCT FROM OLD.programme_id
           OR NEW.publication_id IS DISTINCT FROM OLD.publication_id THEN
            RAISE EXCEPTION 'a published or withdrawn calendar exception cannot be edited'
                USING ERRCODE = '23514', CONSTRAINT = 'calendar_exceptions_frozen';
        END IF;
    END IF;
    IF NEW.status IS DISTINCT FROM OLD.status
       AND NOT ((OLD.status = 'draft' AND NEW.status IN ('published', 'withdrawn'))
             OR (OLD.status = 'published' AND NEW.status = 'withdrawn')) THEN
        RAISE EXCEPTION 'a calendar exception cannot go from % to %', OLD.status, NEW.status
            USING ERRCODE = '23514', CONSTRAINT = 'calendar_exceptions_transition';
    END IF;
    RETURN NEW;
END
$$;

-- 0018: the programme and the term of a group never change; a disabled programme takes no new group.
CREATE OR REPLACE FUNCTION app.groups_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF app.in_maintenance(NEW.school_id) THEN
        RETURN NEW;
    END IF;
    IF TG_OP = 'INSERT' THEN
        IF NOT EXISTS (SELECT FROM public.programmes p
                        WHERE p.school_id = NEW.school_id AND p.id = NEW.programme_id AND p.enabled) THEN
            RAISE EXCEPTION 'a disabled programme takes no new groups'
                USING ERRCODE = '23514', CONSTRAINT = 'groups_programme_enabled';
        END IF;
    ELSIF NEW.programme_id IS DISTINCT FROM OLD.programme_id OR NEW.term_id IS DISTINCT FROM OLD.term_id THEN
        RAISE EXCEPTION 'the programme and the term of a group never change'
            USING ERRCODE = '23514', CONSTRAINT = 'groups_programme_term_immutable';
    END IF;
    RETURN NEW;
END
$$;

-- 0018: the staff stint must be active on the first day of an assignment.
CREATE OR REPLACE FUNCTION app.teaching_assignments_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF app.in_maintenance(NEW.school_id) THEN
        RETURN NEW;
    END IF;
    IF NOT EXISTS (SELECT FROM public.staff s
                    WHERE s.school_id = NEW.school_id AND s.id = NEW.staff_id
                      AND s.starts_on <= NEW.starts_on
                      AND (s.ends_on IS NULL OR NEW.starts_on < s.ends_on)) THEN
        RAISE EXCEPTION 'the staff member is not active on the first day of the assignment'
            USING ERRCODE = '23514', CONSTRAINT = 'teaching_assignments_staff_active';
    END IF;
    RETURN NEW;
END
$$;

-- 0019: the state machine and the freeze of a published timetable version.
CREATE OR REPLACE FUNCTION app.timetables_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF app.in_maintenance(OLD.school_id) THEN
        RETURN NEW;
    END IF;
    IF NEW.status IS DISTINCT FROM OLD.status
       AND NOT ((OLD.status = 'draft' AND NEW.status IN ('published', 'discarded'))
             OR (OLD.status = 'published' AND NEW.status IN ('superseded', 'withdrawn'))
             OR (OLD.status = 'superseded' AND NEW.status = 'published')) THEN
        RAISE EXCEPTION 'a timetable cannot go from % to %', OLD.status, NEW.status
            USING ERRCODE = '23514', CONSTRAINT = 'timetables_transition';
    END IF;
    IF OLD.status <> 'draft' THEN
        IF NEW.kind IS DISTINCT FROM OLD.kind OR NEW.label IS DISTINCT FROM OLD.label
           OR NEW.effective_from IS DISTINCT FROM OLD.effective_from
           OR NEW.based_on_id IS DISTINCT FROM OLD.based_on_id
           OR NEW.replaces_id IS DISTINCT FROM OLD.replaces_id
           OR NEW.published_by IS DISTINCT FROM OLD.published_by
           OR NEW.published_at IS DISTINCT FROM OLD.published_at
           OR (OLD.publication_id IS NOT NULL AND NEW.publication_id IS DISTINCT FROM OLD.publication_id) THEN
            RAISE EXCEPTION 'a published timetable cannot be edited'
                USING ERRCODE = '23514', CONSTRAINT = 'timetables_frozen';
        END IF;
        IF NEW.effective_to IS DISTINCT FROM OLD.effective_to
           AND NOT (OLD.kind = 'regular' AND OLD.status IN ('published', 'superseded')) THEN
            RAISE EXCEPTION 'the end of this timetable cannot change'
                USING ERRCODE = '23514', CONSTRAINT = 'timetables_frozen';
        END IF;
    END IF;
    RETURN NEW;
END
$$;

-- 0019: the slots of a timetable that is not a draft cannot change.
CREATE OR REPLACE FUNCTION app.timetable_slots_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
DECLARE
    v_school uuid := CASE WHEN TG_OP = 'DELETE' THEN OLD.school_id ELSE NEW.school_id END;
    v_timetable uuid := CASE WHEN TG_OP = 'DELETE' THEN OLD.timetable_id ELSE NEW.timetable_id END;
    v_status public.timetable_status;
BEGIN
    IF app.in_maintenance(v_school) THEN
        RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
    END IF;
    SELECT t.status INTO v_status FROM public.timetables t
     WHERE t.school_id = v_school AND t.id = v_timetable
       FOR SHARE;
    IF v_status IS DISTINCT FROM 'draft' THEN
        RAISE EXCEPTION 'the slots of a timetable that is not a draft cannot be changed'
            USING ERRCODE = '23514', CONSTRAINT = 'timetable_slots_draft_only';
    END IF;
    IF TG_OP = 'DELETE' THEN
        RETURN OLD;
    END IF;
    IF TG_OP = 'UPDATE' THEN
        IF NEW.timetable_id IS DISTINCT FROM OLD.timetable_id OR NEW.slot_key IS DISTINCT FROM OLD.slot_key THEN
            RAISE EXCEPTION 'a slot never moves to another timetable or changes its key'
                USING ERRCODE = '23514', CONSTRAINT = 'timetable_slots_identity';
        END IF;
        NEW.revision := OLD.revision + 1;
        NEW.updated_at := now();
    END IF;
    RETURN NEW;
END
$$;

-- 0020: past and used sessions are protected.
CREATE OR REPLACE FUNCTION app.sessions_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF app.in_maintenance(OLD.school_id) THEN
        RETURN NEW;
    END IF;
    IF NEW.group_id IS DISTINCT FROM OLD.group_id THEN
        RAISE EXCEPTION 'the group of a session never changes'
            USING ERRCODE = '23514', CONSTRAINT = 'sessions_group_immutable';
    END IF;
    IF OLD.status = 'taught' THEN
        IF NEW.status IS DISTINCT FROM OLD.status THEN
            RAISE EXCEPTION 'a taught session cannot change status'
                USING ERRCODE = '23514', CONSTRAINT = 'sessions_taught_frozen';
        END IF;
        IF (to_jsonb(NEW) - 'updated_at') IS DISTINCT FROM (to_jsonb(OLD) - 'updated_at') THEN
            RAISE EXCEPTION 'a taught session cannot be changed'
                USING ERRCODE = '23514', CONSTRAINT = 'sessions_taught_frozen';
        END IF;
    END IF;
    IF OLD.locked_at IS NOT NULL THEN
        IF NEW.session_date IS DISTINCT FROM OLD.session_date
           OR NEW.start_time IS DISTINCT FROM OLD.start_time OR NEW.end_time IS DISTINCT FROM OLD.end_time
           OR NEW.room_id IS DISTINCT FROM OLD.room_id OR NEW.teacher_id IS DISTINCT FROM OLD.teacher_id THEN
            RAISE EXCEPTION 'a locked session cannot change its date, times, room or teacher'
                USING ERRCODE = '23514', CONSTRAINT = 'sessions_locked';
        END IF;
        IF NEW.locked_at IS DISTINCT FROM OLD.locked_at THEN
            RAISE EXCEPTION 'a session cannot be unlocked'
                USING ERRCODE = '23514', CONSTRAINT = 'sessions_locked';
        END IF;
    END IF;
    IF OLD.taught_at IS NOT NULL AND NEW.taught_at IS DISTINCT FROM OLD.taught_at THEN
        RAISE EXCEPTION 'a taught session cannot change'
            USING ERRCODE = '23514', CONSTRAINT = 'sessions_taught_frozen';
    END IF;
    RETURN NEW;
END
$$;

-- 0021: a published or discarded session change is never edited.
CREATE OR REPLACE FUNCTION app.session_changes_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF app.in_maintenance(OLD.school_id) THEN
        RETURN NEW;
    END IF;
    IF OLD.status <> 'draft' THEN
        RAISE EXCEPTION 'a published or discarded session change cannot be edited'
            USING ERRCODE = '23514', CONSTRAINT = 'session_changes_frozen';
    END IF;
    RETURN NEW;
END
$$;

-- 0024: the start of a stint that has begun is never rewritten.
CREATE OR REPLACE FUNCTION app.staff_start_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
DECLARE
    v_today date;
BEGIN
    IF app.in_maintenance(OLD.school_id) THEN
        RETURN NEW;
    END IF;
    SELECT (now() AT TIME ZONE s.timezone)::date INTO v_today FROM public.schools s WHERE s.id = OLD.school_id;
    IF v_today IS NULL OR OLD.starts_on <= v_today OR NEW.starts_on < v_today THEN
        RAISE EXCEPTION 'the start of a stint that has begun is never rewritten, and a start is never in the past'
            USING ERRCODE = '23514', CONSTRAINT = 'staff_start_locked';
    END IF;
    RETURN NEW;
END
$$;
