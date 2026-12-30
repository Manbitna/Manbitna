-- 0147: sheet photo reading provenance (060; data-model.md). Records whether an entry came from an
-- on-device photo reading confirmed by the office. No new tables or app.* callable functions.

ALTER TABLE registers
    ADD COLUMN from_photo boolean NOT NULL DEFAULT false,
    ADD CONSTRAINT registers_from_photo_with_sheet CHECK (NOT from_photo OR sheet_id IS NOT NULL);

ALTER TABLE registers
    DROP CONSTRAINT registers_sheet_with_submission,
    ADD CONSTRAINT registers_sheet_with_submission CHECK (status = 'submitted' OR (sheet_id IS NULL AND NOT quiet AND NOT from_photo));

GRANT UPDATE (sheet_id, quiet, from_photo) ON registers TO manbitna_app;

DO $$
DECLARE t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['progress_lessons', 'progress_practice', 'progress_exercises', 'progress_handins',
                             'progress_notes', 'progress_goals', 'progress_preferences']
    LOOP
        EXECUTE format(
            'ALTER TABLE %I ADD COLUMN from_photo boolean NOT NULL DEFAULT false, '
            'ADD CONSTRAINT %I CHECK (NOT from_photo OR sheet_id IS NOT NULL)',
            t, t || '_from_photo_with_sheet'
        );
    END LOOP;
END $$;

ALTER TABLE paper_sheet_events
    ADD COLUMN from_photo boolean NOT NULL DEFAULT false,
    ADD CONSTRAINT paper_sheet_events_from_photo_entered CHECK (NOT from_photo OR kind = 'entered');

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
           OR NEW.sheet_id IS DISTINCT FROM OLD.sheet_id OR NEW.quiet IS DISTINCT FROM OLD.quiet
           OR NEW.from_photo IS DISTINCT FROM OLD.from_photo THEN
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
