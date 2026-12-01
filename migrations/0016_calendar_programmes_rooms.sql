-- 0016: academic years, terms, programmes, calendar exceptions and rooms (feature 003 T009;
-- data-model.md of 003 "Academic year", "Term", "Programme", "Calendar exception", "Room").
-- Forward-only. Conventions of 0015 apply.

-- ---------------------------------------------------------------------------------------------
-- Academic years
-- ---------------------------------------------------------------------------------------------

CREATE TABLE academic_years (
    id          uuid PRIMARY KEY,
    school_id   uuid NOT NULL REFERENCES schools (id),
    -- The school's words, for example "2026/2027".
    label       text NOT NULL CHECK (btrim(label) <> ''),
    starts_on   date NOT NULL,
    -- Exclusive.
    ends_on     date NOT NULL,
    created_by  uuid NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    UNIQUE (school_id, label),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id),
    CONSTRAINT academic_years_range CHECK (starts_on < ends_on)
);

SELECT app.enable_tenant_rls('academic_years');
GRANT SELECT, INSERT ON academic_years TO manbitna_app;
GRANT UPDATE (label, starts_on, ends_on) ON academic_years TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- Terms
-- ---------------------------------------------------------------------------------------------

CREATE TABLE terms (
    id                uuid PRIMARY KEY,
    school_id         uuid NOT NULL REFERENCES schools (id),
    academic_year_id  uuid NOT NULL,
    label             text NOT NULL CHECK (btrim(label) <> ''),
    starts_on         date NOT NULL,
    -- Exclusive. Inside the year's range: checked by the repository on save.
    ends_on           date NOT NULL,
    UNIQUE (school_id, id),
    -- Unique within the year.
    UNIQUE (school_id, academic_year_id, label),
    FOREIGN KEY (school_id, academic_year_id) REFERENCES academic_years (school_id, id),
    CONSTRAINT terms_range CHECK (starts_on < ends_on),
    -- Terms never overlap inside a school.
    CONSTRAINT terms_no_overlap EXCLUDE USING gist (
        school_id WITH =, daterange(starts_on, ends_on) WITH &&)
);
CREATE INDEX terms_year ON terms (school_id, academic_year_id);

SELECT app.enable_tenant_rls('terms');
GRANT SELECT, INSERT ON terms TO manbitna_app;
-- The year is fixed at creation. Moving ends_on earlier is refused for a taught session by the
-- repository (research R12).
GRANT UPDATE (label, starts_on, ends_on) ON terms TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- Programmes
-- ---------------------------------------------------------------------------------------------

-- A set of 1-7 distinct ISO weekdays, or NULL. Used by the CHECK of programmes, which runs as the
-- caller: it must be executable by manbitna_app. A function body may use a subquery, a CHECK may not.
CREATE FUNCTION app.valid_teaching_days(p_days smallint[]) RETURNS boolean
    LANGUAGE sql IMMUTABLE PARALLEL SAFE
    AS $$
        SELECT p_days IS NULL
            OR (cardinality(p_days) BETWEEN 1 AND 7
                AND p_days <@ ARRAY[1, 2, 3, 4, 5, 6, 7]::smallint[]
                AND cardinality(p_days) = (SELECT count(DISTINCT d) FROM unnest(p_days) AS d))
    $$;
REVOKE EXECUTE ON FUNCTION app.valid_teaching_days(smallint[]) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.valid_teaching_days(smallint[]) TO manbitna_app;

CREATE TABLE programmes (
    id             uuid PRIMARY KEY,
    school_id      uuid NOT NULL REFERENCES schools (id),
    name           text NOT NULL CHECK (btrim(name) <> ''),
    -- NULL = the school default (every day except schools.weekend_days). Otherwise an explicit set,
    -- which may include weekend days.
    teaching_days  smallint[] CHECK (app.valid_teaching_days(teaching_days)),
    -- A disabled programme takes no new groups (trigger on groups); existing groups continue.
    enabled        boolean NOT NULL DEFAULT true,
    UNIQUE (school_id, id)
);
-- Unique among enabled programmes.
CREATE UNIQUE INDEX programmes_name_enabled ON programmes (school_id, name) WHERE enabled;

SELECT app.enable_tenant_rls('programmes');
GRANT SELECT, INSERT ON programmes TO manbitna_app;
GRANT UPDATE (name, teaching_days, enabled) ON programmes TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- Calendar exceptions: holidays and closures
-- ---------------------------------------------------------------------------------------------

-- A holiday or closure covering a date range. It stays a draft until a changes publication includes
-- it: draft -> published -> withdrawn (reason), or draft -> withdrawn (a discard).
CREATE TABLE calendar_exceptions (
    id              uuid PRIMARY KEY,
    school_id       uuid NOT NULL REFERENCES schools (id),
    kind            exception_kind NOT NULL,
    label           text NOT NULL CHECK (btrim(label) <> ''),
    starts_on       date NOT NULL,
    -- Exclusive. "Not before today when drafted" is the repository's rule: a CHECK cannot read the
    -- school's date.
    ends_on         date NOT NULL,
    -- NULL = all programmes.
    programme_id    uuid,
    status          publishing_status NOT NULL DEFAULT 'draft',
    -- Set on publish. The foreign key to timetable_publications is added by 0021, which creates it.
    publication_id  uuid,
    -- Required when a published exception is withdrawn.
    reason          text,
    created_by      uuid NOT NULL,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, programme_id) REFERENCES programmes (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id),
    CONSTRAINT calendar_exceptions_range CHECK (starts_on < ends_on),
    CONSTRAINT calendar_exceptions_published CHECK (status <> 'published' OR publication_id IS NOT NULL),
    -- A withdrawn exception that had been published says why. A discarded draft has no publication.
    CONSTRAINT calendar_exceptions_withdrawn_reason CHECK (
        status <> 'withdrawn' OR publication_id IS NULL OR (reason IS NOT NULL AND btrim(reason) <> ''))
);
CREATE INDEX calendar_exceptions_dates ON calendar_exceptions (school_id, starts_on);

SELECT app.enable_tenant_rls('calendar_exceptions');
GRANT SELECT, INSERT ON calendar_exceptions TO manbitna_app;
GRANT UPDATE (kind, label, starts_on, ends_on, programme_id, status, publication_id, reason, updated_at)
    ON calendar_exceptions TO manbitna_app;

-- History is not rewritten: once an exception has left draft, what it covers is frozen and only its
-- end of life can change. draft -> published | withdrawn, published -> withdrawn. Trigger functions
-- are never granted: a trigger runs without the EXECUTE privilege of the caller.
CREATE FUNCTION app.calendar_exceptions_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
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
REVOKE EXECUTE ON FUNCTION app.calendar_exceptions_guard() FROM PUBLIC;

CREATE TRIGGER calendar_exceptions_guard BEFORE UPDATE ON calendar_exceptions
    FOR EACH ROW EXECUTE FUNCTION app.calendar_exceptions_guard();

-- ---------------------------------------------------------------------------------------------
-- Rooms
-- ---------------------------------------------------------------------------------------------

CREATE TABLE rooms (
    id           uuid PRIMARY KEY,
    school_id    uuid NOT NULL REFERENCES schools (id),
    -- NULL when the school has no campuses.
    campus_id    uuid,
    name         text NOT NULL CHECK (btrim(name) <> ''),
    -- An archived room is not offered for new slots; history keeps it.
    archived_at  timestamptz,
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, campus_id) REFERENCES campuses (school_id, id)
);
-- Unique per school, campus and name among non-archived rooms; the same name on two campuses is
-- allowed. A school without campuses has campus_id NULL, folded to the nil uuid.
CREATE UNIQUE INDEX rooms_name_active ON rooms (
    school_id, (coalesce(campus_id, '00000000-0000-0000-0000-000000000000'::uuid)), name)
    WHERE archived_at IS NULL;

SELECT app.enable_tenant_rls('rooms');
GRANT SELECT, INSERT ON rooms TO manbitna_app;
GRANT UPDATE (campus_id, name, archived_at) ON rooms TO manbitna_app;
