-- 0018: groups, teaching assignments and group enrolments (feature 003 T011; data-model.md of 003
-- "Group", "Teaching assignment", "Group enrolment"). Forward-only. Conventions of 0015 apply.
--
-- The spec's "group membership" is the table group_enrolments ("enrolment" in the API and the code);
-- 001's memberships are a person's roles in a school and are a different thing. Feature 002 never
-- writes group_enrolments: its transfer and withdrawal call db::groups.

-- ---------------------------------------------------------------------------------------------
-- Groups
-- ---------------------------------------------------------------------------------------------

CREATE TABLE groups (
    id            uuid PRIMARY KEY,
    school_id     uuid NOT NULL REFERENCES schools (id),
    -- Both immutable after creation (trigger below), so history stays attributable.
    programme_id  uuid NOT NULL,
    term_id       uuid NOT NULL,
    -- The school's words, for example "العربية للمبتدئين".
    label         text NOT NULL CHECK (btrim(label) <> ''),
    -- Advisory (FR-008): going over it needs a reason, not a refusal.
    capacity      integer CHECK (capacity IS NULL OR capacity > 0),
    -- Refused while the group has sessions on or after today (group_in_use): a rule that needs the
    -- school's date, so it belongs to the repository.
    archived_at   timestamptz,
    created_by    uuid NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, programme_id) REFERENCES programmes (school_id, id),
    FOREIGN KEY (school_id, term_id) REFERENCES terms (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id)
);
-- Unique per term and programme among non-archived groups.
CREATE UNIQUE INDEX groups_label_active ON groups (school_id, term_id, programme_id, label)
    WHERE archived_at IS NULL;
CREATE INDEX groups_term ON groups (school_id, term_id);

SELECT app.enable_tenant_rls('groups');
GRANT SELECT, INSERT ON groups TO manbitna_app;
GRANT UPDATE (label, capacity, archived_at) ON groups TO manbitna_app;

-- programme_id and term_id never change, for any role; a disabled programme takes no new groups.
-- Runs as the caller: RLS applies to the programme it reads.
CREATE FUNCTION app.groups_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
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
REVOKE EXECUTE ON FUNCTION app.groups_guard() FROM PUBLIC;

CREATE TRIGGER groups_guard BEFORE INSERT OR UPDATE ON groups
    FOR EACH ROW EXECUTE FUNCTION app.groups_guard();

-- ---------------------------------------------------------------------------------------------
-- Teaching assignments: what gives a teacher reach to a group, its roster and its students
-- ---------------------------------------------------------------------------------------------

CREATE TABLE teaching_assignments (
    id            uuid PRIMARY KEY,
    school_id     uuid NOT NULL REFERENCES schools (id),
    group_id      uuid NOT NULL,
    staff_id      uuid NOT NULL,
    -- Not before today when created: the repository's rule (research R6).
    starts_on     date NOT NULL,
    -- Exclusive.
    ends_on       date,
    ended_reason  text,
    created_by    uuid NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, group_id) REFERENCES groups (school_id, id),
    FOREIGN KEY (school_id, staff_id) REFERENCES staff (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id),
    CONSTRAINT teaching_assignments_range CHECK (ends_on IS NULL OR ends_on >= starts_on),
    CONSTRAINT teaching_assignments_ended CHECK (ends_on IS NULL OR (ended_reason IS NOT NULL AND btrim(ended_reason) <> '')),
    -- Assignments of one teacher to one group never overlap; several teachers may share a group.
    CONSTRAINT teaching_assignments_no_overlap EXCLUDE USING gist (
        school_id WITH =, group_id WITH =, staff_id WITH =, daterange(starts_on, ends_on) WITH &&)
);
CREATE INDEX teaching_assignments_staff ON teaching_assignments (school_id, staff_id);
CREATE INDEX teaching_assignments_group ON teaching_assignments (school_id, group_id);

SELECT app.enable_tenant_rls('teaching_assignments');
GRANT SELECT, INSERT ON teaching_assignments TO manbitna_app;
GRANT UPDATE (ends_on, ended_reason) ON teaching_assignments TO manbitna_app;

-- The staff stint must be active on the assignment's first day (teacher_inactive). Checked on
-- insert only: ending the stint later ends its assignments with it (app.end_staff).
CREATE FUNCTION app.teaching_assignments_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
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
REVOKE EXECUTE ON FUNCTION app.teaching_assignments_guard() FROM PUBLIC;

CREATE TRIGGER teaching_assignments_guard BEFORE INSERT ON teaching_assignments
    FOR EACH ROW EXECUTE FUNCTION app.teaching_assignments_guard();

-- ---------------------------------------------------------------------------------------------
-- Group enrolments: a student's effective-dated membership of a group
-- ---------------------------------------------------------------------------------------------

CREATE TABLE group_enrolments (
    id                        uuid PRIMARY KEY,
    school_id                 uuid NOT NULL REFERENCES schools (id),
    group_id                  uuid NOT NULL,
    student_id                uuid NOT NULL,
    -- Not before today when created: the repository's rule (research R6).
    starts_on                 date NOT NULL,
    -- Exclusive; set by an end, a transfer or a withdrawal.
    ends_on                   date,
    ended_reason              text,
    -- The membership this one replaced (002 FR-016).
    transferred_from_id       uuid,
    -- Required when the add exceeded the group's capacity and the office chose to proceed.
    capacity_override_reason  text CHECK (capacity_override_reason IS NULL OR btrim(capacity_override_reason) <> ''),
    created_by                uuid NOT NULL,
    created_at                timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, group_id) REFERENCES groups (school_id, id),
    FOREIGN KEY (school_id, student_id) REFERENCES students (school_id, id),
    FOREIGN KEY (school_id, transferred_from_id) REFERENCES group_enrolments (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id),
    CONSTRAINT group_enrolments_range CHECK (ends_on IS NULL OR ends_on >= starts_on),
    CONSTRAINT group_enrolments_ended CHECK (ends_on IS NULL OR (ended_reason IS NOT NULL AND btrim(ended_reason) <> '')),
    CONSTRAINT group_enrolments_not_self CHECK (transferred_from_id IS DISTINCT FROM id),
    -- No overlapping memberships of one student in one group. A student in several groups at once
    -- is several rows (FR-010). An empty period (ends_on = starts_on) overlaps nothing.
    CONSTRAINT group_enrolments_no_overlap EXCLUDE USING gist (
        school_id WITH =, group_id WITH =, student_id WITH =, daterange(starts_on, ends_on) WITH &&)
);
CREATE INDEX group_enrolments_student ON group_enrolments (school_id, student_id, starts_on);
CREATE INDEX group_enrolments_group ON group_enrolments (school_id, group_id);

SELECT app.enable_tenant_rls('group_enrolments');
GRANT SELECT, INSERT ON group_enrolments TO manbitna_app;
GRANT UPDATE (ends_on, ended_reason) ON group_enrolments TO manbitna_app;
