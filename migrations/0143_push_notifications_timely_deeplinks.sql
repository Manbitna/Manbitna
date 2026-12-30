-- 0143: 037 amendment (2026-12-30) — timely pushes, direct deeplinks and parity fixes.
-- Adds the optional guardian-only tuition category, the activity_reply and tuition_payment
-- feature kinds, the presence_answered staff alert event, fixes behaviour-note replies in
-- app.capture_feature_push(), attaches the payments trigger, and completes
-- app.staff_web_alert_allowed for session, presence and teacher pupil-absence alerts.

ALTER TABLE notification_preferences DROP CONSTRAINT notification_preferences_category_check;
ALTER TABLE notification_preferences ADD CONSTRAINT notification_preferences_category_check CHECK (category IN (
    'school_notices', 'private_messages', 'register_reminders', 'attendance',
    'conversations', 'suggestions', 'student_progress', 'teacher_notes', 'extra_sessions',
    'voice_lessons', 'tuition'
));

ALTER TABLE notification_email_preferences DROP CONSTRAINT notification_email_preferences_category_check;
ALTER TABLE notification_email_preferences ADD CONSTRAINT notification_email_preferences_category_check CHECK (category IN (
    'essential_notices', 'cover_action', 'school_notices', 'private_messages', 'register_reminders',
    'attendance', 'conversations', 'suggestions', 'student_progress', 'urgent_presence_requests',
    'teacher_notes', 'extra_sessions', 'voice_lessons', 'tuition'
));

ALTER TABLE inbox_alert_intents DROP CONSTRAINT inbox_alert_intents_category_check;
ALTER TABLE inbox_alert_intents ADD CONSTRAINT inbox_alert_intents_category_check CHECK (category IN (
    'essential_notices', 'cover_action', 'school_notices', 'private_messages', 'register_reminders',
    'attendance', 'conversations', 'suggestions', 'student_progress', 'urgent_presence_requests',
    'teacher_notes', 'extra_sessions', 'voice_lessons', 'tuition'
));

ALTER TABLE inbox_alert_intents DROP CONSTRAINT inbox_alert_intents_feature_kind_check;
ALTER TABLE inbox_alert_intents ADD CONSTRAINT inbox_alert_intents_feature_kind_check CHECK (feature_kind IN (
    'conversation', 'message', 'assignment', 'suggestion_submission', 'suggestion_decision',
    'progress', 'activity', 'voice_lesson', 'activity_reply', 'tuition_payment'
));

DROP INDEX inbox_feature_window;
CREATE UNIQUE INDEX inbox_feature_window ON inbox_alert_intents (school_id, feature_kind, feature_ready_at)
    WHERE feature_kind IN ('suggestion_submission', 'progress', 'activity_reply');

ALTER TABLE staff_alerts DROP CONSTRAINT staff_alerts_event_check;
ALTER TABLE staff_alerts ADD CONSTRAINT staff_alerts_event_check CHECK (event IN (
    'urgent_request_escalated', 'presence_answered',
    'note_to_direction', 'note_answered_to_author',
    'extra_session_by_teacher', 'extra_session_for_teacher',
    'session_cancelled_by_teacher', 'session_changed_by_office',
    'pupil_absence_reported', 'pupil_absence_changed', 'pupil_absence_cancelled'
));

ALTER TABLE staff_alerts DROP CONSTRAINT staff_alerts_category_check;
ALTER TABLE staff_alerts ADD CONSTRAINT staff_alerts_category_check CHECK (category IN (
    'urgent_presence_requests', 'teacher_notes', 'extra_sessions', 'cover_action', 'attendance'
));

-- Replace 0121's trigger function:
--   1. Behaviour-note replies: suppress private_messages push when a guardian replies
--      (behaviour::alerts::family_answered emits the single teacher_notes staff alert), and
--      emit author_answer_to_family under teacher_notes when the author replies back.
--   2. Tuition payments (006): record a tuition_payment feature intent for kind = 'payment'.
CREATE OR REPLACE FUNCTION app.capture_feature_push() RETURNS trigger
LANGUAGE plpgsql SET search_path = pg_catalog, public, pg_temp AS $$
DECLARE
    feature text;
    source uuid;
    version_num integer := 0;
    ready timestamptz := statement_timestamp();
    intent uuid;
    alert_event text;
    alert_category text;
    is_behaviour_thread boolean := false;
BEGIN
    IF app.current_actor_kind() IS DISTINCT FROM 'user' OR NEW.school_id IS DISTINCT FROM app.current_school_id() THEN
        RETURN NEW;
    END IF;
    CASE TG_TABLE_NAME
        WHEN 'conversation_posts' THEN
            IF NEW.kind = 'correction' THEN RETURN NEW; END IF;
            feature := 'conversation'; source := NEW.id;
        WHEN 'inbox_messages' THEN
            SELECT EXISTS (
                SELECT FROM public.inbox_threads t
                JOIN public.inbox_child_items ci
                  ON ci.school_id = t.school_id AND ci.notice_id = t.notice_id AND ci.item_type = 'behaviour_note'
                WHERE t.school_id = NEW.school_id AND t.id = NEW.thread_id
            ) INTO is_behaviour_thread;
            IF is_behaviour_thread THEN
                IF app.current_actor_role() = 'guardian' THEN
                    RETURN NEW;
                END IF;
                alert_event := 'author_answer_to_family';
                alert_category := 'teacher_notes';
            END IF;
            feature := 'message'; source := NEW.id;
        WHEN 'inbox_thread_events' THEN
            IF NEW.kind <> 'assigned' OR NEW.reason = 'default_assignment' THEN RETURN NEW; END IF;
            feature := 'assignment'; source := NEW.id;
        WHEN 'suggestions' THEN
            feature := 'suggestion_submission'; source := NEW.id;
        WHEN 'suggestion_events' THEN
            IF NEW.state NOT IN ('adopted', 'deferred') THEN RETURN NEW; END IF;
            feature := 'suggestion_decision'; source := NEW.suggestion_id; version_num := NEW.version;
        WHEN 'payments' THEN
            IF NEW.kind <> 'payment' THEN RETURN NEW; END IF;
            feature := 'tuition_payment'; source := NEW.id;
            alert_event := 'tuition_payment_recorded';
            alert_category := 'tuition';
        ELSE
            -- An office entry from a teacher's sheet tells families as the teacher's own would (061 research R6).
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
        INSERT INTO inbox_alert_intents (id, school_id, revision, kind, feature_kind, feature_ready_at, event, category, actor_id)
        VALUES (intent, NEW.school_id, 1, 'publication', feature, ready, alert_event, alert_category, app.current_membership_id());
    END IF;
    INSERT INTO inbox_feature_sources (school_id, intent_id, source_table, source_id, source_version)
    VALUES (NEW.school_id, intent, TG_TABLE_NAME, source, version_num) ON CONFLICT DO NOTHING;
    RETURN NEW;
END $$;

CREATE TRIGGER capture_feature_push AFTER INSERT ON payments
    FOR EACH ROW EXECUTE FUNCTION app.capture_feature_push();

-- Complete 0139's function with session_cancelled_by_teacher, session_changed_by_office,
-- presence_answered, and teacher pupil_absence_* routes (session / student).
CREATE OR REPLACE FUNCTION app.staff_web_alert_allowed(p_alert uuid) RETURNS boolean
LANGUAGE sql STABLE SECURITY DEFINER
SET search_path = pg_catalog, public, pg_temp AS $$
    SELECT coalesce((
        SELECT CASE a.event
          WHEN 'urgent_request_escalated' THEN m.role IN ('director', 'administrator') AND EXISTS (
            SELECT FROM public.presence_requests p
            JOIN public.presence_request_events e ON e.school_id = p.school_id AND e.request_id = p.id
              AND e.kind = 'escalated' AND e.level = p.escalation_level
            WHERE p.school_id = a.school_id AND p.id = a.target_id AND p.state = 'open'
              AND e.data->>'target' = m.id::text
              AND NOT EXISTS (SELECT FROM public.presence_request_events c WHERE c.school_id = p.school_id
                  AND c.request_id = p.id AND c.kind = 'called')
          )
          WHEN 'presence_answered' THEN m.role IN ('director', 'administrator') AND EXISTS (
            SELECT FROM public.presence_requests p
            WHERE p.school_id = a.school_id AND p.id = a.target_id
          )
          WHEN 'note_to_direction' THEN m.role = 'director' AND EXISTS (
            SELECT FROM public.behaviour_notes n WHERE n.school_id = a.school_id AND n.id = a.target_id
              AND n.audience IN ('direction', 'both')
              AND NOT EXISTS (SELECT FROM public.behaviour_note_events e WHERE e.school_id = n.school_id
                  AND e.note_id = n.id AND e.kind = 'withdrawn')
          )
          WHEN 'note_answered_to_author' THEN
            (m.role = 'director' AND EXISTS (
              SELECT FROM public.behaviour_notes n
              WHERE n.school_id = a.school_id AND n.id = a.target_id AND n.author_membership_id = m.id
            ))
            OR (m.role = 'teacher' AND EXISTS (
              SELECT FROM public.behaviour_notes n
              JOIN public.group_enrolments enrol ON enrol.school_id = n.school_id AND enrol.student_id = n.student_id
                AND daterange(enrol.starts_on, enrol.ends_on) @> day.local_date
              JOIN public.staff st ON st.school_id = n.school_id AND st.person_id = m.person_id
                AND daterange(st.starts_on, st.ends_on) @> day.local_date
              WHERE n.school_id = a.school_id AND n.id = a.target_id AND n.author_membership_id = m.id
                AND (EXISTS (SELECT FROM public.teaching_assignments t WHERE t.school_id = n.school_id
                      AND t.group_id = enrol.group_id AND t.staff_id = st.id
                      AND daterange(t.starts_on, t.ends_on) @> day.local_date)
                  OR EXISTS (SELECT FROM public.cover_assignments c JOIN public.sessions s
                      ON s.school_id = c.school_id AND s.id = c.session_id
                      WHERE c.school_id = n.school_id AND c.substitute_staff_id = st.id AND c.ended_at IS NULL
                        AND s.group_id = enrol.group_id AND s.session_date = day.local_date))
            ))
          WHEN 'extra_session_by_teacher' THEN m.role IN ('director', 'administrator') AND EXISTS (
            SELECT FROM public.extra_sessions x WHERE x.school_id = a.school_id AND x.session_id = a.target_id
          )
          WHEN 'extra_session_for_teacher' THEN m.role = 'teacher' AND EXISTS (
            SELECT FROM public.extra_sessions x
            JOIN public.sessions s ON s.school_id = x.school_id AND s.id = x.session_id
            JOIN public.teaching_assignments t ON t.school_id = s.school_id AND t.group_id = s.group_id
              AND daterange(t.starts_on, t.ends_on) @> s.session_date
            JOIN public.staff st ON st.school_id = t.school_id AND st.id = t.staff_id AND st.person_id = m.person_id
            WHERE x.school_id = a.school_id AND x.session_id = a.target_id
          )
          WHEN 'session_cancelled_by_teacher' THEN m.role IN ('director', 'administrator') AND EXISTS (
            SELECT FROM public.sessions s WHERE s.school_id = a.school_id AND s.id = a.target_id
          )
          WHEN 'session_changed_by_office' THEN m.role = 'teacher' AND EXISTS (
            SELECT FROM public.sessions s WHERE s.school_id = a.school_id AND s.id = a.target_id
          )
          -- 059: direction always while pupil is enrolled; teachers while assigned/covering the session or reaching the pupil.
          WHEN 'pupil_absence_reported' THEN
            (m.role IN ('director', 'administrator') AND enrolled.yes)
            OR (m.role = 'teacher' AND CASE a.route
                WHEN 'session' THEN EXISTS (
                  SELECT FROM public.sessions s
                  LEFT JOIN app.session_teacher_of_record tor ON tor.school_id = s.school_id AND tor.session_id = s.id
                  JOIN public.staff st ON st.school_id = s.school_id AND st.person_id = m.person_id
                    AND daterange(st.starts_on, st.ends_on) @> day.local_date
                  WHERE s.school_id = a.school_id AND s.id = a.target_id
                    AND (s.teacher_id = st.id OR tor.staff_id = st.id)
                )
                ELSE enrolled.yes AND a.target_id IN (SELECT app.student_ids_in_reach(m.id, day.local_date))
              END)
          WHEN 'pupil_absence_changed' THEN
            (m.role IN ('director', 'administrator') AND enrolled.yes)
            OR (m.role = 'teacher' AND CASE a.route
                WHEN 'session' THEN EXISTS (
                  SELECT FROM public.sessions s
                  LEFT JOIN app.session_teacher_of_record tor ON tor.school_id = s.school_id AND tor.session_id = s.id
                  JOIN public.staff st ON st.school_id = s.school_id AND st.person_id = m.person_id
                    AND daterange(st.starts_on, st.ends_on) @> day.local_date
                  WHERE s.school_id = a.school_id AND s.id = a.target_id
                    AND (s.teacher_id = st.id OR tor.staff_id = st.id)
                )
                ELSE enrolled.yes AND a.target_id IN (SELECT app.student_ids_in_reach(m.id, day.local_date))
              END)
          WHEN 'pupil_absence_cancelled' THEN
            (m.role IN ('director', 'administrator') AND enrolled.yes)
            OR (m.role = 'teacher' AND CASE a.route
                WHEN 'session' THEN EXISTS (
                  SELECT FROM public.sessions s
                  LEFT JOIN app.session_teacher_of_record tor ON tor.school_id = s.school_id AND tor.session_id = s.id
                  JOIN public.staff st ON st.school_id = s.school_id AND st.person_id = m.person_id
                    AND daterange(st.starts_on, st.ends_on) @> day.local_date
                  WHERE s.school_id = a.school_id AND s.id = a.target_id
                    AND (s.teacher_id = st.id OR tor.staff_id = st.id)
                )
                ELSE enrolled.yes AND a.target_id IN (SELECT app.student_ids_in_reach(m.id, day.local_date))
              END)
          ELSE false END
        FROM public.staff_alerts a
        JOIN public.schools school ON school.id = a.school_id AND school.status = 'active'
        CROSS JOIN LATERAL (SELECT (now() AT TIME ZONE school.timezone)::date AS local_date) day
        JOIN public.memberships m ON m.school_id = a.school_id AND m.id = a.membership_id AND m.status = 'active'
          AND daterange(m.starts_on, m.ends_on) @> day.local_date
        CROSS JOIN LATERAL (SELECT EXISTS (SELECT FROM public.students s WHERE s.school_id = a.school_id
            AND s.id = a.target_id AND s.status = 'enrolled') AS yes) enrolled
        WHERE a.school_id = app.current_school_id() AND a.id = p_alert
          AND (app.current_actor_kind() = 'system' OR a.membership_id = app.current_membership_id())
    ), false)
$$;
