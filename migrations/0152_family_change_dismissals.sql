-- 066 R10: «فهمت» on the family Home card, one row for a guardian, a child and an item. The card itself is a read.
CREATE TYPE family_change_source AS ENUM ('timetable_change', 'session_cancellation', 'extra_session');
CREATE TABLE family_change_dismissals (
    school_id     uuid NOT NULL REFERENCES schools (id),
    membership_id uuid NOT NULL,
    student_id    uuid NOT NULL,
    source        family_change_source NOT NULL,
    -- One of three tables, so no foreign key.
    source_id     uuid NOT NULL,
    dismissed_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (school_id, membership_id, student_id, source, source_id),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, student_id) REFERENCES students (school_id, id)
);
SELECT app.enable_tenant_rls('family_change_dismissals');
-- A guardian reads and writes only their own rows.
CREATE POLICY own_rows ON family_change_dismissals AS RESTRICTIVE TO manbitna_app
    USING (membership_id = app.current_membership_id()) WITH CHECK (membership_id = app.current_membership_id());
GRANT SELECT, INSERT ON family_change_dismissals TO manbitna_app;
GRANT UPDATE (dismissed_at) ON family_change_dismissals TO manbitna_app;
