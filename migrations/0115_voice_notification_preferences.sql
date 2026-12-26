ALTER TABLE notification_preferences DROP CONSTRAINT notification_preferences_category_check;
ALTER TABLE notification_preferences ADD CONSTRAINT notification_preferences_category_check CHECK (category IN (
    'school_notices', 'private_messages', 'register_reminders', 'attendance',
    'conversations', 'suggestions', 'student_progress', 'teacher_notes', 'extra_sessions',
    'voice_lessons'
));

ALTER TABLE notification_email_preferences DROP CONSTRAINT notification_email_preferences_category_check;
ALTER TABLE notification_email_preferences ADD CONSTRAINT notification_email_preferences_category_check CHECK (category IN (
    'essential_notices', 'cover_action', 'school_notices', 'private_messages', 'register_reminders',
    'attendance', 'conversations', 'suggestions', 'student_progress', 'urgent_presence_requests',
    'teacher_notes', 'extra_sessions', 'voice_lessons'
));
