-- FR-019: in-app and outbound reminders share the immutable target snapshot.

CREATE VIEW inbox_live_paths WITH (security_invoker = true) AS
SELECT p.*, r.notice_id, r.person_id, r.addressed_role
FROM inbox_recipient_paths p
JOIN inbox_recipients r ON r.school_id = p.school_id AND r.id = p.recipient_id
JOIN schools s ON s.id = p.school_id
CROSS JOIN LATERAL (SELECT (now() AT TIME ZONE s.timezone)::date AS school_day) ctx
WHERE p.school_id = (SELECT app.current_school_id())
  AND CASE r.addressed_role
    WHEN 'guardian' THEN EXISTS (
        SELECT FROM guardian_links anchor JOIN guardians g
          ON g.school_id = anchor.school_id AND g.id = anchor.guardian_id AND g.person_id = r.person_id
        WHERE anchor.school_id = p.school_id AND anchor.id = p.guardian_link_id
          AND anchor.student_id = p.student_id AND anchor.verified_at IS NOT NULL AND anchor.starts_on <= ctx.school_day
          AND (SELECT range_agg(daterange(gl.starts_on, gl.ends_on)) FROM guardian_links gl
               WHERE gl.school_id = anchor.school_id AND gl.guardian_id = anchor.guardian_id
                 AND gl.student_id = anchor.student_id AND gl.verified_at IS NOT NULL)
               @> daterange(anchor.starts_on, ctx.school_day + 1)
    )
    WHEN 'student' THEN EXISTS (
        SELECT FROM students student WHERE student.school_id = p.school_id AND student.id = p.student_id
          AND student.person_id = r.person_id AND student.status = 'enrolled'
    )
    ELSE EXISTS (
        SELECT FROM memberships m WHERE m.school_id = p.school_id AND m.id = p.staff_membership_id
          AND m.person_id = r.person_id AND m.role = r.addressed_role AND m.status = 'active'
          AND daterange(m.starts_on, m.ends_on) @> ctx.school_day
    )
  END;

GRANT SELECT ON inbox_live_paths TO manbitna_app;

CREATE TABLE inbox_reminders (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    notice_id uuid NOT NULL,
    ack_epoch integer NOT NULL CHECK (ack_epoch > 0),
    actor_id uuid NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    UNIQUE (school_id, id, notice_id),
    FOREIGN KEY (school_id, notice_id) REFERENCES inbox_notices (school_id, id),
    FOREIGN KEY (school_id, actor_id) REFERENCES memberships (school_id, id)
);

ALTER TABLE inbox_recipients ADD UNIQUE (school_id, id, notice_id);
CREATE TABLE inbox_reminder_targets (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    reminder_id uuid NOT NULL,
    recipient_id uuid NOT NULL,
    notice_id uuid NOT NULL,
    UNIQUE (school_id, reminder_id, recipient_id),
    FOREIGN KEY (school_id, reminder_id, notice_id) REFERENCES inbox_reminders (school_id, id, notice_id),
    FOREIGN KEY (school_id, recipient_id, notice_id) REFERENCES inbox_recipients (school_id, id, notice_id)
);

CREATE INDEX inbox_reminder_targets_recipient ON inbox_reminder_targets (school_id, recipient_id, reminder_id);
SELECT app.enable_tenant_rls('inbox_reminders');
SELECT app.enable_tenant_rls('inbox_reminder_targets');
GRANT SELECT, INSERT ON inbox_reminders, inbox_reminder_targets TO manbitna_app;

ALTER TABLE inbox_alert_intents
    DROP CONSTRAINT inbox_alert_intents_kind_check,
    DROP CONSTRAINT inbox_alert_intents_school_id_notice_id_revision_kind_key,
    ADD COLUMN reminder_id uuid,
    ADD FOREIGN KEY (school_id, reminder_id, notice_id) REFERENCES inbox_reminders (school_id, id, notice_id),
    ADD CHECK (kind IN ('publication', 'significant_correction', 'attendance', 'reminder')),
    ADD CHECK ((kind = 'reminder') = (reminder_id IS NOT NULL));
CREATE UNIQUE INDEX inbox_alert_intents_publication ON inbox_alert_intents (school_id, notice_id, revision, kind) WHERE reminder_id IS NULL;
CREATE UNIQUE INDEX inbox_alert_intents_reminder ON inbox_alert_intents (school_id, reminder_id) WHERE reminder_id IS NOT NULL;
