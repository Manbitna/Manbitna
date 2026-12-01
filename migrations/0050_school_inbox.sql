-- 0050: school inbox publication and audience (005 FR-001–FR-008).
-- Published records are insert-only for the app. A later correction or archive is a revision.

CREATE TABLE inbox_notices (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    author_id uuid,
    attendance_event_id uuid,
    attribution_kind text NOT NULL CHECK (attribution_kind IN ('office', 'teacher')),
    attribution_label text NOT NULL CHECK (btrim(attribution_label) <> ''),
    audience_kind text NOT NULL CHECK (audience_kind IN
        ('groups', 'all_guardians', 'all_staff', 'selected_staff', 'teachers_only', 'attendance')),
    published_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    UNIQUE (school_id, attendance_event_id),
    FOREIGN KEY (school_id, author_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, attendance_event_id) REFERENCES attendance_outbox (school_id, id),
    CHECK ((author_id IS NOT NULL AND attendance_event_id IS NULL AND audience_kind <> 'attendance')
        OR (author_id IS NULL AND attendance_event_id IS NOT NULL AND audience_kind = 'attendance'))
);

CREATE INDEX inbox_notices_author ON inbox_notices (school_id, author_id, published_at DESC, id DESC);

CREATE TABLE inbox_notice_revisions (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    notice_id uuid NOT NULL,
    sequence integer NOT NULL CHECK (sequence > 0),
    kind text NOT NULL CHECK (kind IN ('published', 'minor_correction', 'significant_correction', 'archived')),
    body text CHECK (body IS NULL OR (btrim(body) <> '' AND char_length(body) <= 4000)),
    important boolean NOT NULL,
    request_acknowledgement boolean NOT NULL,
    pin_until date,
    ack_epoch integer NOT NULL CHECK (ack_epoch > 0),
    actor_id uuid,
    reason text CHECK (reason IS NULL OR (btrim(reason) <> '' AND char_length(reason) <= 500)),
    recorded_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    UNIQUE (school_id, notice_id, sequence),
    FOREIGN KEY (school_id, notice_id) REFERENCES inbox_notices (school_id, id),
    FOREIGN KEY (school_id, actor_id) REFERENCES memberships (school_id, id),
    CHECK ((kind = 'published' AND sequence = 1 AND ack_epoch = 1 AND reason IS NULL)
        OR (kind <> 'published' AND sequence > 1 AND reason IS NOT NULL AND actor_id IS NOT NULL)),
    CHECK ((kind = 'archived' AND body IS NULL) OR kind = 'published'
        OR (kind <> 'archived' AND body IS NOT NULL))
);

CREATE TABLE inbox_drafts (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    owner_id uuid NOT NULL,
    body text NOT NULL CHECK (char_length(body) <= 4000),
    mode text NOT NULL CHECK (mode IN ('groups', 'all_guardians', 'all_staff', 'selected_staff', 'teachers_only')),
    group_ids uuid[] NOT NULL,
    staff_ids uuid[] NOT NULL,
    group_recipients text CHECK (group_recipients IN ('guardians', 'students', 'both')),
    important boolean NOT NULL,
    request_acknowledgement boolean NOT NULL,
    pin_until date,
    revision integer NOT NULL DEFAULT 1 CHECK (revision > 0),
    published_notice_id uuid,
    UNIQUE (school_id, id),
    UNIQUE (school_id, published_notice_id),
    FOREIGN KEY (school_id, owner_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, published_notice_id) REFERENCES inbox_notices (school_id, id),
    CHECK (mode = 'groups' OR (cardinality(group_ids) = 0 AND group_recipients IS NULL)),
    CHECK (mode = 'selected_staff' OR cardinality(staff_ids) = 0)
);

CREATE INDEX inbox_drafts_owner ON inbox_drafts (school_id, owner_id, id)
    WHERE published_notice_id IS NULL;

CREATE TABLE inbox_recipients (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    notice_id uuid NOT NULL,
    person_id uuid NOT NULL,
    addressed_role role NOT NULL,
    UNIQUE (school_id, id),
    UNIQUE (school_id, notice_id, person_id, addressed_role),
    FOREIGN KEY (school_id, notice_id) REFERENCES inbox_notices (school_id, id),
    FOREIGN KEY (school_id, person_id) REFERENCES persons (school_id, id)
);

CREATE INDEX inbox_recipients_role ON inbox_recipients (school_id, person_id, addressed_role, notice_id);

CREATE TABLE inbox_recipient_paths (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    recipient_id uuid NOT NULL,
    staff_membership_id uuid,
    student_id uuid,
    guardian_link_id uuid,
    group_id uuid,
    class_label text,
    UNIQUE (school_id, id),
    UNIQUE NULLS NOT DISTINCT (school_id, recipient_id, staff_membership_id, student_id, guardian_link_id, group_id),
    FOREIGN KEY (school_id, recipient_id) REFERENCES inbox_recipients (school_id, id),
    FOREIGN KEY (school_id, staff_membership_id) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, student_id) REFERENCES students (school_id, id),
    FOREIGN KEY (school_id, guardian_link_id) REFERENCES guardian_links (school_id, id),
    FOREIGN KEY (school_id, group_id) REFERENCES groups (school_id, id),
    CHECK ((staff_membership_id IS NOT NULL AND student_id IS NULL AND guardian_link_id IS NULL AND group_id IS NULL)
        OR (staff_membership_id IS NULL AND student_id IS NOT NULL)),
    CHECK ((group_id IS NULL) = (class_label IS NULL))
);

CREATE TABLE inbox_alert_intents (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    notice_id uuid NOT NULL,
    revision integer NOT NULL CHECK (revision > 0),
    kind text NOT NULL CHECK (kind IN ('publication', 'significant_correction', 'attendance')),
    cursor_recipient_id uuid,
    complete boolean NOT NULL DEFAULT false,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    UNIQUE (school_id, notice_id, revision, kind),
    FOREIGN KEY (school_id, notice_id, revision) REFERENCES inbox_notice_revisions (school_id, notice_id, sequence),
    FOREIGN KEY (school_id, cursor_recipient_id) REFERENCES inbox_recipients (school_id, id)
);

CREATE INDEX inbox_alert_intents_pending ON inbox_alert_intents (school_id, created_at, id) WHERE NOT complete;

CREATE TABLE inbox_command_receipts (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    membership_id uuid NOT NULL,
    operation text NOT NULL CHECK (btrim(operation) <> ''),
    command_key uuid NOT NULL,
    request_digest bytea NOT NULL CHECK (octet_length(request_digest) = 32),
    result_id uuid NOT NULL,
    result_revision integer NOT NULL CHECK (result_revision > 0),
    UNIQUE (school_id, id),
    UNIQUE (school_id, membership_id, operation, command_key),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id)
);

SELECT app.enable_tenant_rls(t::regclass) FROM unnest(ARRAY[
    'inbox_notices', 'inbox_notice_revisions', 'inbox_drafts', 'inbox_recipients',
    'inbox_recipient_paths', 'inbox_alert_intents', 'inbox_command_receipts'
]) AS t;

GRANT SELECT, INSERT ON inbox_notices, inbox_notice_revisions, inbox_drafts, inbox_recipients,
    inbox_recipient_paths, inbox_alert_intents, inbox_command_receipts TO manbitna_app;
GRANT UPDATE (body, mode, group_ids, staff_ids, group_recipients, important,
    request_acknowledgement, pin_until, revision, published_notice_id) ON inbox_drafts TO manbitna_app;
