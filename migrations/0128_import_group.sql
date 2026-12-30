-- 0128: the group an imported pupil starts in (feature 002 FR-024; data-model.md Import row). Forward-only.
--
-- The label typed in the file is matched in Rust when a chunk is staged, because names are normalised
-- there only; the payload is erased when the batch ends, so the row keeps the group, which is not
-- personal data. The memberships are written by feature 003's module after each applied chunk.

ALTER TABLE import_rows
    ADD COLUMN group_id uuid,
    ADD CONSTRAINT import_rows_group_same_school FOREIGN KEY (school_id, group_id) REFERENCES groups (school_id, id);
GRANT UPDATE (group_id) ON import_rows TO manbitna_app;
