-- 037 FR-001, FR-004, FR-011–012. Source writes record references only.
ALTER TABLE inbox_alert_intents
    ALTER COLUMN notice_id DROP NOT NULL,
    DROP CONSTRAINT inbox_alert_intents_school_id_cursor_recipient_id_fkey,
    ADD COLUMN feature_kind text CHECK (feature_kind IN (
        'conversation', 'message', 'assignment', 'suggestion_submission', 'suggestion_decision', 'progress'
    )),
    ADD COLUMN feature_ready_at timestamptz,
    ADD CHECK ((notice_id IS NULL) = (feature_kind IS NOT NULL)),
    ADD CHECK ((feature_ready_at IS NOT NULL) = (feature_kind IS NOT NULL));

CREATE UNIQUE INDEX inbox_feature_window ON inbox_alert_intents (school_id, feature_kind, feature_ready_at)
    WHERE feature_kind IN ('suggestion_submission', 'progress');

ALTER TABLE inbox_dispatches
    ALTER COLUMN recipient_id DROP NOT NULL,
    ADD COLUMN feature_membership_id uuid,
    ADD COLUMN feature_pupil_id uuid,
    ADD FOREIGN KEY (school_id, feature_membership_id) REFERENCES memberships (school_id, id),
    ADD FOREIGN KEY (school_id, feature_pupil_id) REFERENCES students (school_id, id),
    ADD CHECK ((recipient_id IS NULL) = (feature_membership_id IS NOT NULL)),
    ADD CHECK (feature_membership_id IS NULL OR channel = 'push'),
    ADD CHECK (feature_pupil_id IS NULL OR feature_membership_id IS NOT NULL);

-- The old uniqueness constraint still deduplicates notice deliveries. Feature rows use their own key.
DO $$
DECLARE old_key text;
BEGIN
    SELECT conname INTO STRICT old_key FROM pg_constraint
    WHERE conrelid = 'inbox_dispatches'::regclass
      AND pg_get_constraintdef(oid) LIKE 'UNIQUE NULLS NOT DISTINCT (school_id, intent_id, recipient_id, channel, target_id)%';
    EXECUTE format('ALTER TABLE inbox_dispatches DROP CONSTRAINT %I', old_key);
END $$;
CREATE UNIQUE INDEX inbox_notice_dispatch ON inbox_dispatches (school_id, intent_id, recipient_id, channel, target_id)
    NULLS NOT DISTINCT WHERE recipient_id IS NOT NULL;
CREATE UNIQUE INDEX inbox_feature_dispatch ON inbox_dispatches
    (school_id, intent_id, feature_membership_id, feature_pupil_id, target_id)
    NULLS NOT DISTINCT WHERE feature_membership_id IS NOT NULL;

CREATE TABLE inbox_feature_sources (
    school_id uuid NOT NULL REFERENCES schools (id),
    intent_id uuid NOT NULL,
    source_table text NOT NULL,
    source_id uuid NOT NULL,
    source_version integer NOT NULL DEFAULT 0,
    PRIMARY KEY (school_id, source_table, source_id, source_version),
    FOREIGN KEY (school_id, intent_id) REFERENCES inbox_alert_intents (school_id, id)
);
CREATE INDEX inbox_feature_sources_intent ON inbox_feature_sources (school_id, intent_id);
SELECT app.enable_tenant_rls('inbox_feature_sources');
GRANT SELECT, INSERT ON inbox_feature_sources TO manbitna_app;

ALTER TABLE conversation_participation ADD COLUMN push_opted_in boolean NOT NULL DEFAULT false;
GRANT UPDATE (push_opted_in) ON conversation_participation TO manbitna_app;

-- Existing access rules still restrict user reads to the author and directors.
ALTER POLICY suggestions_private ON suggestions USING (
    (SELECT app.current_actor_kind()) = 'system'
    OR (SELECT app.current_actor_role()) = 'director'
    OR (author_person_id = (SELECT app.current_person_id()) AND author_role::text = (SELECT app.current_actor_role()))
);

CREATE FUNCTION app.capture_feature_push() RETURNS trigger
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
            IF app.current_actor_role() IS DISTINCT FROM 'teacher' THEN RETURN NEW; END IF;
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
REVOKE EXECUTE ON FUNCTION app.capture_feature_push() FROM PUBLIC;

DO $$
DECLARE source text;
BEGIN
    FOREACH source IN ARRAY ARRAY['conversation_posts', 'inbox_messages', 'inbox_thread_events',
        'suggestions', 'suggestion_events', 'progress_lessons', 'progress_practice',
        'progress_exercises', 'progress_handins', 'progress_notes']
    LOOP
        EXECUTE format('CREATE TRIGGER capture_feature_push AFTER INSERT ON %I
            FOR EACH ROW EXECUTE FUNCTION app.capture_feature_push()', source);
    END LOOP;
END $$;
