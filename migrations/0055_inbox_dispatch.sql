-- FR-010, FR-026: destinations are held in one school. Queue messages carry only IDs.

CREATE TABLE inbox_devices (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    membership_id uuid NOT NULL,
    session_id uuid REFERENCES auth_sessions (id) ON DELETE CASCADE,
    kind text NOT NULL CHECK (kind IN ('fcm', 'web_push', 'demo')),
    destination_key bytea NOT NULL CHECK (octet_length(destination_key) = 32),
    destination text NOT NULL CHECK (length(destination) <= 4096),
    p256dh text,
    auth_key text,
    opted_in_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz NOT NULL,
    revoked_at timestamptz,
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id),
    CHECK (session_id IS NOT NULL OR (kind = 'demo' AND revoked_at IS NOT NULL)),
    CHECK ((kind = 'web_push' AND p256dh IS NOT NULL AND auth_key IS NOT NULL)
        OR (kind <> 'web_push' AND p256dh IS NULL AND auth_key IS NULL)),
    CHECK (kind <> 'demo' OR destination = ''),
    CHECK (expires_at > opted_in_at)
);

CREATE UNIQUE INDEX inbox_devices_active_destination
    ON inbox_devices (school_id, membership_id, kind, destination_key) WHERE revoked_at IS NULL;
CREATE INDEX inbox_devices_by_session ON inbox_devices (school_id, membership_id, session_id) WHERE revoked_at IS NULL;

CREATE TABLE inbox_email_preferences (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    membership_id uuid NOT NULL,
    enabled_at timestamptz,
    UNIQUE (school_id, membership_id),
    FOREIGN KEY (school_id, membership_id) REFERENCES memberships (school_id, id)
);

CREATE TABLE inbox_dispatches (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    intent_id uuid NOT NULL,
    recipient_id uuid NOT NULL,
    channel text NOT NULL CHECK (channel IN ('push', 'email')),
    target_id uuid,
    registration_id uuid,
    state text NOT NULL DEFAULT 'pending' CHECK (state IN ('pending', 'leased', 'accepted', 'skipped', 'failed')),
    lease_id uuid,
    leased_until timestamptz,
    attempts integer NOT NULL DEFAULT 0 CHECK (attempts BETWEEN 0 AND 6),
    due_at timestamptz NOT NULL DEFAULT now(),
    finished_at timestamptz,
    outcome text,
    request_fingerprint bytea CHECK (request_fingerprint IS NULL OR octet_length(request_fingerprint) = 32),
    UNIQUE (school_id, id),
    UNIQUE NULLS NOT DISTINCT (school_id, intent_id, recipient_id, channel, target_id),
    FOREIGN KEY (school_id, intent_id) REFERENCES inbox_alert_intents (school_id, id),
    FOREIGN KEY (school_id, recipient_id) REFERENCES inbox_recipients (school_id, id),
    FOREIGN KEY (school_id, registration_id) REFERENCES inbox_devices (school_id, id) ON DELETE SET NULL (registration_id),
    CHECK ((channel = 'push' AND target_id IS NOT NULL AND (registration_id IS NULL OR registration_id = target_id))
        OR (channel = 'email' AND target_id IS NULL AND registration_id IS NULL)),
    CHECK ((state = 'leased') = (lease_id IS NOT NULL AND leased_until IS NOT NULL))
);

CREATE INDEX inbox_dispatches_ready ON inbox_dispatches (school_id, due_at, id) WHERE state IN ('pending', 'leased');

ALTER TABLE inbox_alert_intents ADD COLUMN cursor_registration_id uuid;
GRANT UPDATE (cursor_recipient_id, cursor_registration_id, complete) ON inbox_alert_intents TO manbitna_app;

SELECT app.enable_tenant_rls('inbox_devices');
SELECT app.enable_tenant_rls('inbox_email_preferences');
SELECT app.enable_tenant_rls('inbox_dispatches');
GRANT SELECT, INSERT ON inbox_devices, inbox_email_preferences, inbox_dispatches TO manbitna_app;
GRANT UPDATE (session_id, p256dh, auth_key, expires_at, revoked_at), DELETE ON inbox_devices TO manbitna_app;
GRANT UPDATE (enabled_at) ON inbox_email_preferences TO manbitna_app;
GRANT UPDATE (state, lease_id, leased_until, attempts, due_at, finished_at, outcome, request_fingerprint)
    ON inbox_dispatches TO manbitna_app;

-- Auth accounts and sessions are global. Only an entered school job can query an active
-- membership's delivery address or check that one of its registration sessions remains live.
-- The demo-only transport follows the fictional persona across the demo picker. Explicit
-- sign-out and expiry still invalidate the registration.
CREATE FUNCTION app.inbox_delivery_account(p_membership uuid)
RETURNS TABLE (email text, language text) LANGUAGE sql STABLE SECURITY DEFINER
SET search_path = pg_catalog, public, pg_temp AS $$
    SELECT a.email::text, coalesce(a.preferred_language, s.default_language)
    FROM public.memberships m
    JOIN public.schools s ON s.id = m.school_id AND s.status = 'active'
    JOIN public.accounts a ON a.id = m.account_id AND a.disabled_at IS NULL
    WHERE app.current_actor_kind() = 'system' AND m.school_id = app.current_school_id()
      AND m.id = p_membership AND m.status = 'active'
      AND daterange(m.starts_on, m.ends_on) @> (now() AT TIME ZONE s.timezone)::date
$$;

CREATE FUNCTION app.inbox_delivery_session(p_membership uuid, p_session uuid, p_demo boolean)
RETURNS boolean LANGUAGE sql STABLE SECURITY DEFINER
SET search_path = pg_catalog, public, pg_temp AS $$
    SELECT coalesce(app.current_actor_kind() = 'system', false) AND EXISTS (
        SELECT FROM public.memberships m JOIN public.auth_sessions session ON session.account_id = m.account_id
        WHERE m.school_id = app.current_school_id() AND m.id = p_membership AND session.id = p_session
          AND (session.revoked_at IS NULL OR (
              p_demo AND session.revoked_reason = 'demo role change' AND NOT EXISTS (
                  SELECT FROM public.auth_sessions later_session
                  WHERE later_session.account_id = session.account_id
                    AND later_session.created_at > session.created_at
                    AND later_session.revoked_reason IS DISTINCT FROM 'demo role change'
                    AND later_session.revoked_at IS NOT NULL
              )
          ))
          AND session.expires_at > now()
          AND session.last_seen_at + session.idle_timeout > now()
    )
$$;

REVOKE EXECUTE ON FUNCTION app.inbox_delivery_account(uuid), app.inbox_delivery_session(uuid, uuid, boolean) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.inbox_delivery_account(uuid), app.inbox_delivery_session(uuid, uuid, boolean) TO manbitna_app;
