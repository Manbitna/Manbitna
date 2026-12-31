-- 066 R8: a timetable change tells people through the feature alerts; `feature_ready_at` is its five minutes.
ALTER TABLE inbox_alert_intents DROP CONSTRAINT inbox_alert_intents_feature_kind_check;
ALTER TABLE inbox_alert_intents ADD CONSTRAINT inbox_alert_intents_feature_kind_check CHECK (feature_kind IN (
    'conversation', 'message', 'assignment', 'suggestion_submission', 'suggestion_decision',
    'progress', 'activity', 'voice_lesson', 'activity_reply', 'tuition_payment', 'timetable_change'
));

-- A lesson added once and undone at once stays silent: its 039 outbox row waits (0150 `not_before`).
GRANT UPDATE (not_before) ON attendance_outbox TO manbitna_app;
