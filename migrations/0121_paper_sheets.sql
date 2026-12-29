-- 0121: teachers on paper (059; data-model.md). Sheets, their events, the way of working and the
-- ready-made choices are insert-only. Who may read or write is Rust (domain): no new app.* function.

CREATE TABLE staff_work_marks (
    id        uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    person_id uuid NOT NULL,
    on_paper  boolean NOT NULL,
    set_by    uuid NOT NULL,
    set_at    timestamptz NOT NULL DEFAULT clock_timestamp(),
    FOREIGN KEY (school_id, person_id) REFERENCES persons (school_id, id),
    FOREIGN KEY (school_id, set_by) REFERENCES memberships (school_id, id)
);
CREATE INDEX staff_work_marks_latest ON staff_work_marks (school_id, person_id, set_at DESC, id DESC);

CREATE TABLE paper_sheets (
    id          uuid PRIMARY KEY,
    school_id   uuid NOT NULL REFERENCES schools (id),
    number      integer NOT NULL CHECK (number >= 1),
    kind        text NOT NULL CHECK (kind IN ('attendance', 'recitation', 'start', 'exercises', 'term', 'availability')),
    layout      smallint NOT NULL CHECK (layout >= 1),
    staff_id    uuid NOT NULL,
    group_id    uuid,
    session_id  uuid,
    term_id     uuid,
    starts_on   date NOT NULL,
    ends_on     date NOT NULL CHECK (ends_on >= starts_on),
    -- What was printed, ids and positions only: entry follows it, not today's roster (FR-050).
    content     jsonb NOT NULL,
    replaces_id uuid,
    created_by  uuid NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT clock_timestamp(),
    UNIQUE (school_id, id),
    UNIQUE (school_id, number),
    UNIQUE (school_id, replaces_id),
    CHECK ((group_id IS NULL) = (kind = 'availability')),
    FOREIGN KEY (school_id, staff_id) REFERENCES staff (school_id, id),
    FOREIGN KEY (school_id, group_id) REFERENCES groups (school_id, id),
    FOREIGN KEY (school_id, session_id) REFERENCES sessions (school_id, id),
    FOREIGN KEY (school_id, term_id) REFERENCES terms (school_id, id),
    FOREIGN KEY (school_id, replaces_id) REFERENCES paper_sheets (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id)
);
CREATE INDEX paper_sheets_teacher ON paper_sheets (school_id, staff_id, starts_on DESC);

CREATE TABLE paper_sheet_events (
    id                  uuid PRIMARY KEY,
    school_id           uuid NOT NULL REFERENCES schools (id),
    sheet_id            uuid NOT NULL,
    kind                text NOT NULL CHECK (kind IN ('printed', 'returned', 'return_undone', 'entered', 'finished')),
    page                smallint CHECK (page >= 1),
    actor_membership_id uuid NOT NULL,
    at                  timestamptz NOT NULL DEFAULT clock_timestamp(),
    CHECK ((page IS NOT NULL) = (kind = 'returned')),
    FOREIGN KEY (school_id, sheet_id) REFERENCES paper_sheets (school_id, id),
    FOREIGN KEY (school_id, actor_membership_id) REFERENCES memberships (school_id, id)
);
CREATE INDEX paper_sheet_events_sheet ON paper_sheet_events (school_id, sheet_id, at);

CREATE TABLE paper_choices (
    id                  uuid PRIMARY KEY,
    school_id           uuid NOT NULL REFERENCES schools (id),
    labels              text[] NOT NULL CHECK (cardinality(labels) = 9),
    actor_membership_id uuid NOT NULL,
    recorded_at         timestamptz NOT NULL DEFAULT clock_timestamp(),
    FOREIGN KEY (school_id, actor_membership_id) REFERENCES memberships (school_id, id)
);
CREATE INDEX paper_choices_latest ON paper_choices (school_id, recorded_at DESC, id DESC);

SELECT app.enable_tenant_rls(t::regclass)
  FROM unnest(ARRAY['staff_work_marks', 'paper_sheets', 'paper_sheet_events', 'paper_choices']) t;
GRANT SELECT, INSERT ON staff_work_marks, paper_sheets, paper_sheet_events, paper_choices TO manbitna_app;

-- Which sheet a record was entered from, and so in whose name (research R1).
DO $$
DECLARE t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['progress_lessons', 'progress_practice', 'progress_exercises', 'progress_handins',
                             'progress_notes', 'progress_goals', 'progress_preferences', 'registers']
    LOOP
        EXECUTE format('ALTER TABLE %I ADD COLUMN sheet_id uuid,
            ADD FOREIGN KEY (school_id, sheet_id) REFERENCES paper_sheets (school_id, id)', t);
    END LOOP;
END $$;

ALTER TABLE progress_lessons ADD COLUMN grade_word text
    CHECK (grade_word IN ('mastered', 'memorized', 'revision')),
    ADD CHECK (grade_word IS NULL OR mark IS NOT NULL);
-- Where the pupil starts, before any recitation (FR-033).
ALTER TABLE progress_preferences ADD COLUMN start_pos integer CHECK (start_pos BETWEEN 1000 AND 6214999);
ALTER TABLE behaviour_notes ADD COLUMN written_by uuid,
    ADD FOREIGN KEY (school_id, written_by) REFERENCES persons (school_id, id);
ALTER POLICY behaviour_notes_readers ON behaviour_notes USING (
    app.behaviour_note_readable(author_membership_id)
    OR ((SELECT app.current_actor_role()) = 'teacher' AND written_by = (SELECT app.current_person_id())));

-- An entry from paper after the day itself does not alert families (FR-021, research R7).
ALTER TABLE registers ADD COLUMN quiet boolean NOT NULL DEFAULT false,
    ADD CONSTRAINT registers_sheet_with_submission CHECK (status = 'submitted' OR (sheet_id IS NULL AND NOT quiet));
GRANT UPDATE (sheet_id, quiet) ON registers TO manbitna_app;

CREATE OR REPLACE FUNCTION app.registers_guard() RETURNS trigger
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
           OR NEW.roster_size IS DISTINCT FROM OLD.roster_size OR NEW.late_reason IS DISTINCT FROM OLD.late_reason
           OR NEW.sheet_id IS DISTINCT FROM OLD.sheet_id OR NEW.quiet IS DISTINCT FROM OLD.quiet THEN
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
CREATE OR REPLACE FUNCTION app.capture_feature_push() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, public, pg_temp AS $$
DECLARE
    feature text;
    source uuid;
    version_num integer := 0;
    ready timestamptz := statement_timestamp();
    intent uuid;
BEGIN
    IF app.current_actor_kind() IS DISTINCT FROM 'user' OR NEW.school_id IS DISTINCT FROM app.current_school_id() THEN
        RETURN NEW;
    END IF;
    CASE TG_TABLE_NAME
        WHEN 'conversation_posts' THEN
            IF NEW.kind = 'correction' THEN RETURN NEW; END IF;
            feature := 'conversation'; source := NEW.id;
        WHEN 'inbox_messages' THEN
            feature := 'message'; source := NEW.id;
        WHEN 'inbox_thread_events' THEN
            IF NEW.kind <> 'assigned' OR NEW.reason = 'default_assignment' THEN RETURN NEW; END IF;
            feature := 'assignment'; source := NEW.id;
        WHEN 'suggestions' THEN
            feature := 'suggestion_submission'; source := NEW.id;
        WHEN 'suggestion_events' THEN
            IF NEW.state NOT IN ('adopted', 'deferred') THEN RETURN NEW; END IF;
            feature := 'suggestion_decision'; source := NEW.suggestion_id; version_num := NEW.version;
        ELSE
            -- An office entry from a teacher's sheet tells families as the teacher's own would (059 research R6).
            IF app.current_actor_role() IS DISTINCT FROM 'teacher' AND NEW.sheet_id IS NULL THEN RETURN NEW; END IF;
            feature := 'progress'; source := NEW.id;
            IF TG_TABLE_NAME = 'progress_lessons' THEN
                IF NEW.id <> NEW.root_id AND EXISTS (
                    SELECT FROM (SELECT * FROM progress_lessons l
                        WHERE l.school_id = NEW.school_id AND l.root_id = NEW.root_id AND l.position < NEW.position
                        ORDER BY l.position DESC LIMIT 1) prior
                    WHERE (prior.from_pos, prior.to_pos, prior.taught_on, prior.kind, prior.mark, prior.errors,
                           prior.prompts, prior.target, prior.voided) IS NOT DISTINCT FROM
                          (NEW.from_pos, NEW.to_pos, NEW.taught_on, NEW.kind, NEW.mark, NEW.errors,
                           NEW.prompts, NEW.target, NEW.voided)
                ) THEN RETURN NEW; END IF;
            ELSIF TG_TABLE_NAME = 'progress_notes' THEN
                IF EXISTS (
                    SELECT FROM (SELECT n.feedback, n.home_activity FROM progress_notes n
                        WHERE n.school_id = NEW.school_id AND n.student_id = NEW.student_id
                          AND n.term_id = NEW.term_id AND n.position < NEW.position
                        ORDER BY n.position DESC LIMIT 1) prior
                    WHERE (prior.feedback, prior.home_activity) = (NEW.feedback, NEW.home_activity)
                ) THEN RETURN NEW; END IF;
            END IF;
    END CASE;

    IF EXISTS (SELECT FROM inbox_feature_sources WHERE school_id = NEW.school_id
        AND source_table = TG_TABLE_NAME AND source_id = source AND source_version = version_num) THEN
        RETURN NEW;
    END IF;
    IF feature IN ('suggestion_submission', 'progress') THEN
        -- Use the clock after acquiring the lock so a writer cannot append to a dispatched window.
        PERFORM pg_advisory_xact_lock(hashtextextended(NEW.school_id::text || feature, 37084));
        ready := date_bin(interval '15 minutes', clock_timestamp(), '2000-01-01 UTC'::timestamptz) + interval '15 minutes';
        SELECT id INTO intent FROM inbox_alert_intents WHERE school_id = NEW.school_id
            AND feature_kind = feature AND feature_ready_at = ready;
    END IF;
    IF intent IS NULL THEN
        intent := app.uuid_v7();
        INSERT INTO inbox_alert_intents (id, school_id, revision, kind, feature_kind, feature_ready_at)
        VALUES (intent, NEW.school_id, 1, 'publication', feature, ready);
    END IF;
    INSERT INTO inbox_feature_sources (school_id, intent_id, source_table, source_id, source_version)
    VALUES (NEW.school_id, intent, TG_TABLE_NAME, source, version_num) ON CONFLICT DO NOTHING;
    RETURN NEW;
END $$;
