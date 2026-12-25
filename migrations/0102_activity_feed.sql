-- 047 FR-027: the direction's notification centre lists families' answers and supervisors' replies.
ALTER TABLE notification_center_entries DROP CONSTRAINT notification_center_entries_event_kind_check;
ALTER TABLE notification_center_entries ADD CONSTRAINT notification_center_entries_event_kind_check CHECK (event_kind IN (
    'presence_escalation', 'cover_work', 'behaviour_note', 'suggestion_submitted', 'extra_session', 'activity_reply'
));
