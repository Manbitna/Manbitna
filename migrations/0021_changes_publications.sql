-- 0021: drafted one-off changes and publications (feature 003 T014; data-model.md of 003 "Session
-- change", "Timetable publication"; research R5, R9). Forward-only. Conventions of 0015 apply.

-- ---------------------------------------------------------------------------------------------
-- Publications: what one publish changed, for feature 005's audience and for generation progress
-- ---------------------------------------------------------------------------------------------

CREATE TABLE timetable_publications (
    id                   uuid PRIMARY KEY,
    school_id            uuid NOT NULL REFERENCES schools (id),
    kind                 publication_kind NOT NULL,
    -- Set for `timetable`.
    timetable_id         uuid,
    published_by         uuid NOT NULL,
    published_at         timestamptz NOT NULL DEFAULT now(),
    -- Half-open: the date range whose schedules changed.
    affected_from        date NOT NULL,
    affected_to          date NOT NULL,
    -- Ids and counts only, never person lists (feature 005 resolves the audience).
    affected_group_ids   uuid[] NOT NULL DEFAULT '{}',
    affected_staff_ids   uuid[] NOT NULL DEFAULT '{}',
    -- {teachers, groups, students, guardians, sessions: {created, updated, withdrawn, cancelled}}
    summary              jsonb NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(summary) = 'object'),
    -- Progress of the chunked generation (research R4): every date before this has been reconciled.
    materialised_until   date,
    -- Set when the last window finished.
    materialised_at      timestamptz,
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, timetable_id) REFERENCES timetables (school_id, id),
    FOREIGN KEY (school_id, published_by) REFERENCES memberships (school_id, id),
    CONSTRAINT timetable_publications_range CHECK (affected_from < affected_to),
    CONSTRAINT timetable_publications_timetable CHECK ((kind = 'timetable') = (timetable_id IS NOT NULL))
);
CREATE INDEX timetable_publications_published ON timetable_publications (school_id, published_at);

SELECT app.enable_tenant_rls('timetable_publications');
GRANT SELECT, INSERT ON timetable_publications TO manbitna_app;
-- Everything but the generation progress is written once.
GRANT UPDATE (materialised_until, materialised_at) ON timetable_publications TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- Session changes
-- ---------------------------------------------------------------------------------------------

-- A drafted one-off change. The session row itself only changes when the change is published.
CREATE TABLE session_changes (
    id              uuid PRIMARY KEY,
    school_id       uuid NOT NULL REFERENCES schools (id),
    kind            change_kind NOT NULL,
    -- NULL for `add`.
    session_id      uuid,
    -- {room_id}, {start_time, end_time}, {teacher_id}, {} for cancel and restore, or
    -- {group_id, session_date, start_time, end_time, teacher_id?, room_id?} for add.
    after           jsonb NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(after) = 'object'),
    reason          text NOT NULL CHECK (char_length(btrim(reason)) BETWEEN 3 AND 500),
    status          change_status NOT NULL DEFAULT 'draft',
    publication_id  uuid,
    created_by      uuid NOT NULL,
    created_at      timestamptz NOT NULL DEFAULT now(),
    -- The overridden fields' values just before publication, kept for history.
    applied_before  jsonb CHECK (applied_before IS NULL OR jsonb_typeof(applied_before) = 'object'),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, session_id) REFERENCES sessions (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id),
    CONSTRAINT session_changes_session CHECK ((kind = 'add') = (session_id IS NULL)),
    CONSTRAINT session_changes_published CHECK (status <> 'published' OR publication_id IS NOT NULL)
);
CREATE INDEX session_changes_session ON session_changes (school_id, session_id);
CREATE INDEX session_changes_status ON session_changes (school_id, status);

SELECT app.enable_tenant_rls('session_changes');
GRANT SELECT, INSERT ON session_changes TO manbitna_app;
-- kind, session_id and created_by are fixed at creation.
GRANT UPDATE (after, reason, status, publication_id, applied_before) ON session_changes TO manbitna_app;

-- draft -> published | discarded, and nothing after: a published row is never edited (undoing a
-- published change is a new change: `restore`, or another room or time change).
CREATE FUNCTION app.session_changes_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF OLD.status <> 'draft' THEN
        RAISE EXCEPTION 'a published or discarded session change cannot be edited'
            USING ERRCODE = '23514', CONSTRAINT = 'session_changes_frozen';
    END IF;
    RETURN NEW;
END
$$;
REVOKE EXECUTE ON FUNCTION app.session_changes_guard() FROM PUBLIC;

CREATE TRIGGER session_changes_guard BEFORE UPDATE ON session_changes
    FOR EACH ROW EXECUTE FUNCTION app.session_changes_guard();

-- ---------------------------------------------------------------------------------------------
-- The deferred foreign keys to publications. Deferred, because a publish writes the publication and
-- the rows that point at it in one transaction, in whichever order is convenient.
-- ---------------------------------------------------------------------------------------------

ALTER TABLE calendar_exceptions
    ADD CONSTRAINT calendar_exceptions_publication FOREIGN KEY (school_id, publication_id)
    REFERENCES timetable_publications (school_id, id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE timetables
    ADD CONSTRAINT timetables_publication FOREIGN KEY (school_id, publication_id)
    REFERENCES timetable_publications (school_id, id) DEFERRABLE INITIALLY DEFERRED;
ALTER TABLE session_changes
    ADD CONSTRAINT session_changes_publication FOREIGN KEY (school_id, publication_id)
    REFERENCES timetable_publications (school_id, id) DEFERRABLE INITIALLY DEFERRED;
