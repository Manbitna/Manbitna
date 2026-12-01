-- 0028: teacher absence, cover and student attendance (feature 004 T016-T028; data-model.md of 004).
-- Forward-only. Conventions of 0015 and 0020 apply: ENABLE + FORCE row-level security through
-- app.enable_tenant_rls, UNIQUE (school_id, id) and composite foreign keys on every table that has an id,
-- no hard deletes, half-open date ranges [starts_on, ends_on).
--
-- One file, four parts, in the order tasks.md names them:
--   part 1  attendance settings, mode periods and the cover coordinator   (T016 to T018)
--   part 2  absences, cover decisions and assignments, the replaced view  (T019 to T022)
--   part 3  registers, marks, corrections, receipts and the effective view (T023 to T026)
--   part 4  family contact attempts and the events outbox                 (T027, T028)
-- (tasks.md plans four files; the number range left for this feature is one, so they share this file.)
--
-- What this feature adds, and what it never does:
--   * no DELETE is granted to manbitna_app on any table here. The only deletion is the daily purge of
--     register receipts, app.purge_register_syncs(), SECURITY DEFINER and limited to the current school;
--   * the immutable tables are protected three ways: column-level UPDATE grants, a guard trigger, and the
--     immutability suite (tests/access/tests/attendance_immutability.rs);
--   * every guard or append-only trigger function starts with the app.in_maintenance(<school>) bypass of
--     0027 (feature 010's copy and erase of a whole school), and nothing else decides before it;
--   * every new function is revoked from PUBLIC; only those the application calls are granted to
--     manbitna_app, and each of those is in access_tests::APP_CALLABLE_FUNCTIONS;
--   * no column, key, view or function here refers to a pay or tuition table (FR-003): absence and cover
--     are evidence for feature 007, through absence_evidence_v and cover_given_v.
--
-- School-local dates: register_date, session_date and starts_on are the school's calendar days; the
-- correction window and the daily cutoff are evaluated in schools.timezone.

-- ---------------------------------------------------------------------------------------------
-- Enumerations (data-model.md "Enumerations")
-- ---------------------------------------------------------------------------------------------

CREATE TYPE attendance_mark AS ENUM ('present', 'absent', 'late', 'excused');
CREATE TYPE register_status AS ENUM ('in_progress', 'submitted');
CREATE TYPE register_scope AS ENUM ('session', 'day');
CREATE TYPE release_policy AS ENUM ('on_submission', 'office_review');
CREATE TYPE release_kind AS ENUM ('automatic', 'manual');
CREATE TYPE absence_status AS ENUM ('reported', 'confirmed', 'withdrawn');
CREATE TYPE cover_decision_kind AS ENUM ('assigned', 'cancelled', 'uncovered');
CREATE TYPE cover_end_cause AS ENUM ('replaced', 'absence_withdrawn', 'absence_amended');
CREATE TYPE override_flag AS ENUM ('busy', 'outside_availability');
CREATE TYPE contact_purpose AS ENUM ('absence_follow_up', 'other');
CREATE TYPE contact_outcome AS ENUM ('reached', 'no_answer', 'wrong_number', 'left_message');
CREATE TYPE outbox_kind AS ENUM (
    'absence.reported', 'absence.confirmed', 'absence.withdrawn', 'cover.decided', 'register.reminder',
    'attendance.visible');

-- =============================================================================================
-- PART 1: attendance settings, mode periods, the cover coordinator (T016 to T018)
-- =============================================================================================

-- One row per school, made with defaults by the trigger on `schools` below (and by this migration for
-- the schools that exist). Edited by the director or an administrator and audited as
-- `attendance_settings.updated`.
CREATE TABLE attendance_settings (
    school_id                        uuid PRIMARY KEY REFERENCES schools (id),
    release_policy                   release_policy NOT NULL DEFAULT 'on_submission',
    -- 0 to 5 teaching days after the session date (the window closes at the end of the N-th one).
    correction_window_teaching_days  smallint NOT NULL DEFAULT 1
        CONSTRAINT attendance_settings_window CHECK (correction_window_teaching_days BETWEEN 0 AND 5),
    -- Daily mode: a register is due at this local time.
    daily_cutoff_time                time NOT NULL DEFAULT TIME '10:00',
    -- Per-session mode: due at the session end plus this.
    session_grace_minutes            smallint NOT NULL DEFAULT 15
        CONSTRAINT attendance_settings_grace CHECK (session_grace_minutes BETWEEN 0 AND 240),
    -- The director is always allowed (FR-025); the teacher's own first mark may be `excused` freely.
    excuse_conversion_roles          role[] NOT NULL DEFAULT ARRAY['administrator']::role[]
        CONSTRAINT attendance_settings_excuse_roles CHECK (excuse_conversion_roles <@ ARRAY['administrator', 'teacher']::role[]),
    -- Optional per-school wording of the four marks (FR-013): only those four keys, each a string of 1 to
    -- 24 characters. The marks themselves never change meaning.
    mark_labels                      jsonb
        CONSTRAINT attendance_settings_mark_labels CHECK (
            mark_labels IS NULL
            OR (jsonb_typeof(mark_labels) = 'object'
                AND NOT jsonb_path_exists(mark_labels,
                    '$.keyvalue() ? (@.key != "present" && @.key != "absent" && @.key != "late" && @.key != "excused")')
                AND NOT jsonb_path_exists(mark_labels,
                    '$.* ? (@.type() != "string" || @ like_regex "^\\s*$" || @ like_regex "^.{25,}$")'))),
    updated_at                       timestamptz NOT NULL DEFAULT now(),
    updated_by                       uuid,
    FOREIGN KEY (school_id, updated_by) REFERENCES memberships (school_id, id)
);

SELECT app.enable_tenant_rls('attendance_settings');
-- The row is made by the trigger below, never by the application.
GRANT SELECT ON attendance_settings TO manbitna_app;
GRANT UPDATE (release_policy, correction_window_teaching_days, daily_cutoff_time, session_grace_minutes,
              excuse_conversion_roles, mark_labels, updated_at, updated_by)
    ON attendance_settings TO manbitna_app;
-- Defence in depth for the policy crate (ManageAttendanceSettings): the role of the request context is
-- unforgeable (0008), so only the director and an administrator write the settings.
CREATE POLICY settings_office_only ON attendance_settings AS RESTRICTIVE FOR UPDATE TO manbitna_app
    USING (app.current_actor_role() IN ('director', 'administrator'))
    WITH CHECK (app.current_actor_role() IN ('director', 'administrator'));

-- The attendance mode in force on a date (research R14). 001's schools.attendance_mode is the mode
-- today; a change takes effect the next school-local day, so earlier dates keep their expectation.
CREATE TABLE attendance_mode_periods (
    id          uuid PRIMARY KEY,
    school_id   uuid NOT NULL REFERENCES schools (id),
    mode        attendance_mode NOT NULL,
    starts_on   date NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    UNIQUE (school_id, starts_on)
);

SELECT app.enable_tenant_rls('attendance_mode_periods');
-- Written only by the trigger on `schools`.
GRANT SELECT ON attendance_mode_periods TO manbitna_app;

-- The trigger of both tables above. SECURITY DEFINER: the application role writes neither table, and
-- a settings change on `schools` must still record the period. It runs for the school of the row it is
-- fired for and nothing else. Inside a maintenance window (the demo's copy of a school) it stands
-- aside: the copy carries the template's rows itself.
CREATE FUNCTION app.schools_attendance_trigger() RETURNS trigger
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF app.in_maintenance(NEW.id) THEN
        RETURN NEW;
    END IF;
    IF TG_OP = 'INSERT' THEN
        INSERT INTO public.attendance_settings (school_id) VALUES (NEW.id) ON CONFLICT DO NOTHING;
        INSERT INTO public.attendance_mode_periods (id, school_id, mode, starts_on)
        VALUES (app.uuid_v7(), NEW.id, NEW.attendance_mode, DATE '0001-01-01')
        ON CONFLICT DO NOTHING;
    ELSE
        -- The next school-local day, so that today's expectations never shift. A second change the same
        -- day replaces the pending period.
        INSERT INTO public.attendance_mode_periods (id, school_id, mode, starts_on)
        VALUES (app.uuid_v7(), NEW.id, NEW.attendance_mode, (now() AT TIME ZONE NEW.timezone)::date + 1)
        ON CONFLICT (school_id, starts_on) DO UPDATE SET mode = EXCLUDED.mode;
    END IF;
    RETURN NEW;
END
$$;
REVOKE EXECUTE ON FUNCTION app.schools_attendance_trigger() FROM PUBLIC;

CREATE TRIGGER schools_attendance_insert AFTER INSERT ON schools
    FOR EACH ROW EXECUTE FUNCTION app.schools_attendance_trigger();
CREATE TRIGGER schools_attendance_mode AFTER UPDATE OF attendance_mode ON schools
    FOR EACH ROW WHEN (NEW.attendance_mode IS DISTINCT FROM OLD.attendance_mode)
    EXECUTE FUNCTION app.schools_attendance_trigger();

-- The schools that exist: defaults, and one period from the beginning of time in their current mode.
INSERT INTO attendance_settings (school_id) SELECT id FROM schools ON CONFLICT DO NOTHING;
INSERT INTO attendance_mode_periods (id, school_id, mode, starts_on)
SELECT app.uuid_v7(), s.id, s.attendance_mode, DATE '0001-01-01' FROM schools s ON CONFLICT DO NOTHING;

-- The mode in force on a date: the latest period that has started. SECURITY INVOKER (RLS applies), so
-- another school's id answers NULL.
CREATE FUNCTION app.mode_on(p_school_id uuid, p_on date) RETURNS public.attendance_mode
    LANGUAGE sql STABLE
    AS $$
        SELECT p.mode FROM public.attendance_mode_periods p
         WHERE p.school_id = p_school_id AND p.starts_on <= p_on
         ORDER BY p.starts_on DESC
         LIMIT 1
    $$;
REVOKE EXECUTE ON FUNCTION app.mode_on(uuid, date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.mode_on(uuid, date) TO manbitna_app;

-- The designation of the cover coordinator (research R10): one membership, for a period, who gets the
-- cover desk and nothing else. Set by the director or an administrator, with a reason when it ends.
CREATE TABLE cover_coordinators (
    id             uuid PRIMARY KEY,
    school_id      uuid NOT NULL REFERENCES schools (id),
    membership_id  uuid NOT NULL,
    starts_on      date NOT NULL,
    -- Exclusive; set when the coordinator is replaced or the designation ends.
    ends_on        date,
    designated_by  uuid NOT NULL,
    ended_by       uuid,
    ended_reason   text,
    created_at     timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, designated_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, ended_by) REFERENCES memberships (school_id, id),
    CONSTRAINT cover_coordinators_range CHECK (ends_on IS NULL OR ends_on >= starts_on),
    CONSTRAINT cover_coordinators_ended CHECK (
        (ends_on IS NULL) = (ended_by IS NULL)
        AND (ends_on IS NULL OR (ended_reason IS NOT NULL AND btrim(ended_reason) <> ''))),
    -- The periods never overlap: daterange(d, d) is empty and overlaps nothing.
    CONSTRAINT cover_coordinators_no_overlap EXCLUDE USING gist (
        school_id WITH =, daterange(starts_on, ends_on) WITH &&)
);
-- At most one open designation per school.
CREATE UNIQUE INDEX cover_coordinators_one_open ON cover_coordinators (school_id) WHERE ends_on IS NULL;
CREATE INDEX cover_coordinators_membership ON cover_coordinators (school_id, membership_id);

SELECT app.enable_tenant_rls('cover_coordinators');
GRANT SELECT, INSERT ON cover_coordinators TO manbitna_app;
GRANT UPDATE (ends_on, ended_by, ended_reason) ON cover_coordinators TO manbitna_app;
CREATE POLICY cover_coordinators_office_insert ON cover_coordinators AS RESTRICTIVE FOR INSERT TO manbitna_app
    WITH CHECK (app.current_actor_role() IN ('director', 'administrator'));
CREATE POLICY cover_coordinators_office_update ON cover_coordinators AS RESTRICTIVE FOR UPDATE TO manbitna_app
    USING (app.current_actor_role() IN ('director', 'administrator'))
    WITH CHECK (app.current_actor_role() IN ('director', 'administrator'));

-- The member is active staff (any role except guardian and student), designated by the director or an
-- administrator; a designation ends once, from open. SECURITY INVOKER: RLS applies to what it reads.
CREATE FUNCTION app.cover_coordinators_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
DECLARE
    v_school uuid := CASE WHEN TG_OP = 'DELETE' THEN OLD.school_id ELSE NEW.school_id END;
BEGIN
    IF app.in_maintenance(v_school) THEN
        RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
    END IF;
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'a cover coordinator designation is never deleted'
            USING ERRCODE = '42501', CONSTRAINT = 'cover_coordinators_no_delete';
    ELSIF TG_OP = 'INSERT' THEN
        IF NOT EXISTS (SELECT FROM public.memberships m
                        WHERE m.school_id = NEW.school_id AND m.id = NEW.membership_id
                          AND m.status = 'active' AND m.role NOT IN ('guardian', 'student')) THEN
            RAISE EXCEPTION 'the cover coordinator must be an active member of staff'
                USING ERRCODE = '23514', CONSTRAINT = 'cover_coordinators_member_is_staff';
        END IF;
        IF NOT EXISTS (SELECT FROM public.memberships m
                        WHERE m.school_id = NEW.school_id AND m.id = NEW.designated_by
                          AND m.role IN ('director', 'administrator')) THEN
            RAISE EXCEPTION 'the cover coordinator is designated by the director or an administrator'
                USING ERRCODE = '23514', CONSTRAINT = 'cover_coordinators_designated_by_office';
        END IF;
    ELSE
        IF OLD.ends_on IS NOT NULL
           OR NEW.membership_id IS DISTINCT FROM OLD.membership_id OR NEW.starts_on IS DISTINCT FROM OLD.starts_on
           OR NEW.designated_by IS DISTINCT FROM OLD.designated_by OR NEW.school_id IS DISTINCT FROM OLD.school_id
           OR NEW.id IS DISTINCT FROM OLD.id THEN
            RAISE EXCEPTION 'a designation only ends, and only once'
                USING ERRCODE = '23514', CONSTRAINT = 'cover_coordinators_frozen';
        END IF;
    END IF;
    RETURN NEW;
END
$$;
REVOKE EXECUTE ON FUNCTION app.cover_coordinators_guard() FROM PUBLIC;
CREATE TRIGGER cover_coordinators_guard BEFORE INSERT OR UPDATE OR DELETE ON cover_coordinators
    FOR EACH ROW EXECUTE FUNCTION app.cover_coordinators_guard();

-- =============================================================================================
-- PART 2: absences, cover decisions and assignments, the replaced view (T019 to T022)
-- =============================================================================================

-- A teacher's absence (US1). Evidence only: no column or key reaches a pay table (FR-003).
CREATE TABLE teacher_absences (
    id                   uuid PRIMARY KEY,
    school_id            uuid NOT NULL REFERENCES schools (id),
    staff_id             uuid NOT NULL,
    starts_at            timestamptz NOT NULL,
    ends_at              timestamptz NOT NULL,
    -- Optional (FR-001), with a hint in the form not to write health details.
    reason               text CONSTRAINT teacher_absences_reason CHECK (reason IS NULL OR char_length(reason) <= 280),
    status               absence_status NOT NULL DEFAULT 'reported',
    -- The reporter: the teacher, or the office on the teacher's behalf.
    reported_by          uuid NOT NULL,
    reported_at          timestamptz NOT NULL DEFAULT now(),
    on_behalf            boolean NOT NULL DEFAULT false,
    -- True when reported_at is after starts_at at the moment of the report. A fact of the report, so it
    -- stays when the times of a still `reported` absence are corrected.
    entered_after_start  boolean NOT NULL DEFAULT false,
    late_reason          text CONSTRAINT teacher_absences_late_reason_length CHECK (late_reason IS NULL OR char_length(late_reason) <= 280),
    confirmed_by         uuid,
    confirmed_at         timestamptz,
    withdrawn_by         uuid,
    withdrawn_at         timestamptz,
    withdrawn_reason     text CONSTRAINT teacher_absences_withdrawn_reason_length CHECK (withdrawn_reason IS NULL OR char_length(withdrawn_reason) <= 280),
    -- Set on the replacement an amendment creates.
    replaces_absence_id  uuid,
    created_at           timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, staff_id) REFERENCES staff (school_id, id),
    FOREIGN KEY (school_id, reported_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, confirmed_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, withdrawn_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, replaces_absence_id) REFERENCES teacher_absences (school_id, id),
    CONSTRAINT teacher_absences_times CHECK (ends_at > starts_at),
    CONSTRAINT teacher_absences_max_length CHECK (ends_at <= starts_at + interval '60 days'),
    -- The office enters an absence that already began: it says why it is late (FR-011).
    CONSTRAINT teacher_absences_late_reason CHECK (
        NOT (on_behalf AND entered_after_start) OR (late_reason IS NOT NULL AND btrim(late_reason) <> '')),
    CONSTRAINT teacher_absences_confirmation CHECK (
        (confirmed_by IS NULL) = (confirmed_at IS NULL)
        AND (status <> 'confirmed' OR (confirmed_at IS NOT NULL AND withdrawn_at IS NULL))
        AND (status <> 'reported' OR (confirmed_at IS NULL AND withdrawn_at IS NULL))),
    CONSTRAINT teacher_absences_withdrawal CHECK (
        CASE WHEN status = 'withdrawn'
             THEN withdrawn_by IS NOT NULL AND withdrawn_at IS NOT NULL
                  AND withdrawn_reason IS NOT NULL AND btrim(withdrawn_reason) <> ''
             ELSE withdrawn_by IS NULL AND withdrawn_at IS NULL AND withdrawn_reason IS NULL END),
    -- A person is absent once at a time. An amendment withdraws the old absence before it inserts its
    -- replacement (the constraint is immediate), and an overlapping report is refused with the existing id.
    CONSTRAINT teacher_absences_no_overlap EXCLUDE USING gist (
        school_id WITH =, staff_id WITH =, tstzrange(starts_at, ends_at) WITH &&)
        WHERE (status <> 'withdrawn')
);
CREATE INDEX teacher_absences_staff ON teacher_absences (school_id, staff_id, starts_at);

SELECT app.enable_tenant_rls('teacher_absences');
GRANT SELECT, INSERT ON teacher_absences TO manbitna_app;
GRANT UPDATE (starts_at, ends_at, reason, status, confirmed_by, confirmed_at, withdrawn_by, withdrawn_at, withdrawn_reason)
    ON teacher_absences TO manbitna_app;

-- The state machine of an absence, for every path to the table:
--   reported --confirm--> confirmed --withdraw (reason)--> withdrawn; reported --withdraw--> withdrawn
--   a replacement made by an amendment is created `confirmed`; every other absence is created `reported`;
--   the times and the reason change only while `reported`; the facts of the report never change.
CREATE FUNCTION app.teacher_absences_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
DECLARE
    v_school uuid := CASE WHEN TG_OP = 'DELETE' THEN OLD.school_id ELSE NEW.school_id END;
BEGIN
    IF app.in_maintenance(v_school) THEN
        RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
    END IF;
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'an absence is never deleted: withdraw it with a reason'
            USING ERRCODE = '42501', CONSTRAINT = 'teacher_absences_no_delete';
    ELSIF TG_OP = 'INSERT' THEN
        IF NEW.status = 'withdrawn' OR (NEW.status = 'confirmed' AND NEW.replaces_absence_id IS NULL) THEN
            RAISE EXCEPTION 'an absence is created reported, or confirmed when it replaces another'
                USING ERRCODE = '23514', CONSTRAINT = 'teacher_absences_created_state';
        END IF;
        RETURN NEW;
    END IF;
    IF NEW.id IS DISTINCT FROM OLD.id OR NEW.school_id IS DISTINCT FROM OLD.school_id
       OR NEW.staff_id IS DISTINCT FROM OLD.staff_id OR NEW.reported_by IS DISTINCT FROM OLD.reported_by
       OR NEW.reported_at IS DISTINCT FROM OLD.reported_at OR NEW.on_behalf IS DISTINCT FROM OLD.on_behalf
       OR NEW.entered_after_start IS DISTINCT FROM OLD.entered_after_start
       OR NEW.late_reason IS DISTINCT FROM OLD.late_reason
       OR NEW.replaces_absence_id IS DISTINCT FROM OLD.replaces_absence_id
       OR NEW.created_at IS DISTINCT FROM OLD.created_at THEN
        RAISE EXCEPTION 'the facts of an absence report never change'
            USING ERRCODE = '23514', CONSTRAINT = 'teacher_absences_report_frozen';
    END IF;
    IF OLD.status = 'withdrawn' THEN
        RAISE EXCEPTION 'a withdrawn absence cannot change'
            USING ERRCODE = '23514', CONSTRAINT = 'teacher_absences_withdrawn_frozen';
    END IF;
    IF OLD.status <> 'reported'
       AND (NEW.starts_at IS DISTINCT FROM OLD.starts_at OR NEW.ends_at IS DISTINCT FROM OLD.ends_at
            OR NEW.reason IS DISTINCT FROM OLD.reason) THEN
        RAISE EXCEPTION 'the times and the reason of a confirmed absence change only by an amendment'
            USING ERRCODE = '23514', CONSTRAINT = 'teacher_absences_times_frozen';
    END IF;
    IF NEW.status IS DISTINCT FROM OLD.status
       AND NOT ((OLD.status = 'reported' AND NEW.status IN ('confirmed', 'withdrawn'))
             OR (OLD.status = 'confirmed' AND NEW.status = 'withdrawn')) THEN
        RAISE EXCEPTION 'an absence cannot go from % to %', OLD.status, NEW.status
            USING ERRCODE = '23514', CONSTRAINT = 'teacher_absences_transition';
    END IF;
    IF OLD.confirmed_at IS NOT NULL
       AND (NEW.confirmed_at IS DISTINCT FROM OLD.confirmed_at OR NEW.confirmed_by IS DISTINCT FROM OLD.confirmed_by) THEN
        RAISE EXCEPTION 'a confirmation is never rewritten'
            USING ERRCODE = '23514', CONSTRAINT = 'teacher_absences_confirmation_frozen';
    END IF;
    RETURN NEW;
END
$$;
REVOKE EXECUTE ON FUNCTION app.teacher_absences_guard() FROM PUBLIC;
CREATE TRIGGER teacher_absences_guard BEFORE INSERT OR UPDATE OR DELETE ON teacher_absences
    FOR EACH ROW EXECUTE FUNCTION app.teacher_absences_guard();

-- Every cover decision, append-only (US2). One current decision per session; a change is a new decision
-- with a reason that supersedes the old one, never an edit. Removing a substitute is such a decision.
CREATE TABLE cover_decisions (
    id             uuid PRIMARY KEY,
    school_id      uuid NOT NULL REFERENCES schools (id),
    session_id     uuid NOT NULL,
    -- The absence this decision answers: it must be confirmed when the decision is taken (the guard).
    absence_id     uuid NOT NULL,
    kind           cover_decision_kind NOT NULL,
    note           text CONSTRAINT cover_decisions_note_length CHECK (note IS NULL OR char_length(note) <= 280),
    change_reason  text CONSTRAINT cover_decisions_change_reason_length CHECK (change_reason IS NULL OR char_length(change_reason) <= 280),
    -- Decided after the session's start (session_date + start_time in the school's time).
    late           boolean NOT NULL DEFAULT false,
    decided_by     uuid NOT NULL,
    decided_at     timestamptz NOT NULL DEFAULT now(),
    supersedes_id  uuid,
    superseded_at  timestamptz,
    end_cause      cover_end_cause,
    UNIQUE (school_id, id),
    -- The assignment's session is its decision's session (a composite key, so it cannot drift).
    UNIQUE (school_id, id, session_id),
    FOREIGN KEY (school_id, session_id) REFERENCES sessions (school_id, id),
    FOREIGN KEY (school_id, absence_id) REFERENCES teacher_absences (school_id, id),
    FOREIGN KEY (school_id, decided_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, supersedes_id) REFERENCES cover_decisions (school_id, id),
    CONSTRAINT cover_decisions_uncovered_note CHECK (kind <> 'uncovered' OR (note IS NOT NULL AND btrim(note) <> '')),
    -- A change, or a decision taken late, says why (FR-011).
    CONSTRAINT cover_decisions_change_reason CHECK (
        (supersedes_id IS NULL AND NOT late) OR (change_reason IS NOT NULL AND btrim(change_reason) <> '')),
    CONSTRAINT cover_decisions_superseded CHECK ((superseded_at IS NULL) = (end_cause IS NULL))
);
CREATE UNIQUE INDEX cover_decisions_one_current ON cover_decisions (school_id, session_id) WHERE superseded_at IS NULL;
CREATE INDEX cover_decisions_absence ON cover_decisions (school_id, absence_id);

SELECT app.enable_tenant_rls('cover_decisions');
GRANT SELECT, INSERT ON cover_decisions TO manbitna_app;
GRANT UPDATE (superseded_at, end_cause) ON cover_decisions TO manbitna_app;

CREATE FUNCTION app.cover_decisions_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
DECLARE
    v_school uuid := CASE WHEN TG_OP = 'DELETE' THEN OLD.school_id ELSE NEW.school_id END;
BEGIN
    IF app.in_maintenance(v_school) THEN
        RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
    END IF;
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'a cover decision is never deleted: decide again with a reason'
            USING ERRCODE = '42501', CONSTRAINT = 'cover_decisions_no_delete';
    ELSIF TG_OP = 'INSERT' THEN
        IF NOT EXISTS (SELECT FROM public.teacher_absences a
                        WHERE a.school_id = NEW.school_id AND a.id = NEW.absence_id AND a.status = 'confirmed') THEN
            RAISE EXCEPTION 'a cover decision answers a confirmed absence'
                USING ERRCODE = '23514', CONSTRAINT = 'cover_decisions_absence_confirmed';
        END IF;
        IF NEW.supersedes_id IS NOT NULL AND NOT EXISTS (
               SELECT FROM public.cover_decisions d
                WHERE d.school_id = NEW.school_id AND d.id = NEW.supersedes_id AND d.session_id = NEW.session_id) THEN
            RAISE EXCEPTION 'a decision supersedes a decision of the same session'
                USING ERRCODE = '23514', CONSTRAINT = 'cover_decisions_supersedes_session';
        END IF;
        IF NEW.superseded_at IS NOT NULL THEN
            RAISE EXCEPTION 'a decision is created current'
                USING ERRCODE = '23514', CONSTRAINT = 'cover_decisions_created_current';
        END IF;
        RETURN NEW;
    END IF;
    -- The identity of a decision never changes, and it is superseded once, from open.
    IF OLD.superseded_at IS NOT NULL
       OR (to_jsonb(NEW) - 'superseded_at' - 'end_cause') IS DISTINCT FROM (to_jsonb(OLD) - 'superseded_at' - 'end_cause') THEN
        RAISE EXCEPTION 'a cover decision is append-only: it is only superseded, once'
            USING ERRCODE = '42501', CONSTRAINT = 'cover_decisions_append_only';
    END IF;
    RETURN NEW;
END
$$;
REVOKE EXECUTE ON FUNCTION app.cover_decisions_guard() FROM PUBLIC;
CREATE TRIGGER cover_decisions_guard BEFORE INSERT OR UPDATE OR DELETE ON cover_decisions
    FOR EACH ROW EXECUTE FUNCTION app.cover_decisions_guard();

-- A substitute's time-limited responsibility for one session: one row per `assigned` decision.
CREATE TABLE cover_assignments (
    id                      uuid PRIMARY KEY,
    school_id               uuid NOT NULL REFERENCES schools (id),
    decision_id             uuid NOT NULL,
    session_id              uuid NOT NULL,
    substitute_staff_id     uuid NOT NULL,
    -- Equal to the decision time: assigning publishes at once (research R9).
    published_at            timestamptz NOT NULL DEFAULT now(),
    -- Empty when the substitute was a suggested (free) teacher.
    override_flags          override_flag[] NOT NULL DEFAULT '{}',
    override_reason         text CONSTRAINT cover_assignments_override_reason_length CHECK (override_reason IS NULL OR char_length(override_reason) <= 280),
    -- Set when the substitute was invited for the window (research R11).
    invitation_id           uuid,
    -- The cover_announcements grant the decision created when the office allowed announcements (FR-010).
    announcements_grant_id  uuid,
    ended_at                timestamptz,
    ended_by                uuid,
    ended_cause             cover_end_cause,
    UNIQUE (school_id, id),
    UNIQUE (school_id, decision_id),
    FOREIGN KEY (school_id, decision_id, session_id) REFERENCES cover_decisions (school_id, id, session_id),
    FOREIGN KEY (school_id, session_id) REFERENCES sessions (school_id, id),
    FOREIGN KEY (school_id, substitute_staff_id) REFERENCES staff (school_id, id),
    FOREIGN KEY (school_id, invitation_id) REFERENCES invitations (school_id, id),
    FOREIGN KEY (school_id, announcements_grant_id) REFERENCES permission_grants (school_id, id),
    FOREIGN KEY (school_id, ended_by) REFERENCES memberships (school_id, id),
    CONSTRAINT cover_assignments_override_reason CHECK (
        cardinality(override_flags) = 0 OR (override_reason IS NOT NULL AND btrim(override_reason) <> '')),
    CONSTRAINT cover_assignments_ended CHECK (
        (ended_at IS NULL) = (ended_by IS NULL) AND (ended_at IS NULL) = (ended_cause IS NULL))
);
CREATE UNIQUE INDEX cover_assignments_one_active ON cover_assignments (school_id, session_id) WHERE ended_at IS NULL;
CREATE INDEX cover_assignments_substitute ON cover_assignments (school_id, substitute_staff_id);

SELECT app.enable_tenant_rls('cover_assignments');
GRANT SELECT, INSERT ON cover_assignments TO manbitna_app;
GRANT UPDATE (ended_at, ended_by, ended_cause) ON cover_assignments TO manbitna_app;

-- The backstop of the cover desk's own checks (concurrency): a substitute is never the absent person,
-- has no confirmed absence over the session, and is on the staff on the session's date (half-open,
-- staff.ends_on exclusive). Deferrable, initially immediate: the desk's statement fails at once.
CREATE FUNCTION app.cover_assignments_check() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF app.in_maintenance(NEW.school_id) THEN
        RETURN NULL;
    END IF;
    IF EXISTS (SELECT FROM public.cover_decisions d
                 JOIN public.teacher_absences a ON a.school_id = d.school_id AND a.id = d.absence_id
                WHERE d.school_id = NEW.school_id AND d.id = NEW.decision_id
                  AND a.staff_id = NEW.substitute_staff_id) THEN
        RAISE EXCEPTION 'the absent person cannot be their own substitute'
            USING ERRCODE = '23514', CONSTRAINT = 'cover_assignments_not_the_absent_person';
    END IF;
    IF EXISTS (SELECT FROM public.sessions s
                 JOIN public.schools sc ON sc.id = s.school_id
                 JOIN public.teacher_absences b ON b.school_id = s.school_id AND b.staff_id = NEW.substitute_staff_id
                      AND b.status = 'confirmed'
                      AND tstzrange(b.starts_at, b.ends_at)
                          && tstzrange((s.session_date + s.start_time) AT TIME ZONE sc.timezone,
                                       (s.session_date + s.end_time) AT TIME ZONE sc.timezone)
                WHERE s.school_id = NEW.school_id AND s.id = NEW.session_id) THEN
        RAISE EXCEPTION 'the substitute has a confirmed absence over this session'
            USING ERRCODE = '23514', CONSTRAINT = 'cover_assignments_substitute_absent';
    END IF;
    IF NOT EXISTS (SELECT FROM public.sessions s
                     JOIN public.staff st ON st.school_id = s.school_id AND st.id = NEW.substitute_staff_id
                    WHERE s.school_id = NEW.school_id AND s.id = NEW.session_id
                      AND st.starts_on <= s.session_date
                      AND (st.ends_on IS NULL OR s.session_date < st.ends_on)) THEN
        RAISE EXCEPTION 'the substitute is not on the staff on the session date'
            USING ERRCODE = '23514', CONSTRAINT = 'cover_assignments_substitute_active';
    END IF;
    RETURN NULL;
END
$$;
REVOKE EXECUTE ON FUNCTION app.cover_assignments_check() FROM PUBLIC;
CREATE CONSTRAINT TRIGGER cover_assignments_check AFTER INSERT ON cover_assignments
    DEFERRABLE INITIALLY IMMEDIATE
    FOR EACH ROW EXECUTE FUNCTION app.cover_assignments_check();

-- An assignment only ends, once, from open; nothing is deleted.
CREATE FUNCTION app.cover_assignments_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF app.in_maintenance(OLD.school_id) THEN
        RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
    END IF;
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'a cover assignment is never deleted: it ends with a cause'
            USING ERRCODE = '42501', CONSTRAINT = 'cover_assignments_no_delete';
    END IF;
    IF OLD.ended_at IS NOT NULL
       OR (to_jsonb(NEW) - 'ended_at' - 'ended_by' - 'ended_cause') IS DISTINCT FROM (to_jsonb(OLD) - 'ended_at' - 'ended_by' - 'ended_cause') THEN
        RAISE EXCEPTION 'a cover assignment is append-only: it only ends, once'
            USING ERRCODE = '42501', CONSTRAINT = 'cover_assignments_append_only';
    END IF;
    RETURN NEW;
END
$$;
REVOKE EXECUTE ON FUNCTION app.cover_assignments_guard() FROM PUBLIC;
CREATE TRIGGER cover_assignments_guard BEFORE UPDATE OR DELETE ON cover_assignments
    FOR EACH ROW EXECUTE FUNCTION app.cover_assignments_guard();

-- Who actually teaches a session (research R7): the active cover assignment's substitute, else the
-- planned teacher. REPLACES 003's view (0022) with the same columns, so the teacher timetable, "needs a
-- teacher" and the session views show cover with no change of theirs. The absent teacher stops being
-- the teacher of record of a covered session the moment the assignment is published, and
-- sessions.teacher_id is never overwritten. SECURITY INVOKER: the sessions policy applies to the reader.
CREATE OR REPLACE VIEW app.session_teacher_of_record WITH (security_invoker = true) AS
SELECT s.school_id,
       s.id AS session_id,
       coalesce(a.substitute_staff_id, s.teacher_id) AS staff_id,
       (CASE WHEN a.id IS NOT NULL THEN 'cover' ELSE 'regular' END)::text AS source
  FROM public.sessions s
  LEFT JOIN public.cover_assignments a
         ON a.school_id = s.school_id AND a.session_id = s.id AND a.ended_at IS NULL;
GRANT SELECT ON app.session_teacher_of_record TO manbitna_app;

-- The sessions an absence affects, with the current decision when it answers this absence (research R8).
-- Derived, never stored, so it cannot drift from the timetable: the sessions whose current teacher of
-- record is the absent person and that overlap the absence, still scheduled or changed; plus every
-- session whose current decision answers this absence (assigned, cancelled or uncovered), whatever its
-- status now. `state` is the desk state: pending_confirmation (the absence is only reported), pending,
-- assigned, cancelled or uncovered. A withdrawn absence affects nothing. SECURITY INVOKER.
CREATE FUNCTION app.affected_sessions(p_absence_id uuid)
    RETURNS TABLE (session_id uuid, group_id uuid, session_date date, start_time time, end_time time,
                   session_status public.session_status, room_id uuid, planned_teacher_id uuid,
                   teacher_of_record_id uuid, decision_id uuid, decision_kind public.cover_decision_kind,
                   substitute_staff_id uuid, state text)
    LANGUAGE sql STABLE
    AS $$
        SELECT s.id, s.group_id, s.session_date, s.start_time, s.end_time, s.status, s.room_id, s.teacher_id,
               tr.staff_id, d.id, d.kind, ca.substitute_staff_id,
               CASE WHEN d.id IS NOT NULL THEN d.kind::text
                    WHEN a.status = 'confirmed' THEN 'pending'
                    ELSE 'pending_confirmation' END
          FROM public.teacher_absences a
          JOIN public.schools sc ON sc.id = a.school_id
          JOIN public.sessions s ON s.school_id = a.school_id
          JOIN app.session_teacher_of_record tr ON tr.school_id = s.school_id AND tr.session_id = s.id
          LEFT JOIN public.cover_decisions d
                 ON d.school_id = s.school_id AND d.session_id = s.id AND d.absence_id = a.id AND d.superseded_at IS NULL
          LEFT JOIN public.cover_assignments ca
                 ON ca.school_id = d.school_id AND ca.decision_id = d.id AND ca.ended_at IS NULL
         WHERE a.school_id = (SELECT app.current_school_id())
           AND a.id = p_absence_id
           AND a.status <> 'withdrawn'
           AND tstzrange((s.session_date + s.start_time) AT TIME ZONE sc.timezone,
                         (s.session_date + s.end_time) AT TIME ZONE sc.timezone)
               && tstzrange(a.starts_at, a.ends_at)
           AND ((tr.staff_id = a.staff_id AND s.status IN ('scheduled', 'changed')) OR d.id IS NOT NULL)
         ORDER BY s.session_date, s.start_time, s.group_id, s.id
    $$;
REVOKE EXECUTE ON FUNCTION app.affected_sessions(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.affected_sessions(uuid) TO manbitna_app;

-- Evidence for feature 007 (research R15): read-only, no pay column anywhere.
CREATE VIEW absence_evidence_v WITH (security_invoker = true) AS
SELECT a.school_id,
       a.id AS absence_id,
       a.staff_id,
       a.starts_at,
       a.ends_at,
       a.status,
       a.on_behalf,
       a.entered_after_start,
       (SELECT count(*) FROM app.affected_sessions(a.id))::integer AS affected_session_count
  FROM public.teacher_absences a;
GRANT SELECT ON absence_evidence_v TO manbitna_app;

CREATE VIEW cover_given_v WITH (security_invoker = true) AS
SELECT ca.school_id,
       ca.id AS assignment_id,
       ca.session_id,
       s.session_date,
       ca.substitute_staff_id,
       ab.staff_id AS absent_staff_id,
       ca.published_at,
       ca.ended_at,
       ca.ended_cause
  FROM public.cover_assignments ca
  JOIN public.cover_decisions d ON d.school_id = ca.school_id AND d.id = ca.decision_id
  JOIN public.teacher_absences ab ON ab.school_id = d.school_id AND ab.id = d.absence_id
  JOIN public.sessions s ON s.school_id = ca.school_id AND s.id = ca.session_id;
GRANT SELECT ON cover_given_v TO manbitna_app;

-- =============================================================================================
-- PART 3: registers, marks, corrections, receipts, the effective view (T023 to T026)
-- =============================================================================================

-- A register, keyed by one session (research R1): the session itself (per-session mode) or the day's
-- anchor session (daily mode). Created lazily by the first sync or submit; "expected" is derived
-- (app.expected_registers).
CREATE TABLE registers (
    id                  uuid PRIMARY KEY,
    school_id           uuid NOT NULL REFERENCES schools (id),
    session_id          uuid NOT NULL,
    group_id            uuid NOT NULL,
    register_date       date NOT NULL,
    scope               register_scope NOT NULL,
    status              register_status NOT NULL DEFAULT 'in_progress',
    -- Starts at 1; increased by every applied batch (research R3).
    revision            integer NOT NULL DEFAULT 1 CONSTRAINT registers_revision CHECK (revision >= 1),
    created_at          timestamptz NOT NULL DEFAULT now(),
    created_by          uuid NOT NULL,
    -- Stamped when the row is created from the settings then in force, and never changed, so a later
    -- change of settings cannot rewrite whether a register was on time (SC-001).
    due_at              timestamptz NOT NULL,
    roster_size         smallint CONSTRAINT registers_roster_size CHECK (roster_size IS NULL OR roster_size >= 0),
    submitted_at        timestamptz,
    submitted_by        uuid,
    submitted_batch_id  uuid,
    -- Required when the register is submitted after the correction window (by the office).
    late_reason         text CONSTRAINT registers_late_reason_length CHECK (late_reason IS NULL OR char_length(late_reason) <= 280),
    released_at         timestamptz,
    release_kind        release_kind,
    released_by         uuid,
    UNIQUE (school_id, id),
    UNIQUE (school_id, session_id),
    FOREIGN KEY (school_id, session_id) REFERENCES sessions (school_id, id),
    FOREIGN KEY (school_id, group_id) REFERENCES groups (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, submitted_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, released_by) REFERENCES memberships (school_id, id),
    CONSTRAINT registers_submitted CHECK (
        (status = 'submitted') = (submitted_at IS NOT NULL)
        AND (status = 'submitted') = (submitted_by IS NOT NULL)
        AND (status = 'submitted') = (roster_size IS NOT NULL)
        AND (status = 'submitted' OR (submitted_batch_id IS NULL AND late_reason IS NULL))),
    CONSTRAINT registers_released CHECK (
        (released_at IS NULL) = (release_kind IS NULL)
        AND (released_at IS NULL OR status = 'submitted')
        AND (release_kind IS DISTINCT FROM 'manual' OR released_by IS NOT NULL)
        AND (release_kind IS DISTINCT FROM 'automatic' OR released_by IS NULL))
);
-- One register per group per day in daily mode.
CREATE UNIQUE INDEX registers_one_per_group_day ON registers (school_id, group_id, register_date) WHERE scope = 'day';
CREATE INDEX registers_date ON registers (school_id, register_date);

SELECT app.enable_tenant_rls('registers');
GRANT SELECT, INSERT ON registers TO manbitna_app;
GRANT UPDATE (status, revision, roster_size, submitted_at, submitted_by, submitted_batch_id, late_reason,
              released_at, release_kind, released_by)
    ON registers TO manbitna_app;

-- Pupil marks, one row per pupil per register. A draft while the register is in progress (updated in
-- place by sync); frozen when it is submitted, after which only corrections change what counts.
CREATE TABLE attendance_marks (
    id                  uuid PRIMARY KEY,
    school_id           uuid NOT NULL REFERENCES schools (id),
    register_id         uuid NOT NULL,
    student_id          uuid NOT NULL,
    -- NULL is a cleared draft; never null on a submitted register.
    mark                attendance_mark,
    marked_by           uuid NOT NULL,
    -- The device clock at the tap, kept for audit.
    marked_at           timestamptz NOT NULL,
    -- Server time of the batch that last wrote it.
    received_at         timestamptz NOT NULL DEFAULT now(),
    batch_id            uuid NOT NULL,
    -- True only for a pupil an administrator's correction added to a submitted register.
    added_after_submit  boolean NOT NULL DEFAULT false,
    UNIQUE (school_id, id),
    UNIQUE (school_id, register_id, student_id),
    -- The corrections' denormalised register and pupil must be the mark's own.
    UNIQUE (school_id, id, register_id, student_id),
    FOREIGN KEY (school_id, register_id) REFERENCES registers (school_id, id),
    FOREIGN KEY (school_id, student_id) REFERENCES students (school_id, id),
    FOREIGN KEY (school_id, marked_by) REFERENCES memberships (school_id, id),
    CONSTRAINT attendance_marks_added_has_mark CHECK (NOT added_after_submit OR mark IS NOT NULL)
);
CREATE INDEX attendance_marks_student ON attendance_marks (school_id, student_id);

SELECT app.enable_tenant_rls('attendance_marks');
GRANT SELECT, INSERT ON attendance_marks TO manbitna_app;
GRANT UPDATE (mark, marked_by, marked_at, received_at, batch_id) ON attendance_marks TO manbitna_app;

-- Corrections of a submitted register: append-only, linked to the mark they change, with the actor, the
-- time and a reason (constitution IV). The effective mark is the latest correction's, else the mark.
CREATE TABLE attendance_corrections (
    id            uuid PRIMARY KEY,
    school_id     uuid NOT NULL REFERENCES schools (id),
    mark_id       uuid NOT NULL,
    register_id   uuid NOT NULL,
    student_id    uuid NOT NULL,
    -- 1, 2, ... per mark.
    seq           integer NOT NULL CONSTRAINT attendance_corrections_seq CHECK (seq >= 1),
    -- The effective mark the corrector saw; NULL only for a pupil added after the submission.
    from_mark     attendance_mark,
    to_mark       attendance_mark NOT NULL,
    reason        text NOT NULL CONSTRAINT attendance_corrections_reason CHECK (
        char_length(btrim(reason)) >= 3 AND char_length(reason) <= 280),
    corrected_by  uuid NOT NULL,
    -- Server time.
    corrected_at  timestamptz NOT NULL DEFAULT now(),
    -- The device time of the correction.
    marked_at     timestamptz NOT NULL,
    batch_id      uuid NOT NULL,
    -- Idempotent replay: one correction per op, per school.
    op_id         uuid NOT NULL,
    UNIQUE (school_id, id),
    UNIQUE (school_id, mark_id, seq),
    UNIQUE (school_id, op_id),
    FOREIGN KEY (school_id, mark_id, register_id, student_id)
        REFERENCES attendance_marks (school_id, id, register_id, student_id),
    FOREIGN KEY (school_id, corrected_by) REFERENCES memberships (school_id, id),
    CONSTRAINT attendance_corrections_changes CHECK (from_mark IS DISTINCT FROM to_mark)
);
CREATE INDEX attendance_corrections_register ON attendance_corrections (school_id, register_id);

SELECT app.enable_tenant_rls('attendance_corrections');
GRANT SELECT, INSERT ON attendance_corrections TO manbitna_app;
-- The same trigger as the status history of 0010, which already stands aside in a maintenance window.
CREATE TRIGGER attendance_corrections_append_only BEFORE UPDATE OR DELETE ON attendance_corrections
    FOR EACH ROW EXECUTE FUNCTION app.reject_append_only_change();

-- The receipt of a sync batch (research R3): the stored response of an applied batch, returned
-- unchanged on a replay. Operational, purged after 30 days by app.purge_register_syncs(); the marks,
-- the corrections and the audit events carry the history. No UPDATE and no DELETE is granted.
CREATE TABLE register_syncs (
    school_id     uuid NOT NULL REFERENCES schools (id),
    batch_id      uuid NOT NULL,
    session_id    uuid NOT NULL,
    kind          text NOT NULL CONSTRAINT register_syncs_kind CHECK (kind IN ('marks', 'corrections')),
    -- SHA-256 of the canonical body: another body with the same batch id is batch_id_reused.
    request_hash  bytea NOT NULL CONSTRAINT register_syncs_hash CHECK (octet_length(request_hash) = 32),
    response      jsonb NOT NULL,
    received_at   timestamptz NOT NULL DEFAULT now(),
    received_by   uuid NOT NULL,
    PRIMARY KEY (school_id, batch_id),
    FOREIGN KEY (school_id, session_id) REFERENCES sessions (school_id, id),
    FOREIGN KEY (school_id, received_by) REFERENCES memberships (school_id, id)
);
CREATE INDEX register_syncs_received ON register_syncs (school_id, received_at);

SELECT app.enable_tenant_rls('register_syncs');
GRANT SELECT, INSERT ON register_syncs TO manbitna_app;

-- The guard of a register, for every path to the table:
--   * it is created `in_progress`, for the session's own group and date;
--   * its identity (session, group, date, scope, creator, due time) never changes;
--   * `submitted` has no way back, and what the submit wrote (time, actor, batch, roster size, late
--     reason) is never changed; a submit needs a mark for every pupil counted and no blank mark;
--   * a release is set once, and only on a submitted register; the revision never goes down.
-- SECURITY INVOKER: it reads the caller's own school (RLS).
CREATE FUNCTION app.registers_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
DECLARE
    v_school uuid := CASE WHEN TG_OP = 'DELETE' THEN OLD.school_id ELSE NEW.school_id END;
    v_marks integer;
    v_blank integer;
BEGIN
    IF app.in_maintenance(v_school) THEN
        RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
    END IF;
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'a register is never deleted'
            USING ERRCODE = '42501', CONSTRAINT = 'registers_no_delete';
    ELSIF TG_OP = 'INSERT' THEN
        IF NEW.status <> 'in_progress' OR NEW.revision <> 1 THEN
            RAISE EXCEPTION 'a register is created in progress, at revision 1'
                USING ERRCODE = '23514', CONSTRAINT = 'registers_created_in_progress';
        END IF;
        IF NOT EXISTS (SELECT FROM public.sessions s
                        WHERE s.school_id = NEW.school_id AND s.id = NEW.session_id
                          AND s.group_id = NEW.group_id AND s.session_date = NEW.register_date) THEN
            RAISE EXCEPTION 'a register carries the group and the date of its session'
                USING ERRCODE = '23514', CONSTRAINT = 'registers_follows_session';
        END IF;
        RETURN NEW;
    END IF;
    IF NEW.id IS DISTINCT FROM OLD.id OR NEW.school_id IS DISTINCT FROM OLD.school_id
       OR NEW.session_id IS DISTINCT FROM OLD.session_id OR NEW.group_id IS DISTINCT FROM OLD.group_id
       OR NEW.register_date IS DISTINCT FROM OLD.register_date OR NEW.scope IS DISTINCT FROM OLD.scope
       OR NEW.created_at IS DISTINCT FROM OLD.created_at OR NEW.created_by IS DISTINCT FROM OLD.created_by
       OR NEW.due_at IS DISTINCT FROM OLD.due_at THEN
        RAISE EXCEPTION 'the identity and the due time of a register never change'
            USING ERRCODE = '23514', CONSTRAINT = 'registers_identity_frozen';
    END IF;
    IF NEW.revision < OLD.revision THEN
        RAISE EXCEPTION 'the revision of a register never goes down'
            USING ERRCODE = '23514', CONSTRAINT = 'registers_revision_monotonic';
    END IF;
    IF OLD.status = 'submitted' THEN
        IF NEW.status IS DISTINCT FROM OLD.status OR NEW.submitted_at IS DISTINCT FROM OLD.submitted_at
           OR NEW.submitted_by IS DISTINCT FROM OLD.submitted_by
           OR NEW.submitted_batch_id IS DISTINCT FROM OLD.submitted_batch_id
           OR NEW.roster_size IS DISTINCT FROM OLD.roster_size OR NEW.late_reason IS DISTINCT FROM OLD.late_reason THEN
            RAISE EXCEPTION 'a submitted register is never edited: record a correction'
                USING ERRCODE = '23514', CONSTRAINT = 'registers_submitted_frozen';
        END IF;
    ELSIF NEW.status = 'submitted' THEN
        SELECT count(*), count(*) FILTER (WHERE m.mark IS NULL) INTO v_marks, v_blank
          FROM public.attendance_marks m WHERE m.school_id = NEW.school_id AND m.register_id = NEW.id;
        IF v_blank > 0 OR v_marks IS DISTINCT FROM NEW.roster_size::integer THEN
            RAISE EXCEPTION 'a register is submitted with a mark for every pupil of its roster'
                USING ERRCODE = '23514', CONSTRAINT = 'registers_submit_complete';
        END IF;
    END IF;
    IF OLD.released_at IS NOT NULL
       AND (NEW.released_at IS DISTINCT FROM OLD.released_at OR NEW.release_kind IS DISTINCT FROM OLD.release_kind
            OR NEW.released_by IS DISTINCT FROM OLD.released_by) THEN
        RAISE EXCEPTION 'a release cannot be undone or rewritten'
            USING ERRCODE = '23514', CONSTRAINT = 'registers_release_frozen';
    END IF;
    RETURN NEW;
END
$$;
REVOKE EXECUTE ON FUNCTION app.registers_guard() FROM PUBLIC;
CREATE TRIGGER registers_guard BEFORE INSERT OR UPDATE OR DELETE ON registers
    FOR EACH ROW EXECUTE FUNCTION app.registers_guard();

-- The guard of a mark: nothing is deleted; a mark of a submitted register is frozen (corrections change
-- what counts); a mark added to a submitted register is a correction's (added_after_submit) and a
-- mark of an open register is not.
CREATE FUNCTION app.attendance_marks_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
DECLARE
    v_school uuid := CASE WHEN TG_OP = 'DELETE' THEN OLD.school_id ELSE NEW.school_id END;
    v_register uuid := CASE WHEN TG_OP = 'INSERT' THEN NEW.register_id ELSE OLD.register_id END;
    v_status public.register_status;
BEGIN
    IF app.in_maintenance(v_school) THEN
        RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
    END IF;
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'a mark is never deleted: clear it while the register is open, correct it after'
            USING ERRCODE = '42501', CONSTRAINT = 'attendance_marks_no_delete';
    END IF;
    SELECT r.status INTO v_status FROM public.registers r WHERE r.school_id = v_school AND r.id = v_register;
    IF TG_OP = 'INSERT' THEN
        IF (v_status = 'submitted') IS DISTINCT FROM NEW.added_after_submit THEN
            RAISE EXCEPTION 'a mark joins a submitted register only as a correction'
                USING ERRCODE = '23514', CONSTRAINT = 'attendance_marks_added_after_submit';
        END IF;
        RETURN NEW;
    END IF;
    IF v_status = 'submitted' THEN
        RAISE EXCEPTION 'the marks of a submitted register are immutable: record a correction'
            USING ERRCODE = '42501', CONSTRAINT = 'attendance_marks_frozen';
    END IF;
    IF NEW.id IS DISTINCT FROM OLD.id OR NEW.school_id IS DISTINCT FROM OLD.school_id
       OR NEW.register_id IS DISTINCT FROM OLD.register_id OR NEW.student_id IS DISTINCT FROM OLD.student_id
       OR NEW.added_after_submit IS DISTINCT FROM OLD.added_after_submit THEN
        RAISE EXCEPTION 'the register and the pupil of a mark never change'
            USING ERRCODE = '23514', CONSTRAINT = 'attendance_marks_identity';
    END IF;
    RETURN NEW;
END
$$;
REVOKE EXECUTE ON FUNCTION app.attendance_marks_guard() FROM PUBLIC;
CREATE TRIGGER attendance_marks_guard BEFORE INSERT OR UPDATE OR DELETE ON attendance_marks
    FOR EACH ROW EXECUTE FUNCTION app.attendance_marks_guard();

-- A correction is a compare-and-set on the effective mark, in sequence, on a submitted register: the
-- mark the corrector saw is the one in force (`from_mark`), `seq` follows the previous correction of
-- the mark, and `from_mark` is NULL only for the first correction of a pupil added after the submission.
-- (The authorisation and the window are the policy crate's and the repository's.)
CREATE FUNCTION app.attendance_corrections_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
DECLARE
    v_status public.register_status;
    v_mark public.attendance_mark;
    v_added boolean;
    v_last integer;
    v_effective public.attendance_mark;
BEGIN
    IF app.in_maintenance(NEW.school_id) THEN
        RETURN NEW;
    END IF;
    SELECT r.status INTO v_status FROM public.registers r WHERE r.school_id = NEW.school_id AND r.id = NEW.register_id;
    IF v_status IS DISTINCT FROM 'submitted' THEN
        RAISE EXCEPTION 'only a submitted register is corrected'
            USING ERRCODE = '23514', CONSTRAINT = 'attendance_corrections_submitted';
    END IF;
    SELECT m.mark, m.added_after_submit INTO v_mark, v_added
      FROM public.attendance_marks m WHERE m.school_id = NEW.school_id AND m.id = NEW.mark_id;
    SELECT c.seq, c.to_mark INTO v_last, v_effective
      FROM public.attendance_corrections c
     WHERE c.school_id = NEW.school_id AND c.mark_id = NEW.mark_id
     ORDER BY c.seq DESC LIMIT 1;
    IF NEW.seq IS DISTINCT FROM coalesce(v_last, 0) + 1 THEN
        RAISE EXCEPTION 'corrections of a mark follow each other in sequence'
            USING ERRCODE = '23514', CONSTRAINT = 'attendance_corrections_sequence';
    END IF;
    v_effective := coalesce(v_effective, v_mark);
    IF NEW.from_mark IS NULL THEN
        IF NOT (v_added AND v_last IS NULL) THEN
            RAISE EXCEPTION 'only a pupil added after the submission is corrected from nothing'
                USING ERRCODE = '23514', CONSTRAINT = 'attendance_corrections_from_nothing';
        END IF;
    ELSIF NEW.from_mark IS DISTINCT FROM v_effective THEN
        RAISE EXCEPTION 'the mark has changed since the corrector saw it'
            USING ERRCODE = '23514', CONSTRAINT = 'attendance_corrections_from_current';
    END IF;
    RETURN NEW;
END
$$;
REVOKE EXECUTE ON FUNCTION app.attendance_corrections_guard() FROM PUBLIC;
CREATE TRIGGER attendance_corrections_guard BEFORE INSERT ON attendance_corrections
    FOR EACH ROW EXECUTE FUNCTION app.attendance_corrections_guard();

-- The daily purge of receipts (research R19): the current school's receipts older than 30 days, at most
-- 2,000 per call. The only deletion of this feature. SECURITY DEFINER, because the application role has
-- no DELETE; callable by a system job of a school (app.begin_job) and by no member. Returns the count.
CREATE FUNCTION app.purge_register_syncs() RETURNS integer
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_school uuid := app.current_school_id();
    v_count integer;
BEGIN
    IF v_school IS NULL OR coalesce(app.current_actor_kind(), '') <> 'system' THEN
        RAISE EXCEPTION 'receipts are purged by the system job of one school' USING ERRCODE = '42501';
    END IF;
    WITH doomed AS (
        SELECT s.batch_id FROM public.register_syncs s
         WHERE s.school_id = v_school AND s.received_at < now() - interval '30 days'
         ORDER BY s.received_at
         LIMIT 2000)
    DELETE FROM public.register_syncs s USING doomed d
     WHERE s.school_id = v_school AND s.batch_id = d.batch_id;
    GET DIAGNOSTICS v_count = ROW_COUNT;
    RETURN v_count;
END
$$;
REVOKE EXECUTE ON FUNCTION app.purge_register_syncs() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.purge_register_syncs() TO manbitna_app;

-- The only read path for attendance (research R2): the marks of SUBMITTED registers of sessions that are
-- not cancelled or withdrawn, each with its effective mark (the latest correction's, else the mark).
-- An untouched or in-progress register and a cancelled session therefore never count as an absence.
CREATE VIEW student_attendance_effective WITH (security_invoker = true) AS
SELECT r.school_id,
       r.id AS register_id,
       r.session_id,
       r.group_id,
       r.register_date,
       r.scope,
       m.student_id,
       m.id AS mark_id,
       m.mark AS submitted_mark,
       coalesce(c.to_mark, m.mark) AS effective_mark,
       (c.id IS NOT NULL) AS corrected,
       r.released_at
  FROM public.registers r
  JOIN public.sessions s ON s.school_id = r.school_id AND s.id = r.session_id
                        AND s.status NOT IN ('cancelled', 'withdrawn')
  JOIN public.attendance_marks m ON m.school_id = r.school_id AND m.register_id = r.id
  LEFT JOIN LATERAL (
        SELECT x.id, x.to_mark FROM public.attendance_corrections x
         WHERE x.school_id = m.school_id AND x.mark_id = m.id
         ORDER BY x.seq DESC LIMIT 1) c ON true
 WHERE r.status = 'submitted';
GRANT SELECT ON student_attendance_effective TO manbitna_app;

-- The registers expected on the dates of [p_from, p_to) (research R1): from the sessions that are
-- scheduled, changed or taught (so a cancelled or withdrawn session expects nothing), whose group has an
-- enrolled pupil on the date, in the mode of the date (app.mode_on).
--   per_session  one register per session, due at the session end plus the grace;
--   daily        one per group and day, anchored on the group's first non-cancelled session, due at the
--                cutoff; a group-day whose register row exists keeps that row's session as its anchor.
-- A register with a row keeps the due time stamped on it; one without uses the current settings. Complete
-- for both modes: the scope-aware pages add no SQL. SECURITY INVOKER: the caller's school only.
CREATE FUNCTION app.expected_registers(p_from date, p_to date)
    RETURNS TABLE (session_id uuid, group_id uuid, register_date date, scope public.register_scope, due_at timestamptz)
    LANGUAGE sql STABLE
    AS $$
        WITH sch AS (
            SELECT s.id, s.timezone, a.session_grace_minutes, a.daily_cutoff_time
              FROM public.schools s
              JOIN public.attendance_settings a ON a.school_id = s.id
             WHERE s.id = (SELECT app.current_school_id())),
        cand AS (
            SELECT x.school_id, x.id, x.group_id, x.session_date, x.end_time,
                   app.mode_on(x.school_id, x.session_date) AS mode,
                   row_number() OVER (PARTITION BY x.group_id, x.session_date ORDER BY x.start_time, x.id) AS rn
              FROM public.sessions x
             WHERE x.school_id = (SELECT app.current_school_id())
               AND x.session_date >= p_from AND x.session_date < p_to
               AND x.status IN ('scheduled', 'changed', 'taught')
               AND EXISTS (SELECT FROM public.group_enrolments e
                             JOIN public.students st ON st.school_id = e.school_id AND st.id = e.student_id
                                                    AND st.status = 'enrolled'
                            WHERE e.school_id = x.school_id AND e.group_id = x.group_id
                              AND e.starts_on <= x.session_date
                              AND (e.ends_on IS NULL OR x.session_date < e.ends_on)))
        SELECT c.id,
               c.group_id,
               c.session_date,
               (CASE c.mode WHEN 'daily' THEN 'day' ELSE 'session' END)::public.register_scope,
               coalesce(r.due_at,
                        CASE c.mode
                            WHEN 'daily' THEN (c.session_date + sch.daily_cutoff_time) AT TIME ZONE sch.timezone
                            ELSE ((c.session_date + c.end_time) AT TIME ZONE sch.timezone)
                                 + make_interval(mins => sch.session_grace_minutes::integer)
                        END)
          FROM cand c
         CROSS JOIN sch
          LEFT JOIN public.registers r ON r.school_id = c.school_id AND r.session_id = c.id
         WHERE c.mode = 'per_session'
            OR (c.mode = 'daily'
                AND CASE WHEN EXISTS (SELECT FROM public.registers d
                                       WHERE d.school_id = c.school_id AND d.group_id = c.group_id
                                         AND d.register_date = c.session_date AND d.scope = 'day')
                         THEN r.scope = 'day'
                         ELSE c.rn = 1 END)
         ORDER BY c.session_date, c.id
    $$;
REVOKE EXECUTE ON FUNCTION app.expected_registers(date, date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.expected_registers(date, date) TO manbitna_app;

-- The instant the correction window of a session date closes (research R6): the end, in the school's
-- time, of the N-th teaching day after the date (N is correction_window_teaching_days; 0 closes at the
-- end of the date itself). Weekends, holidays and closures are skipped by 003's next_teaching_day.
-- NULL for another school than the caller's, or when the calendar has no teaching day within 400 days
-- (a closed window). SECURITY INVOKER.
CREATE FUNCTION app.correction_window_end(p_school_id uuid, p_date date) RETURNS timestamptz
    LANGUAGE plpgsql STABLE
    AS $$
DECLARE
    v_timezone text;
    v_days smallint;
    v_day date := p_date;
    v_i integer;
BEGIN
    SELECT s.timezone, a.correction_window_teaching_days INTO v_timezone, v_days
      FROM public.schools s
      JOIN public.attendance_settings a ON a.school_id = s.id
     WHERE s.id = p_school_id AND s.id = (SELECT app.current_school_id());
    IF NOT FOUND THEN
        RETURN NULL;
    END IF;
    FOR v_i IN 1..v_days LOOP
        v_day := app.next_teaching_day(v_day);
        IF v_day IS NULL THEN
            RETURN NULL;
        END IF;
    END LOOP;
    RETURN (v_day + 1)::timestamp AT TIME ZONE v_timezone;
END
$$;
REVOKE EXECUTE ON FUNCTION app.correction_window_end(uuid, date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.correction_window_end(uuid, date) TO manbitna_app;

-- app.student_ids_in_reach: 003's teaching-assignment reach (0022) PLUS cover reach (research R7). A
-- substitute reaches the students on the roster of the covered session, for that session's date only
-- (never the substitute's other groups), while the assignment is active; after it has ended they keep
-- that until the correction window closes only for a register they submitted themselves. A removed
-- substitute who did not submit has nothing from the moment the assignment ends. Read at the date asked
-- for, except the window, which is the database clock against app.correction_window_end. Same signature;
-- SECURITY INVOKER, so RLS applies to every table read.
CREATE OR REPLACE FUNCTION app.student_ids_in_reach(p_membership_id uuid, p_on date) RETURNS SETOF uuid
    LANGUAGE sql STABLE
    AS $$
        SELECT e.student_id
          FROM public.memberships m
          JOIN public.staff st ON st.school_id = m.school_id AND st.person_id = m.person_id
               AND st.starts_on <= p_on AND (st.ends_on IS NULL OR p_on < st.ends_on)
          JOIN public.teaching_assignments a ON a.school_id = st.school_id AND a.staff_id = st.id
               AND a.starts_on <= p_on AND (a.ends_on IS NULL OR p_on < a.ends_on)
          JOIN public.group_enrolments e ON e.school_id = a.school_id AND e.group_id = a.group_id
               AND e.starts_on <= p_on AND (e.ends_on IS NULL OR p_on < e.ends_on)
          JOIN public.students s ON s.school_id = e.school_id AND s.id = e.student_id
               AND s.status = 'enrolled'
         WHERE m.school_id = (SELECT app.current_school_id())
           AND m.id = p_membership_id
           AND m.role = 'teacher'
           AND m.status = 'active'
           AND m.starts_on <= p_on
           AND (m.ends_on IS NULL OR p_on < m.ends_on)
        UNION
        SELECT e.student_id
          FROM public.memberships m
          JOIN public.staff st ON st.school_id = m.school_id AND st.person_id = m.person_id
               AND st.starts_on <= p_on AND (st.ends_on IS NULL OR p_on < st.ends_on)
          JOIN public.cover_assignments ca ON ca.school_id = st.school_id AND ca.substitute_staff_id = st.id
          JOIN public.sessions cs ON cs.school_id = ca.school_id AND cs.id = ca.session_id AND cs.session_date = p_on
          JOIN public.group_enrolments e ON e.school_id = cs.school_id AND e.group_id = cs.group_id
               AND e.starts_on <= p_on AND (e.ends_on IS NULL OR p_on < e.ends_on)
          JOIN public.students s ON s.school_id = e.school_id AND s.id = e.student_id
               AND s.status = 'enrolled'
         WHERE m.school_id = (SELECT app.current_school_id())
           AND m.id = p_membership_id
           AND m.role = 'teacher'
           AND m.status = 'active'
           AND m.starts_on <= p_on
           AND (m.ends_on IS NULL OR p_on < m.ends_on)
           AND (ca.ended_at IS NULL
                OR EXISTS (SELECT FROM public.registers r
                            WHERE r.school_id = cs.school_id AND r.session_id = cs.id
                              AND r.status = 'submitted' AND r.submitted_by = m.id
                              AND now() < app.correction_window_end(cs.school_id, cs.session_date)))
    $$;
REVOKE EXECUTE ON FUNCTION app.student_ids_in_reach(uuid, date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.student_ids_in_reach(uuid, date) TO manbitna_app;

-- =============================================================================================
-- PART 4: family contact attempts and the events outbox (T027, T028)
-- =============================================================================================

-- A call to a guardian from an absence entry (US6, research R13): a reference to the number dialled,
-- never the digits, and an outcome set once. Separate from notice acknowledgements (feature 005): a call
-- and an acknowledgement are different events. `id` is client-generated, so a web beacon that fires
-- twice logs once.
CREATE TABLE family_contact_attempts (
    id                  uuid PRIMARY KEY,
    school_id           uuid NOT NULL REFERENCES schools (id),
    student_id          uuid NOT NULL,
    guardian_id         uuid NOT NULL,
    -- The guardian's current number when the attempt started: a reference to 002's row.
    contact_number_id   uuid NOT NULL,
    purpose             contact_purpose NOT NULL,
    -- The absence entry it follows up.
    attendance_mark_id  uuid,
    started_by          uuid NOT NULL,
    started_at          timestamptz NOT NULL DEFAULT now(),
    outcome             contact_outcome,
    outcome_by          uuid,
    outcome_at          timestamptz,
    note                text CONSTRAINT family_contact_attempts_note_length CHECK (note IS NULL OR char_length(note) <= 280),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, student_id) REFERENCES students (school_id, id),
    FOREIGN KEY (school_id, guardian_id) REFERENCES guardians (school_id, id),
    FOREIGN KEY (school_id, contact_number_id) REFERENCES contact_numbers (school_id, id),
    FOREIGN KEY (school_id, attendance_mark_id) REFERENCES attendance_marks (school_id, id),
    FOREIGN KEY (school_id, started_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, outcome_by) REFERENCES memberships (school_id, id),
    CONSTRAINT family_contact_attempts_outcome CHECK (
        (outcome IS NULL) = (outcome_by IS NULL) AND (outcome IS NULL) = (outcome_at IS NULL)
        AND (note IS NULL OR outcome IS NOT NULL))
);
CREATE INDEX family_contact_attempts_student ON family_contact_attempts (school_id, student_id, started_at);

SELECT app.enable_tenant_rls('family_contact_attempts');
GRANT SELECT, INSERT ON family_contact_attempts TO manbitna_app;
GRANT UPDATE (outcome, outcome_by, outcome_at, note) ON family_contact_attempts TO manbitna_app;

-- The outcome and the note are set once, while the outcome is still empty; nothing else changes.
CREATE FUNCTION app.family_contact_attempts_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF app.in_maintenance(OLD.school_id) THEN
        RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
    END IF;
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'a contact attempt is never deleted'
            USING ERRCODE = '42501', CONSTRAINT = 'family_contact_attempts_no_delete';
    END IF;
    IF OLD.outcome IS NOT NULL
       OR (to_jsonb(NEW) - 'outcome' - 'outcome_by' - 'outcome_at' - 'note')
          IS DISTINCT FROM (to_jsonb(OLD) - 'outcome' - 'outcome_by' - 'outcome_at' - 'note') THEN
        RAISE EXCEPTION 'the outcome of a contact attempt is set once'
            USING ERRCODE = '42501', CONSTRAINT = 'family_contact_attempts_outcome_frozen';
    END IF;
    RETURN NEW;
END
$$;
REVOKE EXECUTE ON FUNCTION app.family_contact_attempts_guard() FROM PUBLIC;
CREATE TRIGGER family_contact_attempts_guard BEFORE UPDATE OR DELETE ON family_contact_attempts
    FOR EACH ROW EXECUTE FUNCTION app.family_contact_attempts_guard();

-- The transactional outbox (research R12): an event is written in the same transaction as its change,
-- once per dedupe key; the Worker enqueues small id-only chunks and the sweep re-enqueues the lost ones.
-- Delivery (inbox, push) is feature 005's. Rows are kept, as the record of what was emitted.
CREATE TABLE attendance_outbox (
    id            uuid PRIMARY KEY,
    school_id     uuid NOT NULL REFERENCES schools (id),
    kind          outbox_kind NOT NULL,
    -- Built by domain::events; a replayed batch, release or tap finds its key and writes nothing.
    dedupe_key    text NOT NULL CONSTRAINT attendance_outbox_dedupe_key CHECK (btrim(dedupe_key) <> '' AND char_length(dedupe_key) <= 200),
    -- Ids only: no names, no numbers. Recipients are resolved by feature 005 at delivery.
    payload       jsonb NOT NULL
        CONSTRAINT attendance_outbox_payload CHECK (
            jsonb_typeof(payload) = 'object'
            AND NOT jsonb_path_exists(payload,
                '$.** ? (@.type() == "string" && !(@ like_regex "^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"))')),
    created_at    timestamptz NOT NULL DEFAULT now(),
    enqueued_at   timestamptz,
    processed_at  timestamptz,
    -- The number of sweep re-enqueues: at 6 the row is no longer swept.
    attempts      smallint NOT NULL DEFAULT 0 CONSTRAINT attendance_outbox_attempts CHECK (attempts BETWEEN 0 AND 6),
    UNIQUE (school_id, id),
    UNIQUE (school_id, dedupe_key)
);
CREATE INDEX attendance_outbox_unprocessed ON attendance_outbox (school_id, created_at) WHERE processed_at IS NULL;

SELECT app.enable_tenant_rls('attendance_outbox');
GRANT SELECT, INSERT ON attendance_outbox TO manbitna_app;
GRANT UPDATE (enqueued_at, processed_at, attempts) ON attendance_outbox TO manbitna_app;
