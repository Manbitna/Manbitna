-- 0103: insurance status (049; data-model.md). Insert-only: the latest mark of a person is their
-- status, no mark means not insured. Who may read or write is Rust (domain): no new app.* function.

CREATE TABLE insurance_marks (
    -- uuid, not an identity: the demo copy maps ids.
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    person_id uuid NOT NULL,
    insured boolean NOT NULL,
    set_by uuid NOT NULL,
    set_at timestamptz NOT NULL DEFAULT clock_timestamp(),
    FOREIGN KEY (school_id, person_id) REFERENCES persons (school_id, id),
    FOREIGN KEY (school_id, set_by) REFERENCES memberships (school_id, id)
);
CREATE INDEX insurance_marks_latest ON insurance_marks (school_id, person_id, set_at DESC, id DESC);

SELECT app.enable_tenant_rls('insurance_marks'::regclass);
GRANT SELECT, INSERT ON insurance_marks TO manbitna_app;
