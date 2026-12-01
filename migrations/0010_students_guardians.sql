-- 0010: students, guardians, guardian links, contact numbers, status history, reviewed duplicate
-- pairs and the family access functions (feature 002 T009-T013; data-model.md of 002).
--
-- Numbering: 0009 is left to feature 001. Forward-only.
--
-- Conventions of 001 apply: ENABLE + FORCE row-level security through app.enable_tenant_rls,
-- UNIQUE (school_id, id) on every table that has an id, composite foreign keys that keep a row
-- inside its school, no hard deletes. Date ranges are half-open [starts_on, ends_on): ends_on is
-- the first day the row no longer applies, and a row replaced on the day it began is closed with
-- ends_on = starts_on, an empty range that is never current and overlaps nothing.
--
-- The tables here store dates the application computes in the school's time zone and passes as
-- parameters; none of them defaults to the database's current date.

-- ---------------------------------------------------------------------------------------------
-- Enumerations (data-model.md Enumerations; the import enums belong to the import migration)
-- ---------------------------------------------------------------------------------------------

CREATE TYPE sex_kind AS ENUM ('male', 'female');
CREATE TYPE student_status AS ENUM ('applicant', 'enrolled', 'withdrawn', 'graduated');
CREATE TYPE guardian_relationship AS ENUM (
    'mother', 'father', 'grandmother', 'grandfather', 'aunt', 'uncle', 'sibling', 'legal_guardian', 'other', 'self');
CREATE TYPE contact_language AS ENUM ('ar', 'fr', 'en');
CREATE TYPE verification_document AS ENUM ('id_card', 'family_booklet');
CREATE TYPE duplicate_status AS ENUM ('distinct', 'duplicate_archived');

-- ---------------------------------------------------------------------------------------------
-- Part 1: students and the school-number counter (T009)
-- ---------------------------------------------------------------------------------------------

CREATE TABLE students (
    id             uuid PRIMARY KEY,
    school_id      uuid NOT NULL REFERENCES schools (id),
    person_id      uuid NOT NULL,
    -- The school ID: entered or generated (app.next_school_number). Arabic-Indic digits are folded
    -- to Western digits by the application before the write.
    school_number  text NOT NULL CHECK (school_number ~ '^[A-Za-z0-9._/-]{1,20}$'),
    -- Used only for Arabic wording and group organisation (FR-002).
    sex            sex_kind NOT NULL,
    -- The upper bound (today) and the plausible-age warning belong to the domain rules: a CHECK
    -- cannot read the school's date.
    date_of_birth  date NOT NULL CHECK (date_of_birth >= DATE '1930-01-01'),
    adult_learner  boolean NOT NULL DEFAULT false,
    -- The status today; every change is a row of student_status_changes (research R9).
    status         student_status NOT NULL DEFAULT 'applicant',
    status_since   date NOT NULL,
    created_by     uuid NOT NULL,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    UNIQUE (school_id, person_id),
    UNIQUE (school_id, school_number),
    FOREIGN KEY (school_id, person_id) REFERENCES persons (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id)
);
CREATE INDEX students_status ON students (school_id, status);
CREATE INDEX students_date_of_birth ON students (school_id, date_of_birth);

SELECT app.enable_tenant_rls('students');
GRANT SELECT, INSERT ON students TO manbitna_app;
GRANT UPDATE (school_number, sex, date_of_birth, adult_learner, status, status_since, updated_at)
    ON students TO manbitna_app;

-- One row per school. It has no id, so it has no UNIQUE (school_id, id) (data-model.md Conventions).
CREATE TABLE student_number_counters (
    school_id   uuid PRIMARY KEY REFERENCES schools (id),
    next_value  bigint NOT NULL DEFAULT 1 CHECK (next_value >= 1)
);

SELECT app.enable_tenant_rls('student_number_counters');
GRANT SELECT, INSERT ON student_number_counters TO manbitna_app;
GRANT UPDATE (next_value) ON student_number_counters TO manbitna_app;

-- The next generated school ID of the caller's school, skipping any value an entered ID already
-- took (research R8). SECURITY INVOKER: row-level security applies, so a school id other than the
-- caller's is refused by the policy. The counter row is locked by the upsert, so two concurrent
-- callers receive different values.
CREATE FUNCTION app.next_school_number(p_school_id uuid) RETURNS text
    LANGUAGE plpgsql
    AS $$
DECLARE
    v_value bigint;
BEGIN
    LOOP
        INSERT INTO public.student_number_counters AS c (school_id, next_value)
        VALUES (p_school_id, 2)
        ON CONFLICT (school_id) DO UPDATE SET next_value = c.next_value + 1
        RETURNING c.next_value - 1 INTO v_value;
        EXIT WHEN NOT EXISTS (
            SELECT FROM public.students s
             WHERE s.school_id = p_school_id AND s.school_number = v_value::text);
    END LOOP;
    RETURN v_value::text;
END
$$;
REVOKE EXECUTE ON FUNCTION app.next_school_number(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.next_school_number(uuid) TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- Part 2: guardians and contact numbers (T010)
-- ---------------------------------------------------------------------------------------------

CREATE TABLE guardians (
    id                              uuid PRIMARY KEY,
    school_id                       uuid NOT NULL REFERENCES schools (id),
    person_id                       uuid NOT NULL,
    contact_language                contact_language NOT NULL DEFAULT 'ar',
    -- The desk check of the guardian's identity: who, when and the document kind. Never the
    -- document number (research R4). The three columns are set together or not at all.
    identity_verified_at            timestamptz,
    identity_verified_by            uuid,
    identity_verification_document  verification_document,
    created_by                      uuid NOT NULL,
    created_at                      timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    UNIQUE (school_id, person_id),
    FOREIGN KEY (school_id, person_id) REFERENCES persons (school_id, id),
    FOREIGN KEY (school_id, identity_verified_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id),
    CONSTRAINT guardians_verification_together CHECK (
        (identity_verified_at IS NULL) = (identity_verified_by IS NULL)
        AND (identity_verified_at IS NULL) = (identity_verification_document IS NULL))
);

SELECT app.enable_tenant_rls('guardians');
GRANT SELECT, INSERT ON guardians TO manbitna_app;
GRANT UPDATE (contact_language, identity_verified_at, identity_verified_by, identity_verification_document)
    ON guardians TO manbitna_app;

-- A person's registered phone number, as a history of rows (research R3). Keyed by person, so a
-- guardian's number, an adult learner's own number and feature 003's staff numbers share the table.
-- schools.phone_region is created by 001 (0002) and only read by the application.
CREATE TABLE contact_numbers (
    id                     uuid PRIMARY KEY,
    school_id              uuid NOT NULL REFERENCES schools (id),
    person_id              uuid NOT NULL,
    number_e164            text NOT NULL CHECK (number_e164 ~ '^\+[1-9][0-9]{7,14}$'),
    starts_on              date NOT NULL,
    -- Exclusive; set when the number is replaced. ends_on = starts_on is an empty period.
    ends_on                date,
    ended_reason           text,
    verified_at            timestamptz,
    verified_by            uuid,
    verification_document  verification_document,
    created_by             uuid NOT NULL,
    created_at             timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, person_id) REFERENCES persons (school_id, id),
    FOREIGN KEY (school_id, verified_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id),
    CONSTRAINT contact_numbers_range CHECK (ends_on IS NULL OR ends_on >= starts_on),
    CONSTRAINT contact_numbers_ended CHECK (ends_on IS NULL OR (ended_reason IS NOT NULL AND btrim(ended_reason) <> '')),
    CONSTRAINT contact_numbers_verification_together CHECK (
        (verified_at IS NULL) = (verified_by IS NULL)
        AND (verified_at IS NULL) = (verification_document IS NULL)),
    -- One current number per person (pilot simplicity). daterange(d, d) is empty and overlaps nothing.
    CONSTRAINT contact_numbers_one_current EXCLUDE USING gist (
        school_id WITH =, person_id WITH =, daterange(starts_on, ends_on) WITH &&)
);
CREATE INDEX contact_numbers_lookup ON contact_numbers (school_id, number_e164);

SELECT app.enable_tenant_rls('contact_numbers');
GRANT SELECT, INSERT ON contact_numbers TO manbitna_app;
GRANT UPDATE (ends_on, ended_reason, verified_at, verified_by, verification_document)
    ON contact_numbers TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- Part 3: guardian links (T011)
-- ---------------------------------------------------------------------------------------------

-- One period of the relationship between one guardian and one student (research R2). A change from
-- a date ends the current row and inserts the next; the flags of a period never change in place.
CREATE TABLE guardian_links (
    id                     uuid PRIMARY KEY,
    school_id              uuid NOT NULL REFERENCES schools (id),
    guardian_id            uuid NOT NULL,
    student_id             uuid NOT NULL,
    relationship           guardian_relationship NOT NULL,
    priority               smallint NOT NULL CHECK (priority >= 1),
    receives_attendance    boolean NOT NULL DEFAULT true,
    can_see_charges        boolean NOT NULL DEFAULT false,
    is_payer               boolean NOT NULL DEFAULT false,
    starts_on              date NOT NULL,
    ends_on                date,
    reason                 text NOT NULL CHECK (char_length(btrim(reason)) >= 3),
    ended_reason           text,
    verified_at            timestamptz,
    verified_by            uuid,
    verification_document  verification_document,
    created_by             uuid NOT NULL,
    created_at             timestamptz NOT NULL DEFAULT now(),
    ended_by               uuid,
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, guardian_id) REFERENCES guardians (school_id, id),
    FOREIGN KEY (school_id, student_id) REFERENCES students (school_id, id),
    FOREIGN KEY (school_id, verified_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, ended_by) REFERENCES memberships (school_id, id),
    CONSTRAINT guardian_links_range CHECK (ends_on IS NULL OR ends_on >= starts_on),
    CONSTRAINT guardian_links_ended CHECK (ends_on IS NULL OR (ended_reason IS NOT NULL AND btrim(ended_reason) <> '')),
    CONSTRAINT guardian_links_verification_together CHECK (
        (verified_at IS NULL) = (verified_by IS NULL)
        AND (verified_at IS NULL) = (verification_document IS NULL)),
    -- Periods of one guardian and one student never overlap; an empty period overlaps nothing.
    CONSTRAINT guardian_links_no_overlap EXCLUDE USING gist (
        school_id WITH =, guardian_id WITH =, student_id WITH =, daterange(starts_on, ends_on) WITH &&)
);
CREATE INDEX guardian_links_student ON guardian_links (school_id, student_id, starts_on);
CREATE INDEX guardian_links_guardian ON guardian_links (school_id, guardian_id);

SELECT app.enable_tenant_rls('guardian_links');
GRANT SELECT, INSERT ON guardian_links TO manbitna_app;
GRANT UPDATE (ends_on, ended_reason, ended_by, verified_at, verified_by, verification_document)
    ON guardian_links TO manbitna_app;

-- `self` is accepted only when the guardian's person is the student's person (research R12).
-- Deferred, so the guardian, the student and the link may be written in any order of one
-- transaction. SECURITY INVOKER: it reads the two rows under the caller's row-level security.
CREATE FUNCTION app.check_self_link() RETURNS trigger
    LANGUAGE plpgsql
    AS $$
BEGIN
    IF NEW.relationship = 'self' AND NOT EXISTS (
        SELECT FROM public.guardians g
          JOIN public.students s ON s.school_id = g.school_id AND s.person_id = g.person_id
         WHERE g.school_id = NEW.school_id AND g.id = NEW.guardian_id AND s.id = NEW.student_id) THEN
        RAISE EXCEPTION 'the relationship `self` needs the guardian to be the student''s own person'
            USING ERRCODE = '23514', CONSTRAINT = 'guardian_links_self_is_the_student';
    END IF;
    RETURN NULL;
END
$$;
REVOKE EXECUTE ON FUNCTION app.check_self_link() FROM PUBLIC;

CREATE CONSTRAINT TRIGGER guardian_links_self_is_the_student
    AFTER INSERT OR UPDATE ON guardian_links
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION app.check_self_link();

-- ---------------------------------------------------------------------------------------------
-- Part 4: status history and reviewed duplicate pairs (T012)
-- ---------------------------------------------------------------------------------------------

-- Rejects UPDATE, DELETE and TRUNCATE on an append-only table (the pattern of audit_events).
CREATE FUNCTION app.reject_append_only_change() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    RAISE EXCEPTION '% is append-only: % is not allowed', TG_TABLE_NAME, TG_OP
        USING ERRCODE = '42501', HINT = 'Record a correction as a new row.';
END
$$;
REVOKE EXECUTE ON FUNCTION app.reject_append_only_change() FROM PUBLIC;

CREATE TABLE student_status_changes (
    id            uuid PRIMARY KEY,
    school_id     uuid NOT NULL REFERENCES schools (id),
    student_id    uuid NOT NULL,
    -- NULL for the first row of a student.
    from_status   student_status,
    to_status     student_status NOT NULL,
    -- Not in the future and not before the previous row's effective_on: enforced by the domain
    -- rules, which know the school's date.
    effective_on  date NOT NULL,
    reason        text NOT NULL CHECK (char_length(btrim(reason)) >= 3),
    changed_by    uuid NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, student_id) REFERENCES students (school_id, id),
    FOREIGN KEY (school_id, changed_by) REFERENCES memberships (school_id, id),
    CONSTRAINT student_status_changes_moves CHECK (from_status IS NULL OR from_status <> to_status)
);
CREATE INDEX student_status_changes_student ON student_status_changes (school_id, student_id, effective_on);

CREATE TRIGGER student_status_changes_append_only BEFORE UPDATE OR DELETE ON student_status_changes
    FOR EACH ROW EXECUTE FUNCTION app.reject_append_only_change();
CREATE TRIGGER student_status_changes_no_truncate BEFORE TRUNCATE ON student_status_changes
    FOR EACH STATEMENT EXECUTE FUNCTION app.reject_append_only_change();

SELECT app.enable_tenant_rls('student_status_changes');
GRANT SELECT, INSERT ON student_status_changes TO manbitna_app;

-- Each change to `enrolled` paired with the next change away from it (research R9). A student who
-- returns gets a new period on the same row. SECURITY INVOKER, so the row-level security of
-- student_status_changes applies to whoever reads the view.
CREATE VIEW student_enrolment_periods WITH (security_invoker = true) AS
SELECT e.school_id,
       e.student_id,
       e.effective_on AS started_on,
       n.effective_on AS ended_on,
       n.to_status    AS end_status
  FROM student_status_changes e
  LEFT JOIN LATERAL (
        SELECT c.effective_on, c.to_status
          FROM student_status_changes c
         WHERE c.school_id = e.school_id AND c.student_id = e.student_id
           AND c.to_status <> 'enrolled'
           AND (c.effective_on, c.created_at, c.id) > (e.effective_on, e.created_at, e.id)
         ORDER BY c.effective_on, c.created_at, c.id
         LIMIT 1) n ON true
 WHERE e.to_status = 'enrolled';
GRANT SELECT ON student_enrolment_periods TO manbitna_app;

-- A reviewed pair of students (research R7). Unreviewed pairs are computed, not stored.
CREATE TABLE duplicate_candidates (
    id            uuid PRIMARY KEY,
    school_id     uuid NOT NULL REFERENCES schools (id),
    student_a_id  uuid NOT NULL,
    student_b_id  uuid NOT NULL,
    basis         text NOT NULL CHECK (basis IN ('name_dob', 'similar_name_dob')),
    detected_via  text NOT NULL CHECK (detected_via IN ('enrolment', 'import', 'scan')),
    status        duplicate_status NOT NULL,
    -- From a confirmation at enrolment or import the server writes the fixed code
    -- `confirmed_distinct_at_enrolment` or `confirmed_distinct_at_import`; from the review page,
    -- the office's reason of at least 3 characters.
    reason        text NOT NULL CHECK (char_length(btrim(reason)) >= 3),
    resolved_by   uuid NOT NULL,
    resolved_at   timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    UNIQUE (school_id, student_a_id, student_b_id),
    FOREIGN KEY (school_id, student_a_id) REFERENCES students (school_id, id),
    FOREIGN KEY (school_id, student_b_id) REFERENCES students (school_id, id),
    FOREIGN KEY (school_id, resolved_by) REFERENCES memberships (school_id, id),
    CONSTRAINT duplicate_candidates_ordered CHECK (student_a_id < student_b_id)
);

SELECT app.enable_tenant_rls('duplicate_candidates');
GRANT SELECT, INSERT ON duplicate_candidates TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- Part 5: access functions (T013). All SECURITY INVOKER: row-level security applies, and the
-- request context comes from the unforgeable readers of 0008, never from a setting.
-- ---------------------------------------------------------------------------------------------

-- The students a guardian person is linked to on a date: starts_on <= D AND (ends_on IS NULL OR D < ends_on).
CREATE FUNCTION app.guardian_student_ids(p_person_id uuid, p_on date) RETURNS SETOF uuid
    LANGUAGE sql STABLE
    AS $$
        SELECT DISTINCT l.student_id
          FROM public.guardian_links l
          JOIN public.guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id
         WHERE l.school_id = (SELECT app.current_school_id())
           AND g.person_id = p_person_id
           AND l.starts_on <= p_on
           AND (l.ends_on IS NULL OR p_on < l.ends_on)
    $$;
REVOKE EXECUTE ON FUNCTION app.guardian_student_ids(uuid, date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.guardian_student_ids(uuid, date) TO manbitna_app;

-- STUB. The students a teacher membership may see. Returns no row for anyone until feature 003
-- replaces it (CREATE OR REPLACE) with teaching-assignment reach; 004 extends it with cover reach
-- for the covered session only.
CREATE FUNCTION app.student_ids_in_reach(p_membership_id uuid, p_on date) RETURNS SETOF uuid
    LANGUAGE sql STABLE
    AS $$ SELECT s.id FROM public.students s WHERE false $$;
REVOKE EXECUTE ON FUNCTION app.student_ids_in_reach(uuid, date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.student_ids_in_reach(uuid, date) TO manbitna_app;

-- The only way a callable number leaves the database. The number current on p_on of the person, and
-- only for the person themselves or for a school member (not a student or guardian role) who holds an
-- active contact_visibility grant. The grants are those of the request context, which
-- app.begin_request filled from unrevoked, unexpired grants. Reach to the student or guardian is
-- checked by the calling query.
CREATE FUNCTION app.reveal_contact_number(p_person_id uuid, p_on date)
    RETURNS TABLE (contact_number_id uuid, number_e164 text, verified_at timestamptz)
    LANGUAGE sql STABLE
    AS $$
        SELECT n.id, n.number_e164, n.verified_at
          FROM public.contact_numbers n
         WHERE n.school_id = (SELECT app.current_school_id())
           AND n.person_id = p_person_id
           AND n.starts_on <= p_on
           AND (n.ends_on IS NULL OR p_on < n.ends_on)
           AND (
                p_person_id = (SELECT app.current_person_id())
                OR ((SELECT app.current_actor_kind()) = 'user'
                    AND (SELECT app.current_actor_role()) NOT IN ('student', 'guardian')
                    AND 'contact_visibility' = ANY (coalesce((SELECT app.current_permissions()), ARRAY[]::text[])))
           )
    $$;
REVOKE EXECUTE ON FUNCTION app.reveal_contact_number(uuid, date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.reveal_contact_number(uuid, date) TO manbitna_app;
