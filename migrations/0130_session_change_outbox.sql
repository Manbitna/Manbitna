-- 0130: 003 FR-025, enum value. One row per publication of one-off changes or holidays whose families are to be
-- told; the payload is an id only: {publication_id}. The queue writes the notices and marks the row processed in
-- one transaction, so no table of sent notices is needed.
ALTER TYPE outbox_kind ADD VALUE IF NOT EXISTS 'session_change.notify';
