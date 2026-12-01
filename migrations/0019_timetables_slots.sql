-- 0019: timetable versions and their slots (feature 003 T012; data-model.md of 003 "Timetable",
-- "Timetable slot"; research R2, R3, R13). Forward-only. Conventions of 0015 apply.
--
-- A timetable is a version of the weekly schedule, regular or special (a separate timetable for a
-- date range). A published version is immutable: a change is a new draft, cloned with stable slot
-- keys and published from a date forward.

CREATE TABLE timetables (
    id              uuid PRIMARY KEY,
    school_id       uuid NOT NULL REFERENCES schools (id),
    kind            timetable_kind NOT NULL,
    -- The school's words, for example "رمضان ١٤٤٨".
    label           text NOT NULL CHECK (btrim(label) <> ''),
    status          timetable_status NOT NULL DEFAULT 'draft',
    -- Not before today when published: the repository's rule (research R6).
    effective_from  date NOT NULL,
    -- Exclusive: the first day the version no longer governs. Required for `special`. For `regular`:
    -- NULL while current; the next version's effective_from once superseded.
    effective_to    date,
    -- The version this draft was cloned from.
    based_on_id     uuid,
    -- For a published regular version: the version whose end it closed, so that a withdrawal can
    -- reopen it.
    replaces_id     uuid,
    created_by      uuid NOT NULL,
    created_at      timestamptz NOT NULL DEFAULT now(),
    published_by    uuid,
    published_at    timestamptz,
    -- The foreign key to timetable_publications is added by 0021, which creates it (deferred: the
    -- publication row and this one are written in one transaction).
    publication_id  uuid,
    -- Required on `withdrawn`.
    closed_reason   text,
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, based_on_id) REFERENCES timetables (school_id, id),
    FOREIGN KEY (school_id, replaces_id) REFERENCES timetables (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, published_by) REFERENCES memberships (school_id, id),
    CONSTRAINT timetables_range CHECK (effective_to IS NULL OR effective_to > effective_from),
    CONSTRAINT timetables_special_ends CHECK (kind <> 'special' OR effective_to IS NOT NULL),
    CONSTRAINT timetables_published_by CHECK (
        status IN ('draft', 'discarded') OR (published_by IS NOT NULL AND published_at IS NOT NULL)),
    CONSTRAINT timetables_withdrawn_reason CHECK (
        status <> 'withdrawn' OR (closed_reason IS NOT NULL AND btrim(closed_reason) <> '')),
    -- Published versions of one kind never overlap.
    CONSTRAINT timetables_published_no_overlap EXCLUDE USING gist (
        school_id WITH =, kind WITH =, daterange(effective_from, effective_to) WITH &&)
        WHERE (status = 'published')
);
-- One draft regular version at a time.
CREATE UNIQUE INDEX timetables_one_draft_regular ON timetables (school_id)
    WHERE kind = 'regular' AND status = 'draft';
CREATE INDEX timetables_status ON timetables (school_id, status, kind);

SELECT app.enable_tenant_rls('timetables');
GRANT SELECT, INSERT ON timetables TO manbitna_app;
-- kind, based_on_id and created_by are fixed at creation and never granted for UPDATE.
GRANT UPDATE (label, status, effective_from, effective_to, replaces_id, publication_id,
              published_by, published_at, closed_reason)
    ON timetables TO manbitna_app;

-- The state machine and the freeze of a published version, for every role (the repository decides
-- who may ask; this makes a bug unable to rewrite a published version).
--   draft -> published | discarded;  published -> superseded | withdrawn;  superseded -> published
--   (a withdrawal of the newer version reopens it). discarded and withdrawn are final.
-- Outside draft, what a version is (kind, label, first day, base, replaced version, publisher) never
-- changes; effective_to moves only on a published or superseded regular version (superseding and
-- reopening); the publication id is set once.
CREATE FUNCTION app.timetables_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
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
REVOKE EXECUTE ON FUNCTION app.timetables_guard() FROM PUBLIC;

CREATE TRIGGER timetables_guard BEFORE UPDATE ON timetables
    FOR EACH ROW EXECUTE FUNCTION app.timetables_guard();

-- ---------------------------------------------------------------------------------------------
-- Slots
-- ---------------------------------------------------------------------------------------------

CREATE TABLE timetable_slots (
    id            uuid PRIMARY KEY,
    school_id     uuid NOT NULL REFERENCES schools (id),
    timetable_id  uuid NOT NULL,
    -- Stable across versions: a clone copies it, a new slot gets a new one. The sessions a slot
    -- generates are keyed by it (0020).
    slot_key      uuid NOT NULL,
    group_id      uuid NOT NULL,
    -- ISO weekday. That it is a teaching day of the group's programme is the repository's rule
    -- (outside_teaching_days), because the school's weekend can change after the slot is saved.
    weekday       smallint NOT NULL CHECK (weekday BETWEEN 1 AND 7),
    start_time    time NOT NULL,
    end_time      time NOT NULL,
    teacher_id    uuid,
    room_id       uuid,
    -- Starts at 1; the trigger below adds one on every update, so a writer cannot skip or reuse one.
    -- An update sends the revision it read (stale_revision), the repository's rule (research R13).
    revision      integer NOT NULL DEFAULT 1 CHECK (revision >= 1),
    -- Removal from a draft. A published slot is never changed.
    removed_at    timestamptz,
    created_by    uuid NOT NULL,
    updated_by    uuid NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    updated_at    timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, timetable_id) REFERENCES timetables (school_id, id),
    FOREIGN KEY (school_id, group_id) REFERENCES groups (school_id, id),
    FOREIGN KEY (school_id, teacher_id) REFERENCES staff (school_id, id),
    FOREIGN KEY (school_id, room_id) REFERENCES rooms (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, updated_by) REFERENCES memberships (school_id, id),
    CONSTRAINT timetable_slots_times CHECK (start_time < end_time),
    -- The database refuses double-booking (research R3): a group, a room or a teacher in two slots
    -- of one version at overlapping times on one weekday. Half-open: 08:00-09:00 and 09:00-10:00 do
    -- not clash. SQLSTATE 23P01, mapped to the problem slot_clash.
    CONSTRAINT slots_group_excl EXCLUDE USING gist (
        timetable_id WITH =, weekday WITH =, group_id WITH =, timerange(start_time, end_time) WITH &&)
        WHERE (removed_at IS NULL),
    CONSTRAINT slots_room_excl EXCLUDE USING gist (
        timetable_id WITH =, weekday WITH =, room_id WITH =, timerange(start_time, end_time) WITH &&)
        WHERE (removed_at IS NULL AND room_id IS NOT NULL),
    CONSTRAINT slots_teacher_excl EXCLUDE USING gist (
        timetable_id WITH =, weekday WITH =, teacher_id WITH =, timerange(start_time, end_time) WITH &&)
        WHERE (removed_at IS NULL AND teacher_id IS NOT NULL)
);
CREATE UNIQUE INDEX timetable_slots_slot_key ON timetable_slots (school_id, timetable_id, slot_key)
    WHERE removed_at IS NULL;
CREATE INDEX timetable_slots_weekday ON timetable_slots (school_id, timetable_id, weekday);

SELECT app.enable_tenant_rls('timetable_slots');
GRANT SELECT, INSERT ON timetable_slots TO manbitna_app;
-- timetable_id, slot_key and created_by are fixed at creation; revision and updated_at belong to the
-- trigger below.
GRANT UPDATE (group_id, weekday, start_time, end_time, teacher_id, room_id, removed_at, updated_by)
    ON timetable_slots TO manbitna_app;

-- Any insert, update or removal of a slot of a timetable that is not a draft is refused, for every
-- role. The timetable row is taken FOR SHARE, so a slot edit cannot slip in while a publish holds
-- it FOR UPDATE (research R13). On update it also sets the revision and the update time.
CREATE FUNCTION app.timetable_slots_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
DECLARE
    v_school uuid := CASE WHEN TG_OP = 'DELETE' THEN OLD.school_id ELSE NEW.school_id END;
    v_timetable uuid := CASE WHEN TG_OP = 'DELETE' THEN OLD.timetable_id ELSE NEW.timetable_id END;
    v_status public.timetable_status;
BEGIN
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
REVOKE EXECUTE ON FUNCTION app.timetable_slots_guard() FROM PUBLIC;

CREATE TRIGGER timetable_slots_guard BEFORE INSERT OR UPDATE OR DELETE ON timetable_slots
    FOR EACH ROW EXECUTE FUNCTION app.timetable_slots_guard();
