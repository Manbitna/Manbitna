-- 040 FR-045: a follow-up closed as done, told apart from a cancelled one in the history. Alone in its file: a
-- new enum value cannot be used in the transaction that adds it.
ALTER TYPE behaviour_event_kind ADD VALUE 'follow_up_done' AFTER 'follow_up_set';
