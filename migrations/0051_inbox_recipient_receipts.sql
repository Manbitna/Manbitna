-- 005 FR-011 and FR-012: an open and an acknowledgement are separate immutable actions.

CREATE TABLE inbox_recipient_receipts (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    recipient_id uuid NOT NULL,
    ack_epoch integer NOT NULL CHECK (ack_epoch > 0),
    event_kind text NOT NULL CHECK (event_kind IN ('opened', 'acknowledged')),
    actor_id uuid NOT NULL,
    recorded_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    UNIQUE (school_id, recipient_id, ack_epoch, event_kind),
    FOREIGN KEY (school_id, recipient_id) REFERENCES inbox_recipients (school_id, id),
    FOREIGN KEY (school_id, actor_id) REFERENCES memberships (school_id, id)
);

SELECT app.enable_tenant_rls('inbox_recipient_receipts');
GRANT SELECT, INSERT ON inbox_recipient_receipts TO manbitna_app;
