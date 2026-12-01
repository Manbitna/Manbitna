-- 0020: sessions, the dated class meetings (feature 003 T013; data-model.md of 003 "Session";
-- research R1, R3, R4, R7). Forward-only. Conventions of 0015 apply.
--
-- `sessions` always means these class meetings. 001's sign-in table is auth_sessions.
--
-- Generation budget (research R4 and R14; stated here so it is not implicit). Rows: at most about 300
-- per 14-day window for the pilot school (about 150 sessions a week), at most about 1,200 for a
-- 100-group school, and 1,600-3,200 per 16-week term. Round trips: a queue message is 4 (BEGIN,
-- app.begin_job, one reconcile statement, COMMIT); a publish is about 9 plus one queue batch send,
-- and queues at most 8 messages for a 16-week term. The indexes below serve the window statement
-- (session_date), the teacher timetable (teacher_id, session_date) and the group views
-- (group_id, session_date).

CREATE TABLE sessions (
    id                   uuid PRIMARY KEY,
    school_id            uuid NOT NULL REFERENCES schools (id),
    -- Immutable (trigger): registers and charges stay attributable (SC-004).
    group_id             uuid NOT NULL,
    -- School-local date and times (research R1).
    session_date         date NOT NULL,
    start_time           time NOT NULL,
    end_time             time NOT NULL,
    -- The PLANNED teacher from the timetable. Cover (004) never overwrites it: readers that need who
    -- actually teaches use app.session_teacher_of_record.
    teacher_id           uuid,
    room_id              uuid,
    source               session_source NOT NULL,
    -- Set for `timetable` sessions: the idempotency key of reconcile with session_date.
    slot_key             uuid,
    -- The current slot version the session follows; used to read "the usual room".
    timetable_slot_id    uuid,
    status               session_status NOT NULL DEFAULT 'scheduled',
    -- Fields pinned by a published one-off change; reconcile leaves them alone.
    overridden           override_field[] NOT NULL DEFAULT '{}',
    cancel_reason        cancel_reason,
    -- The calendar exception behind a holiday or closure.
    cancel_exception_id  uuid,
    -- The reason given for an office cancellation.
    cancel_note          text,
    -- Set by app.lock_session(id, false) when feature 004 first creates a register row.
    locked_at            timestamptz,
    -- Set by app.lock_session(id, true) when the register is submitted; status becomes `taught`.
    taught_at            timestamptz,
    created_at           timestamptz NOT NULL DEFAULT now(),
    updated_at           timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, group_id) REFERENCES groups (school_id, id),
    FOREIGN KEY (school_id, teacher_id) REFERENCES staff (school_id, id),
    FOREIGN KEY (school_id, room_id) REFERENCES rooms (school_id, id),
    FOREIGN KEY (school_id, timetable_slot_id) REFERENCES timetable_slots (school_id, id),
    FOREIGN KEY (school_id, cancel_exception_id) REFERENCES calendar_exceptions (school_id, id),
    CONSTRAINT sessions_times CHECK (start_time < end_time),
    CONSTRAINT sessions_cancel_reason CHECK (status <> 'cancelled' OR cancel_reason IS NOT NULL),
    -- A timetable session has its slot key, a one-off has none.
    CONSTRAINT sessions_source_slot_key CHECK ((source = 'timetable') = (slot_key IS NOT NULL)),
    -- `taught` and its stamp go together, and only app.lock_session writes the stamps.
    CONSTRAINT sessions_taught CHECK ((status = 'taught') = (taught_at IS NOT NULL)),
    CONSTRAINT sessions_taught_is_locked CHECK (taught_at IS NULL OR locked_at IS NOT NULL),
    -- Double-booking of a group, a room or a teacher on one date (research R3). Deferred, so a
    -- reconcile that swaps two sessions' times in one statement is checked once, at commit.
    CONSTRAINT sessions_group_excl EXCLUDE USING gist (
        school_id WITH =, session_date WITH =, group_id WITH =, timerange(start_time, end_time) WITH &&)
        WHERE (status IN ('scheduled', 'changed', 'taught')) DEFERRABLE INITIALLY DEFERRED,
    CONSTRAINT sessions_room_excl EXCLUDE USING gist (
        school_id WITH =, session_date WITH =, room_id WITH =, timerange(start_time, end_time) WITH &&)
        WHERE (status IN ('scheduled', 'changed', 'taught') AND room_id IS NOT NULL) DEFERRABLE INITIALLY DEFERRED,
    CONSTRAINT sessions_teacher_excl EXCLUDE USING gist (
        school_id WITH =, session_date WITH =, teacher_id WITH =, timerange(start_time, end_time) WITH &&)
        WHERE (status IN ('scheduled', 'changed', 'taught') AND teacher_id IS NOT NULL) DEFERRABLE INITIALLY DEFERRED
);
-- The idempotency key of reconcile: one session per slot and date.
CREATE UNIQUE INDEX sessions_slot_date ON sessions (school_id, slot_key, session_date)
    WHERE slot_key IS NOT NULL;
CREATE INDEX sessions_date ON sessions (school_id, session_date);
CREATE INDEX sessions_teacher_date ON sessions (school_id, teacher_id, session_date);
CREATE INDEX sessions_group_date ON sessions (school_id, group_id, session_date);

SELECT app.enable_tenant_rls('sessions');
GRANT SELECT, INSERT ON sessions TO manbitna_app;
-- group_id, source and slot_key never change. locked_at and taught_at are written only by
-- app.lock_session (SECURITY DEFINER, 0022): the app role has no UPDATE on them, so locking has one
-- mechanism and a session cannot be made `taught` by any other path (sessions_taught).
GRANT UPDATE (session_date, start_time, end_time, teacher_id, room_id, timetable_slot_id, status,
              overridden, cancel_reason, cancel_exception_id, cancel_note, updated_at)
    ON sessions TO manbitna_app;

-- Past and used sessions are protected by the database (research R7), for every role:
--   * group_id never changes;
--   * once locked_at is set, group, date, times, room and teacher cannot change, and locked_at is
--     never cleared or moved;
--   * a taught session cannot change at all, except its updated_at: its status cannot leave `taught`
--     and no other field moves.
CREATE FUNCTION app.sessions_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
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
REVOKE EXECUTE ON FUNCTION app.sessions_guard() FROM PUBLIC;

CREATE TRIGGER sessions_guard BEFORE UPDATE ON sessions
    FOR EACH ROW EXECUTE FUNCTION app.sessions_guard();
