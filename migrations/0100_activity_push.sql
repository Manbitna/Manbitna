-- 047 US4, US6: a supervisor has no family notice, so their alerts go through 037's feature pushes
-- (ids only; the audience is read again at dispatch).
ALTER TABLE inbox_alert_intents DROP CONSTRAINT inbox_alert_intents_feature_kind_check;
ALTER TABLE inbox_alert_intents ADD CONSTRAINT inbox_alert_intents_feature_kind_check CHECK (feature_kind IN (
    'conversation', 'message', 'assignment', 'suggestion_submission', 'suggestion_decision', 'progress', 'activity'
));
