-- 0150: easy timetable changes, the ground (064; data-model.md; research R1, R2, R4, R5). Forward-only.
--
-- A weekly change closes a slot row of the published timetable on a date and adds a row with the same
-- slot_key from that date. A session is identified by the date the timetable planned (slot_date), so it
-- can move to another day. Each confirmed change is one row of timetable_changes.

-- ---------------------------------------------------------------------------------------------
-- The record of a change (first: the slots and the dated changes point to it)
-- ---------------------------------------------------------------------------------------------

CREATE TABLE timetable_changes (
    id               uuid PRIMARY KEY,
    school_id        uuid NOT NULL REFERENCES schools (id),
    -- A repeated confirmation returns the first result.
    client_id        uuid NOT NULL,
    action           timetable_change_action NOT NULL,
    scope            timetable_change_scope NOT NULL,
    effective_from   date NOT NULL,
    timetable_id     uuid,
    publication_id   uuid,
    undoes_id        uuid,
    -- Single changes a weekly one replaced: session id and values before.
    replaced         jsonb NOT NULL DEFAULT '[]' CHECK (jsonb_typeof(replaced) = 'array'),
    assignment_id    uuid,
    -- The 038 and 039 records of a once cancel or add. No foreign keys: they would close a cycle through
    -- sessions and slots back to this table, which the demo copy (010) cannot order.
    cancellation_id  uuid,
    extra_session_id uuid,
    notify_families  boolean NOT NULL,
    notices_at       timestamptz NOT NULL,
    created_by       uuid NOT NULL,
    created_role     role NOT NULL,
    channel          text NOT NULL CHECK (channel IN ('web', 'android', 'iphone', 'mcp')),
    created_at       timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    UNIQUE (school_id, client_id),
    -- A change is undone once.
    UNIQUE (school_id, undoes_id),
    CONSTRAINT timetable_changes_undo CHECK ((action = 'undo') = (undoes_id IS NOT NULL)),
    FOREIGN KEY (school_id, timetable_id) REFERENCES timetables (school_id, id),
    FOREIGN KEY (school_id, publication_id) REFERENCES timetable_publications (school_id, id),
    FOREIGN KEY (school_id, undoes_id) REFERENCES timetable_changes (school_id, id),
    FOREIGN KEY (school_id, assignment_id) REFERENCES teaching_assignments (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id)
);
CREATE INDEX timetable_changes_recent ON timetable_changes (school_id, created_at DESC);

SELECT app.enable_tenant_rls('timetable_changes');
GRANT SELECT, INSERT ON timetable_changes TO manbitna_app;
CREATE TRIGGER timetable_changes_append_only BEFORE UPDATE OR DELETE ON timetable_changes
    FOR EACH ROW EXECUTE FUNCTION app.reject_append_only_change();
CREATE TRIGGER timetable_changes_no_truncate BEFORE TRUNCATE ON timetable_changes
    FOR EACH STATEMENT EXECUTE FUNCTION app.reject_append_only_change();

-- ---------------------------------------------------------------------------------------------
-- Slots: validity dates
-- ---------------------------------------------------------------------------------------------

ALTER TABLE timetable_slots
    ADD COLUMN valid_from date,
    ADD COLUMN valid_to date,
    ADD COLUMN change_id uuid,
    ADD COLUMN closed_by_change_id uuid,
    ADD FOREIGN KEY (school_id, change_id) REFERENCES timetable_changes (school_id, id),
    ADD FOREIGN KEY (school_id, closed_by_change_id) REFERENCES timetable_changes (school_id, id),
    -- valid_to = valid_from means the row never held (an undone change).
    ADD CONSTRAINT timetable_slots_validity CHECK (valid_from IS NULL OR valid_to IS NULL OR valid_to >= valid_from),
    ADD CONSTRAINT timetable_slots_added_by CHECK ((change_id IS NULL) = (valid_from IS NULL)),
    ADD CONSTRAINT timetable_slots_closed_by CHECK ((closed_by_change_id IS NULL) = (valid_to IS NULL)),
    DROP CONSTRAINT slots_group_excl,
    DROP CONSTRAINT slots_room_excl,
    DROP CONSTRAINT slots_teacher_excl;
-- Deferrable, so one statement can move every lesson of a prepared timetable past its neighbours.
ALTER TABLE timetable_slots
    ADD CONSTRAINT slots_group_excl EXCLUDE USING gist (
        timetable_id WITH =, weekday WITH =, group_id WITH =, timerange(start_time, end_time) WITH &&,
        daterange(valid_from, valid_to) WITH &&)
        WHERE (removed_at IS NULL) DEFERRABLE INITIALLY IMMEDIATE,
    ADD CONSTRAINT slots_room_excl EXCLUDE USING gist (
        timetable_id WITH =, weekday WITH =, room_id WITH =, timerange(start_time, end_time) WITH &&,
        daterange(valid_from, valid_to) WITH &&)
        WHERE (removed_at IS NULL AND room_id IS NOT NULL) DEFERRABLE INITIALLY IMMEDIATE,
    ADD CONSTRAINT slots_teacher_excl EXCLUDE USING gist (
        timetable_id WITH =, weekday WITH =, teacher_id WITH =, timerange(start_time, end_time) WITH &&,
        daterange(valid_from, valid_to) WITH &&)
        WHERE (removed_at IS NULL AND teacher_id IS NOT NULL) DEFERRABLE INITIALLY IMMEDIATE;
DROP INDEX timetable_slots_slot_key;
ALTER TABLE timetable_slots
    ADD CONSTRAINT timetable_slots_slot_key EXCLUDE USING gist (
        school_id WITH =, timetable_id WITH =, slot_key WITH =, daterange(valid_from, valid_to) WITH &&)
        WHERE (removed_at IS NULL) DEFERRABLE INITIALLY IMMEDIATE;
GRANT UPDATE (valid_to, closed_by_change_id) ON timetable_slots TO manbitna_app;

-- A draft is edited as before. In a published or superseded timetable the only writes are a row added by a
-- change from today or later, and an earlier end set by a change, not before today.
CREATE OR REPLACE FUNCTION app.timetable_slots_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
DECLARE
    v_school uuid := CASE WHEN TG_OP = 'DELETE' THEN OLD.school_id ELSE NEW.school_id END;
    v_timetable uuid := CASE WHEN TG_OP = 'DELETE' THEN OLD.timetable_id ELSE NEW.timetable_id END;
    v_status public.timetable_status;
    v_today date;
    v_allowed boolean := false;
BEGIN
    IF app.in_maintenance(v_school) THEN
        RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
    END IF;
    SELECT t.status, (now() AT TIME ZONE s.timezone)::date INTO v_status, v_today
      FROM public.timetables t JOIN public.schools s ON s.id = t.school_id
     WHERE t.school_id = v_school AND t.id = v_timetable
       FOR SHARE OF t;
    IF v_status IS DISTINCT FROM 'draft' THEN
        IF v_status IN ('published', 'superseded') AND TG_OP = 'INSERT' THEN
            v_allowed := NEW.change_id IS NOT NULL AND NEW.valid_from >= v_today AND NEW.removed_at IS NULL;
        ELSIF v_status IN ('published', 'superseded') AND TG_OP = 'UPDATE' THEN
            v_allowed := NEW.closed_by_change_id IS NOT NULL
                AND NEW.valid_to >= v_today
                AND (OLD.valid_to IS NULL OR NEW.valid_to <= OLD.valid_to)
                AND (to_jsonb(NEW) - ARRAY['valid_to', 'closed_by_change_id', 'updated_by', 'revision', 'updated_at'])
                    = (to_jsonb(OLD) - ARRAY['valid_to', 'closed_by_change_id', 'updated_by', 'revision', 'updated_at']);
        END IF;
        IF v_allowed IS NOT TRUE THEN
            RAISE EXCEPTION 'the slots of a timetable that is not a draft cannot be changed'
                USING ERRCODE = '23514', CONSTRAINT = 'timetable_slots_draft_only';
        END IF;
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

-- ---------------------------------------------------------------------------------------------
-- Sessions: the planned date
-- ---------------------------------------------------------------------------------------------

ALTER TABLE sessions ADD COLUMN slot_date date;
-- The backfill touches locked and taught sessions, whose other fields do not change.
SET CONSTRAINTS ALL IMMEDIATE;
ALTER TABLE sessions DISABLE TRIGGER sessions_guard;
UPDATE sessions SET slot_date = session_date WHERE slot_key IS NOT NULL;
ALTER TABLE sessions ENABLE TRIGGER sessions_guard;
SET CONSTRAINTS ALL DEFERRED;

-- A new generated session is planned on its own date.
CREATE FUNCTION app.sessions_slot_date_default() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF NEW.slot_key IS NOT NULL AND NEW.slot_date IS NULL THEN
        NEW.slot_date := NEW.session_date;
    END IF;
    RETURN NEW;
END
$$;
REVOKE EXECUTE ON FUNCTION app.sessions_slot_date_default() FROM PUBLIC;
CREATE TRIGGER sessions_slot_date_default BEFORE INSERT ON sessions
    FOR EACH ROW EXECUTE FUNCTION app.sessions_slot_date_default();

ALTER TABLE sessions ADD CONSTRAINT sessions_slot_date_key CHECK ((slot_key IS NULL) = (slot_date IS NULL));
DROP INDEX sessions_slot_date;
CREATE UNIQUE INDEX sessions_slot_date ON sessions (school_id, slot_key, slot_date) WHERE slot_key IS NOT NULL;
-- A lesson that changes weekday for every week keeps its row: its planned day moves with the slot.
GRANT UPDATE (slot_date) ON sessions TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- Dated changes and the outbox
-- ---------------------------------------------------------------------------------------------

ALTER TABLE session_changes ADD COLUMN change_id uuid,
    ADD FOREIGN KEY (school_id, change_id) REFERENCES timetable_changes (school_id, id),
    DROP CONSTRAINT session_changes_reason;
-- As 0090, and a change made from the week asks for no reason.
ALTER TABLE session_changes ADD CONSTRAINT session_changes_reason CHECK (
    char_length(btrim(reason)) BETWEEN 3 AND 500
    OR (after ? 'extra' AND char_length(reason) <= 500)
    OR (change_id IS NOT NULL AND reason = ''));
GRANT UPDATE (change_id) ON session_changes TO manbitna_app;

ALTER TABLE attendance_outbox ADD COLUMN not_before timestamptz;

-- ---------------------------------------------------------------------------------------------
-- The rule of which sessions exist: only the slot rows valid on each day
-- ---------------------------------------------------------------------------------------------

CREATE OR REPLACE FUNCTION app.desired_sessions(p_from date, p_to date)
RETURNS TABLE (
    school_id            uuid,
    group_id             uuid,
    session_date         date,
    start_time           time,
    end_time             time,
    teacher_id           uuid,
    room_id              uuid,
    slot_key             uuid,
    timetable_slot_id    uuid,
    timetable_id         uuid,
    status               public.session_status,
    cancel_reason        public.cancel_reason,
    cancel_exception_id  uuid
)
    LANGUAGE sql STABLE
    AS $$
    WITH days AS (
        SELECT g.d::date AS day, extract(isodow FROM g.d)::smallint AS weekday
          FROM generate_series(p_from::timestamp, (p_to - 1)::timestamp, interval '1 day') AS g (d)
    ),
    governing AS (
        SELECT days.day, days.weekday, v.id AS timetable_id
          FROM days
         CROSS JOIN LATERAL (
              SELECT t.id
                FROM public.timetables t
               WHERE t.school_id = (SELECT app.current_school_id())
                 AND t.status IN ('published', 'superseded')
                 AND t.effective_from <= days.day
                 AND (t.effective_to IS NULL OR days.day < t.effective_to)
               ORDER BY (t.kind = 'special') DESC, t.effective_from DESC, t.id
               LIMIT 1) AS v
    )
    SELECT sl.school_id,
           sl.group_id,
           gv.day,
           sl.start_time,
           sl.end_time,
           sl.teacher_id,
           sl.room_id,
           sl.slot_key,
           sl.id,
           sl.timetable_id,
           CASE WHEN ex.id IS NULL THEN 'scheduled'::public.session_status ELSE 'cancelled'::public.session_status END,
           ex.kind::text::public.cancel_reason,
           ex.id
      FROM governing gv
      JOIN public.timetable_slots sl
        ON sl.school_id = (SELECT app.current_school_id())
       AND sl.timetable_id = gv.timetable_id
       AND sl.weekday = gv.weekday
       AND sl.removed_at IS NULL
       AND (sl.valid_from IS NULL OR sl.valid_from <= gv.day)
       AND (sl.valid_to IS NULL OR gv.day < sl.valid_to)
      JOIN public.groups gr
        ON gr.school_id = sl.school_id AND gr.id = sl.group_id AND gr.archived_at IS NULL
       AND gr.active_from <= gv.day AND gv.day < gr.active_until
      LEFT JOIN LATERAL (
           SELECT e.id, e.kind
             FROM public.calendar_exceptions e
            WHERE e.school_id = sl.school_id
              AND e.status = 'published'
              AND e.starts_on <= gv.day AND gv.day < e.ends_on
              AND (e.programme_id IS NULL OR e.programme_id = gr.programme_id)
            ORDER BY e.starts_on, e.id
            LIMIT 1) AS ex ON true
$$;
