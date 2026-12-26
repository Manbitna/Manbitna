ALTER TABLE inbox_alert_intents DROP CONSTRAINT inbox_alert_intents_feature_kind_check;
ALTER TABLE inbox_alert_intents ADD CONSTRAINT inbox_alert_intents_feature_kind_check CHECK (feature_kind IN (
    'conversation', 'message', 'assignment', 'suggestion_submission', 'suggestion_decision', 'progress', 'activity',
    'voice_lesson'
));
ALTER TABLE inbox_alert_intents DROP CONSTRAINT inbox_alert_intents_category_check;
ALTER TABLE inbox_alert_intents ADD CONSTRAINT inbox_alert_intents_category_check CHECK (category IN (
    'essential_notices', 'cover_action', 'school_notices', 'private_messages', 'register_reminders',
    'attendance', 'conversations', 'suggestions', 'student_progress', 'urgent_presence_requests',
    'teacher_notes', 'extra_sessions', 'voice_lessons'
));
