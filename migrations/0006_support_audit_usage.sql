-- 0006: support grants, the audit trail and daily usage (feature 001 T022; data-model.md Support
-- grant, Audit event, Daily usage).

CREATE TABLE support_grants (
    id                   uuid PRIMARY KEY,
    school_id            uuid NOT NULL REFERENCES schools (id),
    operator_account_id  uuid NOT NULL REFERENCES accounts (id),
    -- Shown to the school.
    purpose              text NOT NULL CHECK (btrim(purpose) <> ''),
    granted_by           uuid NOT NULL,
    starts_at            timestamptz NOT NULL,
    ends_at              timestamptz NOT NULL,
    revoked_at           timestamptz,
    revoked_by           uuid,
    created_at           timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, granted_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, revoked_by) REFERENCES memberships (school_id, id),
    -- Time-limited: at most 7 days.
    CONSTRAINT support_grants_window CHECK (ends_at > starts_at AND ends_at - starts_at <= interval '7 days')
);
CREATE INDEX support_grants_operator ON support_grants (operator_account_id, school_id);

-- The operator must be an active platform operator. platform_operators is global, so the check
-- runs as the definer.
CREATE FUNCTION app.check_support_grant_operator() RETURNS trigger
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
BEGIN
    IF NOT EXISTS (SELECT FROM public.platform_operators
                   WHERE account_id = NEW.operator_account_id AND removed_at IS NULL) THEN
        RAISE EXCEPTION 'account % is not an active platform operator', NEW.operator_account_id
            USING ERRCODE = '23514', CONSTRAINT = 'support_grants_operator_active';
    END IF;
    RETURN NEW;
END
$$;
CREATE TRIGGER support_grants_operator BEFORE INSERT ON support_grants
    FOR EACH ROW EXECUTE FUNCTION app.check_support_grant_operator();

SELECT app.enable_tenant_rls('support_grants');
GRANT SELECT, INSERT ON support_grants TO manbitna_app;
GRANT UPDATE (revoked_at, revoked_by) ON support_grants TO manbitna_app;

-- Append-only audit trail (constitution IV, research R8).
CREATE TABLE audit_events (
    id                    uuid PRIMARY KEY DEFAULT app.uuid_v7(),
    school_id             uuid NOT NULL REFERENCES schools (id),
    occurred_at           timestamptz NOT NULL DEFAULT now(),
    actor_kind            actor_kind NOT NULL,
    actor_account_id      uuid REFERENCES accounts (id),
    actor_membership_id   uuid,
    -- e.g. membership.ended, grant.created, settings.updated, support.access
    action                text NOT NULL CHECK (btrim(action) <> ''),
    entity_type           text NOT NULL CHECK (btrim(entity_type) <> ''),
    entity_id             uuid NOT NULL,
    -- Required for ends, revocations and corrections (checked by db::audit).
    reason                text,
    -- {field: [old, new]}. Never contains tokens or codes.
    changes               jsonb NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(changes) = 'object'),
    request_id            uuid NOT NULL,
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, actor_membership_id) REFERENCES memberships (school_id, id)
);
CREATE INDEX audit_events_school_time ON audit_events (school_id, occurred_at DESC);
CREATE INDEX audit_events_entity ON audit_events (school_id, entity_type, entity_id);

CREATE FUNCTION app.reject_audit_change() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    RAISE EXCEPTION 'audit_events is append-only: % is not allowed', TG_OP
        USING ERRCODE = '42501', HINT = 'Record a correction as a new event.';
END
$$;
CREATE TRIGGER audit_events_append_only BEFORE UPDATE OR DELETE ON audit_events
    FOR EACH ROW EXECUTE FUNCTION app.reject_audit_change();
CREATE TRIGGER audit_events_no_truncate BEFORE TRUNCATE ON audit_events
    FOR EACH STATEMENT EXECUTE FUNCTION app.reject_audit_change();

SELECT app.enable_tenant_rls('audit_events');
GRANT SELECT, INSERT ON audit_events TO manbitna_app;

-- Free-tier usage per day (research R14). Platform data, not school data: no grants to
-- manbitna_app, no RLS policy. Operator functions to read and write it belong to the tasks that
-- use it (the daily job, T030, and the operator console).
CREATE TABLE usage_daily (
    day     date NOT NULL,
    metric  text NOT NULL CHECK (metric IN ('worker_requests', 'hyperdrive_queries', 'emails_sent', 'queue_ops')),
    value   bigint NOT NULL CHECK (value >= 0),
    PRIMARY KEY (day, metric)
);
ALTER TABLE usage_daily ENABLE ROW LEVEL SECURITY;
