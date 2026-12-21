-- 0089: 039 exceptional extra session (data-model.md; research R1 to R8).
--
-- An extra session stays a 003 `sessions` row (source `one_off`, created by a published `add` change);
-- this migration adds what 003 has no column for, in five tenant tables:
--   * extra_session_types   the school's session types (5 defaults from Fluent, renamable, 1 to 12 active)
--   * extra_sessions        1:1 with the session: type, note, who added it, channel, review reset time
--   * extra_session_events  insert-only history (added, edited, cancelled, seen, notices, flagged)
--   * extra_session_seen    insert-only "seen" marks of the direction, per member
--   * extra_session_notices links to 005's notices (first, update, cancel), idempotent per event
-- plus `app.extra_session_check` (the availability check every channel runs, one round trip) and the
-- rewrite of 003's `session_changes.reason` check: the reason is optional for a change whose `after`
-- carries `extra` (039 FR-004, FR-026), and still 3 to 500 characters for any other change.

CREATE TYPE extra_session_channel AS ENUM ('web', 'android', 'iphone', 'mcp', 'system');
CREATE TYPE extra_session_event_kind AS ENUM (
    'added', 'edited', 'cancelled', 'seen', 'notice_sent', 'update_sent', 'cancel_notice_sent', 'flagged');
CREATE TYPE extra_session_notice_kind AS ENUM ('first', 'update', 'cancel');
CREATE TYPE extra_session_type_default AS ENUM (
    'makeup', 'revision', 'recitation_catchup', 'activity_assessment', 'other');

-- ---------------------------------------------------------------------------------------------
-- Session types (FR-005, FR-005a)
-- ---------------------------------------------------------------------------------------------

CREATE TABLE extra_session_types (
    id           uuid PRIMARY KEY,
    school_id    uuid NOT NULL REFERENCES schools (id),
    -- Set on the five defaults. Their label is NULL until renamed: the reader's language decides.
    default_key  extra_session_type_default,
    label        text CHECK (label IS NULL OR (btrim(label) <> '' AND char_length(label) <= 40)),
    active       boolean NOT NULL DEFAULT true,
    position     smallint NOT NULL DEFAULT 0,
    created_at   timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    UNIQUE (school_id, default_key),
    CONSTRAINT extra_session_types_named CHECK (default_key IS NOT NULL OR label IS NOT NULL)
);

SELECT app.enable_tenant_rls('extra_session_types');
GRANT SELECT, INSERT ON extra_session_types TO manbitna_app;
GRANT UPDATE (label, active, position, updated_at) ON extra_session_types TO manbitna_app;

-- Each school keeps between 1 and 12 active types (FR-005a). Deferred, so a swap in one transaction is
-- checked once at commit. SECURITY DEFINER: it counts the row's own school whatever the request's context
-- (an operator creating a school has none), and reads nothing else.
CREATE FUNCTION app.extra_session_types_guard() RETURNS trigger
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, pg_temp
    AS $$
DECLARE
    v_active integer;
BEGIN
    IF TG_LEVEL = 'ROW' AND app.in_maintenance(NEW.school_id) THEN
        RETURN NULL;
    END IF;
    SELECT count(*) INTO v_active FROM public.extra_session_types WHERE school_id = NEW.school_id AND active;
    IF v_active < 1 OR v_active > 12 THEN
        RAISE EXCEPTION 'a school keeps between 1 and 12 active session types'
            USING ERRCODE = '23514', CONSTRAINT = 'extra_session_types_active_count';
    END IF;
    RETURN NULL;
END
$$;
REVOKE EXECUTE ON FUNCTION app.extra_session_types_guard() FROM PUBLIC;

CREATE CONSTRAINT TRIGGER extra_session_types_guard AFTER INSERT OR UPDATE OF active ON extra_session_types
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION app.extra_session_types_guard();

-- The five defaults of a school.
CREATE FUNCTION app.extra_session_default_types(p_school_id uuid) RETURNS void
    LANGUAGE sql
    SET search_path = pg_catalog, pg_temp
    AS $$
        INSERT INTO public.extra_session_types (id, school_id, default_key, position)
        SELECT app.uuid_v7(), p_school_id, d.key, d.pos
          FROM (VALUES ('makeup'::public.extra_session_type_default, 1::smallint),
                       ('revision', 2), ('recitation_catchup', 3), ('activity_assessment', 4), ('other', 5)) AS d (key, pos)
        ON CONFLICT (school_id, default_key) DO NOTHING
    $$;
REVOKE EXECUTE ON FUNCTION app.extra_session_default_types(uuid) FROM PUBLIC;

-- SECURITY DEFINER: a new school gets its defaults whoever creates it. Inside a maintenance window (the
-- demo's copy of a school) it stands aside: the copy carries the template's rows itself.
CREATE FUNCTION app.schools_extra_session_types_trigger() RETURNS trigger
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF app.in_maintenance(NEW.id) THEN
        RETURN NEW;
    END IF;
    PERFORM app.extra_session_default_types(NEW.id);
    RETURN NEW;
END
$$;
REVOKE EXECUTE ON FUNCTION app.schools_extra_session_types_trigger() FROM PUBLIC;

CREATE TRIGGER schools_extra_session_types_insert AFTER INSERT ON schools
    FOR EACH ROW EXECUTE FUNCTION app.schools_extra_session_types_trigger();

SELECT app.extra_session_default_types(id) FROM schools;

-- ---------------------------------------------------------------------------------------------
-- Extra sessions
-- ---------------------------------------------------------------------------------------------

CREATE TABLE extra_sessions (
    -- A row id like every tenant table's (the demo copy aligns rows by it).
    id               uuid NOT NULL DEFAULT app.uuid_v7(),
    school_id        uuid NOT NULL REFERENCES schools (id),
    session_id       uuid NOT NULL,
    type_id          uuid NOT NULL,
    -- Shown to pupils and families (FR-004, FR-029).
    note             text CHECK (note IS NULL OR (btrim(note) <> '' AND char_length(note) <= 300)),
    -- The published `add`; its `reason` is the add reason (direction only, never families).
    add_change_id    uuid NOT NULL,
    added_by         uuid NOT NULL,
    added_by_role    text NOT NULL CHECK (added_by_role IN ('teacher', 'office')),
    channel          extra_session_channel NOT NULL,
    -- Set at add; moved forward by a teacher's edit or cancel (FR-021).
    review_reset_at  timestamptz NOT NULL DEFAULT now(),
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (school_id, session_id),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, session_id) REFERENCES sessions (school_id, id),
    FOREIGN KEY (school_id, type_id) REFERENCES extra_session_types (school_id, id),
    FOREIGN KEY (school_id, add_change_id) REFERENCES session_changes (school_id, id),
    FOREIGN KEY (school_id, added_by) REFERENCES memberships (school_id, id)
);
CREATE INDEX extra_sessions_review ON extra_sessions (school_id, review_reset_at);

SELECT app.enable_tenant_rls('extra_sessions');
GRANT SELECT, INSERT ON extra_sessions TO manbitna_app;
GRANT UPDATE (type_id, note, review_reset_at, updated_at) ON extra_sessions TO manbitna_app;

-- Only a one-off session can be an extra session.
CREATE FUNCTION app.extra_sessions_one_off() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF TG_LEVEL = 'ROW' AND app.in_maintenance(NEW.school_id) THEN
        RETURN NEW;
    END IF;
    IF NOT EXISTS (SELECT 1 FROM public.sessions s
                    WHERE s.school_id = NEW.school_id AND s.id = NEW.session_id AND s.source = 'one_off') THEN
        RAISE EXCEPTION 'an extra session is a one-off session'
            USING ERRCODE = '23514', CONSTRAINT = 'extra_sessions_one_off';
    END IF;
    RETURN NEW;
END
$$;
REVOKE EXECUTE ON FUNCTION app.extra_sessions_one_off() FROM PUBLIC;

CREATE TRIGGER extra_sessions_one_off BEFORE INSERT ON extra_sessions
    FOR EACH ROW EXECUTE FUNCTION app.extra_sessions_one_off();

-- ---------------------------------------------------------------------------------------------
-- History, seen marks, notice links (insert-only: constitution IV)
-- ---------------------------------------------------------------------------------------------

CREATE TABLE extra_session_events (
    id          uuid PRIMARY KEY,
    school_id   uuid NOT NULL REFERENCES schools (id),
    session_id  uuid NOT NULL,
    kind        extra_session_event_kind NOT NULL,
    -- NULL for `system` (queue, holiday cancel).
    actor       uuid,
    channel     extra_session_channel NOT NULL,
    reason      text CHECK (reason IS NULL OR char_length(reason) <= 500),
    before      jsonb CHECK (before IS NULL OR jsonb_typeof(before) = 'object'),
    after       jsonb CHECK (after IS NULL OR jsonb_typeof(after) = 'object'),
    change_id   uuid,
    at          timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, session_id) REFERENCES extra_sessions (school_id, session_id),
    FOREIGN KEY (school_id, actor) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, change_id) REFERENCES session_changes (school_id, id)
);
CREATE INDEX extra_session_events_session ON extra_session_events (school_id, session_id, at);

SELECT app.enable_tenant_rls('extra_session_events');
GRANT SELECT, INSERT ON extra_session_events TO manbitna_app;

CREATE TABLE extra_session_seen (
    id             uuid NOT NULL DEFAULT app.uuid_v7(),
    school_id      uuid NOT NULL REFERENCES schools (id),
    session_id     uuid NOT NULL,
    membership_id  uuid NOT NULL,
    seen_at        timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (school_id, id),
    FOREIGN KEY (school_id, session_id) REFERENCES extra_sessions (school_id, session_id),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id)
);
CREATE INDEX extra_session_seen_member ON extra_session_seen (school_id, membership_id, session_id, seen_at);

SELECT app.enable_tenant_rls('extra_session_seen');
GRANT SELECT, INSERT ON extra_session_seen TO manbitna_app;

CREATE TABLE extra_session_notices (
    id          uuid NOT NULL DEFAULT app.uuid_v7(),
    school_id   uuid NOT NULL REFERENCES schools (id),
    session_id  uuid NOT NULL,
    kind        extra_session_notice_kind NOT NULL,
    -- The outbox event that caused it (`attendance_outbox`, kind `extra_session.notify`).
    event_id    uuid NOT NULL,
    notice_id   uuid NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (school_id, id),
    FOREIGN KEY (school_id, session_id) REFERENCES extra_sessions (school_id, session_id),
    FOREIGN KEY (school_id, notice_id) REFERENCES inbox_notices (school_id, id)
);
-- The queue consumer is idempotent on (session, kind, change) (FR-040a).
CREATE UNIQUE INDEX extra_session_notices_once ON extra_session_notices (school_id, session_id, kind, event_id);

SELECT app.enable_tenant_rls('extra_session_notices');
GRANT SELECT, INSERT ON extra_session_notices TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- The families' notice is announced by the outbox (research R8, FR-028, FR-030, FR-031)
-- ---------------------------------------------------------------------------------------------

-- One `extra_session.notify` row per extra session and transaction, whatever wrote the change: a teacher's
-- add, an office apply or a published draft (insert of the extra_sessions row), a date, time or room
-- change, and every cancel or reinstatement, including a holiday, a closure or a cover decision. The
-- consumer compares the session with what the families were last told and sends the first notice, an
-- update or the cancel follow-up. Ids only in the payload.
CREATE FUNCTION app.extra_session_announce() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
DECLARE
    v_school uuid;
    v_session uuid;
BEGIN
    -- A demo copy or an erase (maintenance window) carries rows; it announces nothing.
    IF app.in_maintenance(NEW.school_id) THEN
        RETURN NULL;
    END IF;
    IF TG_TABLE_NAME = 'extra_sessions' THEN
        v_school := NEW.school_id;
        v_session := NEW.session_id;
    ELSE
        v_school := NEW.school_id;
        v_session := NEW.id;
        IF NOT EXISTS (SELECT 1 FROM public.extra_sessions x WHERE x.school_id = NEW.school_id AND x.session_id = NEW.id) THEN
            RETURN NULL;
        END IF;
    END IF;
    INSERT INTO public.attendance_outbox (id, school_id, kind, dedupe_key, payload)
    VALUES (app.uuid_v7(), v_school, 'extra_session.notify',
            'extra_session:' || v_session::text || ':' || txid_current()::text,
            jsonb_build_object('session_id', v_session::text))
    ON CONFLICT (school_id, dedupe_key) DO NOTHING;
    RETURN NULL;
END
$$;
REVOKE EXECUTE ON FUNCTION app.extra_session_announce() FROM PUBLIC;

CREATE TRIGGER extra_sessions_announce AFTER INSERT ON extra_sessions
    FOR EACH ROW EXECUTE FUNCTION app.extra_session_announce();
CREATE TRIGGER sessions_extra_announce AFTER UPDATE OF status, session_date, start_time, end_time, room_id ON sessions
    FOR EACH ROW
    WHEN ((NEW.status IS DISTINCT FROM OLD.status AND 'cancelled' IN (NEW.status::text, OLD.status::text))
          OR NEW.session_date IS DISTINCT FROM OLD.session_date
          OR NEW.start_time IS DISTINCT FROM OLD.start_time
          OR NEW.end_time IS DISTINCT FROM OLD.end_time
          OR NEW.room_id IS DISTINCT FROM OLD.room_id)
    EXECUTE FUNCTION app.extra_session_announce();

-- ---------------------------------------------------------------------------------------------
-- 003 amendment: the reason of a change to an extra session is optional (FR-004, FR-026)
-- ---------------------------------------------------------------------------------------------

DO $$
DECLARE
    v_name text;
BEGIN
    SELECT conname INTO v_name FROM pg_constraint
     WHERE conrelid = 'public.session_changes'::regclass AND contype = 'c'
       AND pg_get_constraintdef(oid) LIKE '%char_length(btrim(reason))%';
    IF v_name IS NOT NULL THEN
        EXECUTE format('ALTER TABLE public.session_changes DROP CONSTRAINT %I', v_name);
    END IF;
END
$$;
ALTER TABLE session_changes ADD CONSTRAINT session_changes_reason CHECK (
    char_length(btrim(reason)) BETWEEN 3 AND 500
    OR (after ? 'extra' AND char_length(reason) <= 500));

-- ---------------------------------------------------------------------------------------------
-- Backfill: every existing one-off session came from an office `add`, so each is an extra session.
-- ---------------------------------------------------------------------------------------------

INSERT INTO extra_sessions (school_id, session_id, type_id, add_change_id, added_by, added_by_role, channel,
                            review_reset_at, created_at, updated_at)
SELECT s.school_id, s.id, t.id, c.id, c.created_by, 'office', 'web', s.created_at, s.created_at, s.created_at
  FROM sessions s
  JOIN extra_session_types t ON t.school_id = s.school_id AND t.default_key = 'other'
  JOIN LATERAL (
        SELECT c.id, c.created_by FROM session_changes c
         WHERE c.school_id = s.school_id AND c.kind = 'add' AND c.status = 'published'
           AND (c.after->>'group_id')::uuid = s.group_id
           AND (c.after->>'session_date')::date = s.session_date
         ORDER BY c.created_at
         LIMIT 1) c ON true
 WHERE s.source = 'one_off'
ON CONFLICT DO NOTHING;

-- ---------------------------------------------------------------------------------------------
-- app.extra_session_check (FR-008 to FR-013, research R4)
-- ---------------------------------------------------------------------------------------------

-- One row per finding, plus one `free_room` row per room free at that time. `severity` is `block`,
-- `warn` or `info`. `ref_id` is the other session, the exception, the student or the room; `name` and
-- `detail` are the office's words (group label, teacher name, pupil name, exception label, room name).
-- The application redacts them for a teacher (FR-013): this function never decides who sees what.
-- SECURITY INVOKER and STABLE: row-level security keeps it inside the request's school.
CREATE FUNCTION app.extra_session_check(
    p_group uuid, p_date date, p_start time, p_end time, p_teacher uuid, p_room uuid, p_ignore_session uuid)
    RETURNS TABLE (kind text, severity text, ref_id uuid, name text, detail text)
    LANGUAGE sql STABLE
    SET search_path = pg_catalog, pg_temp
    AS $$
    WITH ctx AS (
        SELECT sc.id AS school_id,
               (now() AT TIME ZONE sc.timezone)::date AS today,
               (now() AT TIME ZONE sc.timezone)::time AS now_time,
               sc.weekend_days,
               extract(isodow FROM p_date)::smallint AS weekday,
               g.programme_id, g.active_from, g.active_until, p.teaching_days,
               coalesce(
                   (SELECT t.ends_on FROM public.terms t
                     WHERE t.school_id = sc.id AND t.starts_on <= (now() AT TIME ZONE sc.timezone)::date
                       AND (now() AT TIME ZONE sc.timezone)::date < t.ends_on),
                   (SELECT t.ends_on FROM public.terms t WHERE t.school_id = g.school_id AND t.id = g.term_id)) AS term_end
          FROM public.schools sc
          JOIN public.groups g ON g.school_id = sc.id AND g.id = p_group
          JOIN public.programmes p ON p.school_id = g.school_id AND p.id = g.programme_id
         WHERE sc.id = app.current_school_id()
    ),
    busy AS (
        SELECT s.id, s.group_id, s.room_id, s.teacher_id, tor.staff_id AS record_teacher, gr.label AS group_label,
               coalesce(pn.name_ar, pn.name_latin) AS teacher_name
          FROM public.sessions s
          JOIN public.groups gr ON gr.school_id = s.school_id AND gr.id = s.group_id
          LEFT JOIN app.session_teacher_of_record tor ON tor.school_id = s.school_id AND tor.session_id = s.id
          LEFT JOIN public.staff st ON st.school_id = s.school_id AND st.id = coalesce(tor.staff_id, s.teacher_id)
          LEFT JOIN public.persons pn ON pn.school_id = st.school_id AND pn.id = st.person_id
         WHERE s.session_date = p_date AND s.status IN ('scheduled', 'changed', 'taught')
           AND s.start_time < p_end AND p_start < s.end_time
           AND s.id IS DISTINCT FROM p_ignore_session
    )
    SELECT 'outside_window', 'block', NULL::uuid, NULL::text, NULL::text FROM ctx
     WHERE p_date < ctx.today
        OR (p_date = ctx.today AND p_start <= ctx.now_time)
        OR (ctx.term_end IS NOT NULL AND p_date >= ctx.term_end)
        OR p_date < ctx.active_from OR p_date >= ctx.active_until
    UNION ALL
    SELECT 'holiday', 'block', e.id, e.label, e.kind::text
      FROM ctx JOIN public.calendar_exceptions e ON e.school_id = ctx.school_id
     WHERE e.status = 'published' AND e.starts_on <= p_date AND p_date < e.ends_on
       AND (e.programme_id IS NULL OR e.programme_id = ctx.programme_id)
    UNION ALL
    SELECT 'teacher_busy', 'block', b.id, b.group_label, b.teacher_name FROM busy b
     WHERE p_teacher IS NOT NULL AND (b.teacher_id = p_teacher OR b.record_teacher = p_teacher)
    UNION ALL
    SELECT 'group_busy', 'block', b.id, b.group_label, b.teacher_name FROM busy b
     WHERE b.group_id = p_group
    UNION ALL
    SELECT 'room_taken', 'block', b.id, b.group_label, b.teacher_name FROM busy b
     WHERE p_room IS NOT NULL AND b.room_id = p_room
    UNION ALL
    (SELECT 'pupil_overlap', 'warn', e.student_id, coalesce(pn.name_ar, pn.name_latin), min(b.group_label)
       FROM public.group_enrolments e
       JOIN public.students stu ON stu.school_id = e.school_id AND stu.id = e.student_id AND stu.status = 'enrolled'
       JOIN public.persons pn ON pn.school_id = stu.school_id AND pn.id = stu.person_id
       JOIN public.group_enrolments o ON o.school_id = e.school_id AND o.student_id = e.student_id AND o.group_id <> p_group
            AND o.starts_on <= p_date AND (o.ends_on IS NULL OR p_date < o.ends_on)
       JOIN busy b ON b.group_id = o.group_id
      WHERE e.group_id = p_group AND e.starts_on <= p_date AND (e.ends_on IS NULL OR p_date < e.ends_on)
      GROUP BY e.student_id, pn.name_ar, pn.name_latin)
    UNION ALL
    SELECT 'outside_availability', 'warn', NULL, NULL, NULL FROM ctx
     WHERE p_teacher IS NOT NULL
       AND EXISTS (SELECT 1 FROM public.staff_availability av WHERE av.staff_id = p_teacher AND av.removed_at IS NULL)
       AND NOT EXISTS (SELECT 1 FROM public.staff_availability av
                        WHERE av.staff_id = p_teacher AND av.removed_at IS NULL AND av.weekday = ctx.weekday
                          AND av.start_time <= p_start AND p_end <= av.end_time)
    UNION ALL
    SELECT 'rest_day', 'warn', NULL, NULL, NULL FROM ctx WHERE ctx.weekday = ANY (ctx.weekend_days)
    UNION ALL
    SELECT 'programme_day_off', 'warn', NULL, NULL, NULL FROM ctx
     WHERE ctx.teaching_days IS NOT NULL AND NOT (ctx.weekday = ANY (ctx.teaching_days))
    UNION ALL
    (SELECT 'free_room', 'info', r.id, r.name, NULL FROM public.rooms r
      WHERE r.archived_at IS NULL AND EXISTS (SELECT 1 FROM ctx) AND NOT EXISTS (SELECT 1 FROM busy b WHERE b.room_id = r.id)
      ORDER BY r.name, r.id)
    $$;
REVOKE EXECUTE ON FUNCTION app.extra_session_check(uuid, date, time, time, uuid, uuid, uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.extra_session_check(uuid, date, time, time, uuid, uuid, uuid) TO manbitna_app;
