-- 0085: notification categories for 038, 039 and 040 (037 FR-015 to FR-022, amended 2026-12-20).
-- The mandatory urgent category never gets a preference row (FR-002); the two optional ones may.
ALTER TABLE notification_preferences DROP CONSTRAINT notification_preferences_category_check;
ALTER TABLE notification_preferences ADD CONSTRAINT notification_preferences_category_check CHECK (category IN (
    'school_notices', 'private_messages', 'register_reminders', 'attendance',
    'conversations', 'suggestions', 'student_progress', 'teacher_notes', 'extra_sessions'
));

-- An alert may name its inventory row (domain::notifications::Event): its category and wording then
-- come from that row instead of the notice's flags. The actor is never pushed (FR-004).
ALTER TABLE inbox_alert_intents
    ADD COLUMN event text CHECK (event ~ '^[a-z][a-z_]{0,62}$'),
    ADD COLUMN category text CHECK (category IN (
        'essential_notices', 'cover_action', 'school_notices', 'private_messages', 'register_reminders',
        'attendance', 'conversations', 'suggestions', 'student_progress',
        'urgent_presence_requests', 'teacher_notes', 'extra_sessions'
    )),
    ADD COLUMN actor_id uuid,
    ADD CONSTRAINT inbox_alert_intents_event_category CHECK ((event IS NULL) = (category IS NULL)),
    ADD CONSTRAINT inbox_alert_intents_actor FOREIGN KEY (school_id, actor_id) REFERENCES memberships (school_id, id);
