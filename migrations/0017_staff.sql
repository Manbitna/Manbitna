-- 0017: staff and their weekly availability (feature 003 T010; data-model.md of 003 "Staff member",
-- "Staff availability"). Forward-only. Conventions of 0015 apply.
--
-- There is no compensation column anywhere in this feature (FR-007): pay lives in feature 007, which
-- references staff (school_id, id). A staff member's phone number is a row of 002's person-keyed
-- contact_numbers, read only through app.reveal_contact_number; 003 has no contact table.

-- One stint of work for the school. A returning person gets a new row (research R6), so earlier
-- assignments and sessions keep pointing at the earlier stint.
CREATE TABLE staff (
    id            uuid PRIMARY KEY,
    school_id     uuid NOT NULL REFERENCES schools (id),
    person_id     uuid NOT NULL,
    kind          staff_kind NOT NULL,
    -- The school's label for the job, shown as entered.
    title         text CHECK (title IS NULL OR btrim(title) <> ''),
    starts_on     date NOT NULL,
    -- Exclusive. Required for occasional and external staff (FR-006: limited active dates).
    ends_on       date,
    ended_reason  text,
    created_by    uuid NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, person_id) REFERENCES persons (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id),
    -- ends_on = starts_on is an empty stint (kept for history); daterange(d, d) overlaps nothing.
    CONSTRAINT staff_range CHECK (ends_on IS NULL OR ends_on >= starts_on),
    CONSTRAINT staff_ended CHECK (ends_on IS NULL OR (ended_reason IS NOT NULL AND btrim(ended_reason) <> '')),
    CONSTRAINT staff_limited_dates CHECK (kind = 'regular' OR ends_on IS NOT NULL),
    -- Two stints of one person never overlap.
    CONSTRAINT staff_no_overlap EXCLUDE USING gist (
        school_id WITH =, person_id WITH =, daterange(starts_on, ends_on) WITH &&)
);
CREATE INDEX staff_person ON staff (school_id, person_id);

SELECT app.enable_tenant_rls('staff');
GRANT SELECT, INSERT ON staff TO manbitna_app;
-- The start is never rewritten. Ending a stint (app.end_staff) sets ends_on and ended_reason.
GRANT UPDATE (kind, title, ends_on, ended_reason) ON staff TO manbitna_app;

-- Weekly windows in which a staff member can teach. No row means "not declared" and gives no warning.
-- Replacing the weekly set marks the old windows removed; rows are never deleted.
CREATE TABLE staff_availability (
    id          uuid PRIMARY KEY,
    school_id   uuid NOT NULL REFERENCES schools (id),
    staff_id    uuid NOT NULL,
    weekday     smallint NOT NULL CHECK (weekday BETWEEN 1 AND 7),
    start_time  time NOT NULL,
    end_time    time NOT NULL,
    removed_at  timestamptz,
    created_by  uuid NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, staff_id) REFERENCES staff (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id),
    CONSTRAINT staff_availability_times CHECK (start_time < end_time),
    -- Windows of one staff member on one weekday do not overlap.
    CONSTRAINT staff_availability_no_overlap EXCLUDE USING gist (
        school_id WITH =, staff_id WITH =, weekday WITH =, timerange(start_time, end_time) WITH &&)
        WHERE (removed_at IS NULL)
);
CREATE INDEX staff_availability_staff ON staff_availability (school_id, staff_id);

SELECT app.enable_tenant_rls('staff_availability');
GRANT SELECT, INSERT ON staff_availability TO manbitna_app;
GRANT UPDATE (removed_at) ON staff_availability TO manbitna_app;
