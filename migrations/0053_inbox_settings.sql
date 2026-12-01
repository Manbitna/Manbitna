-- 005 FR-017, FR-021 and FR-022: school communication policy.

CREATE TABLE inbox_settings (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL UNIQUE REFERENCES schools (id),
    office_primary_id uuid,
    office_backup_id uuid,
    urgent_primary_id uuid,
    urgent_backup_id uuid,
    student_question_ages int4range[] NOT NULL DEFAULT '{}',
    sender_corrections boolean NOT NULL DEFAULT true,
    FOREIGN KEY (school_id, office_primary_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, office_backup_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, urgent_primary_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, urgent_backup_id) REFERENCES memberships (school_id, id),
    CHECK (office_primary_id IS NULL OR office_backup_id IS NULL OR office_primary_id <> office_backup_id),
    CHECK (urgent_primary_id IS NULL OR urgent_backup_id IS NULL OR urgent_primary_id <> urgent_backup_id)
);

SELECT app.enable_tenant_rls('inbox_settings');
GRANT SELECT, INSERT ON inbox_settings TO manbitna_app;
GRANT UPDATE (office_primary_id, office_backup_id, urgent_primary_id, urgent_backup_id,
    student_question_ages, sender_corrections) ON inbox_settings TO manbitna_app;
