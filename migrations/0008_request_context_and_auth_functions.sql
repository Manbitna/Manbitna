-- 0008: the unforgeable request context, and the entry functions 0007 left out (feature 001 T090;
-- research R2, R14, R16; data-model.md "Database functions").
--
-- Why. Until now the context of a request (school, role, permissions) was kept in transaction-local
-- settings (`set_config('app.school_id', ..., true)`). Row-level security and app.can_manage_school()
-- read them, but any SQL running as manbitna_app can call set_config itself, so one SQL injection
-- was enough to read another school. From here the context lives in a table that manbitna_app can
-- neither write nor shadow, and no security decision reads a setting.
--
-- The design (research R2):
--   * app.request_context: an owner-only UNLOGGED table keyed by the transaction's own id
--     (xid8, pg_current_xact_id()). Only the SECURITY DEFINER entry functions write it.
--   * the readers (app.current_school_id() and friends) are SECURITY DEFINER, STABLE, and look up
--     the row of the *current* transaction: pg_current_xact_id_if_assigned(). No row, no context,
--     NULL, and therefore no rows visible.
--   * the key is the transaction, not the connection, so it is correct whichever server connection
--     Hyperdrive's transaction pooling hands the next transaction.
--   * the context is written once per transaction: a second begin_* call in the same transaction
--     raises, so injected SQL cannot switch a Sidr request to Nour after the fact.

-- ---------------------------------------------------------------------------------------------
-- Storage
-- ---------------------------------------------------------------------------------------------

-- UNLOGGED: a transaction-scoped scratch row needs no WAL; after a crash the table is empty, which
-- is the fail-closed state (no context). Owner-only: no grant, no policy, RLS on as a second wall.
CREATE UNLOGGED TABLE app.request_context (
    xid            xid8 PRIMARY KEY,
    school_id      uuid,
    account_id     uuid,
    person_id      uuid,
    membership_id  uuid,
    role           text NOT NULL,
    permissions    text[] NOT NULL DEFAULT '{}',
    actor_kind     text NOT NULL CHECK (actor_kind IN ('user', 'operator', 'system'))
);
REVOKE ALL ON app.request_context FROM PUBLIC;
REVOKE ALL ON app.request_context FROM manbitna_app;
ALTER TABLE app.request_context ENABLE ROW LEVEL SECURITY;

-- No temporary tables for the application role (defence in depth: nothing may be planted in
-- pg_temp, which sits on every search_path). Only the database owner keeps the privilege.
DO $$
BEGIN
    EXECUTE format('REVOKE TEMPORARY ON DATABASE %I FROM PUBLIC', current_database());
    EXECUTE format('REVOKE TEMPORARY ON DATABASE %I FROM manbitna_app', current_database());
END
$$;

-- Writes the context of the current transaction. Private (no grant): called only by the entry
-- functions below, which run as the owner. Refuses a second context in the same transaction, and
-- sweeps the rows of finished transactions (any transaction that is no longer in progress; rows
-- that another sweeper has locked are skipped, so concurrent requests never wait on each other).
-- The table therefore holds about one row per transaction in flight.
CREATE FUNCTION app.set_request_context(p_school_id uuid, p_account_id uuid, p_person_id uuid,
                                        p_membership_id uuid, p_role text, p_permissions text[],
                                        p_actor_kind text) RETURNS void
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, pg_temp
    AS $$
DECLARE
    v_xid xid8 := pg_current_xact_id();
BEGIN
    IF EXISTS (SELECT FROM app.request_context c WHERE c.xid = v_xid) THEN
        RAISE EXCEPTION 'the request context of this transaction is already set' USING ERRCODE = '55000';
    END IF;
    DELETE FROM app.request_context
     WHERE xid IN (SELECT c.xid FROM app.request_context c
                    WHERE c.xid <> v_xid
                      AND pg_xact_status(c.xid) IS DISTINCT FROM 'in progress'
                    FOR UPDATE SKIP LOCKED);
    INSERT INTO app.request_context (xid, school_id, account_id, person_id, membership_id, role, permissions, actor_kind)
    VALUES (v_xid, p_school_id, p_account_id, p_person_id, p_membership_id, p_role, p_permissions, p_actor_kind);
END
$$;

-- ---------------------------------------------------------------------------------------------
-- Readers. SECURITY DEFINER (the caller cannot read the table), STABLE, NULL without a context.
-- PARALLEL UNSAFE: pg_current_xact_id_if_assigned() is. The policies call them as
-- `(SELECT app.current_school_id())`, so each query evaluates the call once.
-- ---------------------------------------------------------------------------------------------

CREATE OR REPLACE FUNCTION app.current_school_id() RETURNS uuid
    LANGUAGE sql STABLE PARALLEL UNSAFE SECURITY DEFINER
    SET search_path = pg_catalog, pg_temp
    AS $$ SELECT c.school_id FROM app.request_context c WHERE c.xid = pg_current_xact_id_if_assigned() $$;

CREATE FUNCTION app.current_account_id() RETURNS uuid
    LANGUAGE sql STABLE PARALLEL UNSAFE SECURITY DEFINER
    SET search_path = pg_catalog, pg_temp
    AS $$ SELECT c.account_id FROM app.request_context c WHERE c.xid = pg_current_xact_id_if_assigned() $$;

CREATE FUNCTION app.current_person_id() RETURNS uuid
    LANGUAGE sql STABLE PARALLEL UNSAFE SECURITY DEFINER
    SET search_path = pg_catalog, pg_temp
    AS $$ SELECT c.person_id FROM app.request_context c WHERE c.xid = pg_current_xact_id_if_assigned() $$;

CREATE FUNCTION app.current_membership_id() RETURNS uuid
    LANGUAGE sql STABLE PARALLEL UNSAFE SECURITY DEFINER
    SET search_path = pg_catalog, pg_temp
    AS $$ SELECT c.membership_id FROM app.request_context c WHERE c.xid = pg_current_xact_id_if_assigned() $$;

-- `director`, `administrator`, ... for a member; `operator` or `system` for those actors.
CREATE FUNCTION app.current_actor_role() RETURNS text
    LANGUAGE sql STABLE PARALLEL UNSAFE SECURITY DEFINER
    SET search_path = pg_catalog, pg_temp
    AS $$ SELECT c.role FROM app.request_context c WHERE c.xid = pg_current_xact_id_if_assigned() $$;

CREATE FUNCTION app.current_permissions() RETURNS text[]
    LANGUAGE sql STABLE PARALLEL UNSAFE SECURITY DEFINER
    SET search_path = pg_catalog, pg_temp
    AS $$ SELECT c.permissions FROM app.request_context c WHERE c.xid = pg_current_xact_id_if_assigned() $$;

-- `user`, `operator` or `system`.
CREATE FUNCTION app.current_actor_kind() RETURNS text
    LANGUAGE sql STABLE PARALLEL UNSAFE SECURITY DEFINER
    SET search_path = pg_catalog, pg_temp
    AS $$ SELECT c.actor_kind FROM app.request_context c WHERE c.xid = pg_current_xact_id_if_assigned() $$;

-- Who may change school settings: the director, or an administrator holding manage_roles.
CREATE OR REPLACE FUNCTION app.can_manage_school() RETURNS boolean
    LANGUAGE sql STABLE PARALLEL UNSAFE SECURITY DEFINER
    SET search_path = pg_catalog, pg_temp
    AS $$
        SELECT coalesce(
            (SELECT c.role = 'director'
                 OR (c.role = 'administrator' AND 'manage_roles' = ANY (c.permissions))
               FROM app.request_context c
              WHERE c.xid = pg_current_xact_id_if_assigned()),
            false)
    $$;

-- The readers only ever reveal the caller's own context, and the policies and the invoker
-- functions of later features call them as manbitna_app.
GRANT EXECUTE ON FUNCTION
    app.current_school_id(), app.current_account_id(), app.current_person_id(),
    app.current_membership_id(), app.current_actor_role(), app.current_permissions(),
    app.current_actor_kind(), app.can_manage_school()
    TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- Policies: evaluate the reader once per query.
-- ---------------------------------------------------------------------------------------------

CREATE OR REPLACE FUNCTION app.enable_tenant_rls(p_table regclass, p_key text DEFAULT 'school_id') RETURNS void
    LANGUAGE plpgsql
    AS $$
BEGIN
    EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', p_table);
    EXECUTE format('ALTER TABLE %s FORCE ROW LEVEL SECURITY', p_table);
    EXECUTE format('CREATE POLICY tenant_isolation ON %s USING (%I = (SELECT app.current_school_id())) WITH CHECK (%I = (SELECT app.current_school_id()))',
                   p_table, p_key, p_key);
    EXECUTE format('CREATE POLICY owner_all ON %s TO manbitna_owner USING (true) WITH CHECK (true)', p_table);
END
$$;

DO $$
DECLARE
    t record;
BEGIN
    FOR t IN SELECT * FROM (VALUES
        ('schools', 'id'), ('campuses', 'school_id'), ('persons', 'school_id'),
        ('memberships', 'school_id'), ('invitations', 'school_id'),
        ('permission_grants', 'school_id'), ('support_grants', 'school_id'),
        ('audit_events', 'school_id')) AS v (tbl, key)
    LOOP
        EXECUTE format('ALTER POLICY tenant_isolation ON public.%I USING (%I = (SELECT app.current_school_id())) WITH CHECK (%I = (SELECT app.current_school_id()))',
                       t.tbl, t.key, t.key);
    END LOOP;
END
$$;

ALTER POLICY schools_manage_only ON schools
    USING ((SELECT app.can_manage_school())) WITH CHECK ((SELECT app.can_manage_school()));

-- ---------------------------------------------------------------------------------------------
-- The entry functions of 0007, now writing the context instead of settings
-- ---------------------------------------------------------------------------------------------

CREATE OR REPLACE FUNCTION app.begin_request(p_token_hash bytea, p_membership_id uuid) RETURNS SETOF app.actor
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_session public.auth_sessions;
    v_account public.accounts;
    v_m public.memberships;
    v_school public.schools;
    v_person public.persons;
    v_perms text[];
    v_sensitive boolean;
    v_idle interval;
    v_actor app.actor;
BEGIN
    SELECT * INTO v_session FROM public.auth_sessions s
     WHERE s.token_hash = p_token_hash AND s.revoked_at IS NULL AND s.expires_at > now();
    IF NOT FOUND THEN
        RETURN;
    END IF;
    SELECT * INTO v_account FROM public.accounts a WHERE a.id = v_session.account_id AND a.disabled_at IS NULL;
    IF NOT FOUND THEN
        RETURN;
    END IF;
    SELECT * INTO v_m FROM public.memberships m
     WHERE m.id = p_membership_id AND m.account_id = v_session.account_id AND m.status = 'active';
    IF NOT FOUND THEN
        RETURN;
    END IF;
    SELECT * INTO v_school FROM public.schools s WHERE s.id = v_m.school_id AND s.status <> 'closed';
    IF NOT FOUND
       OR v_m.starts_on > (now() AT TIME ZONE v_school.timezone)::date
       OR (v_m.ends_on IS NOT NULL AND v_m.ends_on <= (now() AT TIME ZONE v_school.timezone)::date) THEN
        RETURN;
    END IF;

    SELECT coalesce(array_agg(DISTINCT g.permission::text ORDER BY g.permission::text), ARRAY[]::text[])
      INTO v_perms
      FROM public.permission_grants g
     WHERE g.school_id = v_m.school_id AND g.membership_id = v_m.id
       AND g.revoked_at IS NULL AND (g.ends_at IS NULL OR g.ends_at > now());
    v_sensitive := v_perms && ARRAY['tuition', 'salary_visibility'];
    v_idle := CASE WHEN v_sensitive THEN least(v_session.idle_timeout, interval '12 hours')
                   ELSE v_session.idle_timeout END;
    IF v_session.last_seen_at + v_idle < now() THEN
        RETURN;
    END IF;
    IF v_session.last_seen_at < now() - interval '5 minutes' OR v_idle < v_session.idle_timeout THEN
        UPDATE public.auth_sessions
           SET last_seen_at = CASE WHEN last_seen_at < now() - interval '5 minutes' THEN now() ELSE last_seen_at END,
               expires_at = CASE WHEN last_seen_at < now() - interval '5 minutes' THEN now() + interval '30 days' ELSE expires_at END,
               idle_timeout = v_idle
         WHERE id = v_session.id;
    END IF;

    SELECT * INTO v_person FROM public.persons p WHERE p.school_id = v_m.school_id AND p.id = v_m.person_id;

    PERFORM app.set_request_context(v_m.school_id, v_session.account_id, v_m.person_id, v_m.id,
                                    v_m.role::text, v_perms, 'user');

    v_actor := ROW(v_session.id, v_session.account_id, v_m.id, v_m.person_id, v_m.school_id,
                   v_m.role::text, v_perms, v_person.name_ar, v_person.name_latin,
                   v_account.email::text, v_account.preferred_language, v_account.appearance,
                   v_school.slug, v_school.status::text, v_school.name_ar, v_school.name_latin,
                   v_school.timezone, v_school.currency::text, v_school.currency_minor_units,
                   v_school.weekend_days, v_school.digit_system::text, v_school.month_names::text,
                   v_school.calendar_display::text, v_school.default_language, v_school.enabled_languages,
                   v_school.attendance_mode::text, v_school.phone_region::text, v_school.palette_id,
                   v_school.typeface, v_school.logo_object_key, v_school.contact_phone,
                   v_school.contact_email, v_school.contact_address);
    RETURN NEXT v_actor;
END
$$;

CREATE OR REPLACE FUNCTION app.begin_operator_request(p_token_hash bytea, p_school_id uuid) RETURNS SETOF app.operator_access
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_account_id uuid := app.session_account(p_token_hash);
    v_grant public.support_grants;
    v_result app.operator_access;
BEGIN
    IF v_account_id IS NULL
       OR NOT EXISTS (SELECT FROM public.platform_operators o WHERE o.account_id = v_account_id AND o.removed_at IS NULL) THEN
        RETURN;
    END IF;
    SELECT * INTO v_grant FROM public.support_grants g
     WHERE g.school_id = p_school_id AND g.operator_account_id = v_account_id
       AND g.revoked_at IS NULL AND g.starts_at <= now() AND g.ends_at > now()
       AND EXISTS (SELECT FROM public.schools s WHERE s.id = g.school_id AND s.status <> 'closed')
     ORDER BY g.ends_at DESC LIMIT 1;
    IF NOT FOUND THEN
        RETURN;
    END IF;

    PERFORM app.set_request_context(p_school_id, v_account_id, NULL, NULL, 'operator', ARRAY[]::text[], 'operator');

    INSERT INTO public.audit_events (school_id, actor_kind, actor_account_id, action, entity_type, entity_id,
                                     reason, changes, request_id)
    VALUES (p_school_id, 'operator', v_account_id, 'support.access', 'support_grant', v_grant.id,
            v_grant.purpose, '{}', app.uuid_v7());

    v_result := ROW(v_account_id, p_school_id, v_grant.id, v_grant.purpose, v_grant.ends_at);
    RETURN NEXT v_result;
END
$$;

CREATE OR REPLACE FUNCTION app.revoke_sessions(p_account_id uuid, p_reason text) RETURNS integer
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_caller uuid := app.current_account_id();
    v_school uuid := app.current_school_id();
    v_role text := app.current_actor_role();
    v_membership uuid := app.current_membership_id();
    v_count integer;
BEGIN
    IF p_reason IS NULL OR btrim(p_reason) = '' THEN
        RAISE EXCEPTION 'a reason is required' USING ERRCODE = '22023';
    END IF;
    IF v_caller IS NULL THEN
        RAISE EXCEPTION 'no request context' USING ERRCODE = '42501';
    END IF;
    IF p_account_id <> v_caller
       AND NOT (v_role IN ('director', 'administrator') AND v_school IS NOT NULL
                AND EXISTS (SELECT FROM public.memberships m WHERE m.school_id = v_school AND m.account_id = p_account_id)) THEN
        RAISE EXCEPTION 'not allowed to end the sessions of this account' USING ERRCODE = '42501';
    END IF;

    UPDATE public.auth_sessions SET revoked_at = now(), revoked_reason = p_reason
     WHERE account_id = p_account_id AND revoked_at IS NULL;
    GET DIAGNOSTICS v_count = ROW_COUNT;

    IF v_school IS NOT NULL THEN
        INSERT INTO public.audit_events (school_id, actor_kind, actor_account_id, actor_membership_id, action,
                                         entity_type, entity_id, reason, changes, request_id)
        VALUES (v_school, 'user', v_caller, v_membership, 'sessions.revoked', 'account', p_account_id,
                p_reason, jsonb_build_object('revoked_sessions', jsonb_build_array(0, v_count)), app.uuid_v7());
    END IF;
    RETURN v_count;
END
$$;

CREATE OR REPLACE FUNCTION app.begin_job(p_school_id uuid) RETURNS void
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
BEGIN
    IF NOT EXISTS (SELECT FROM public.schools s WHERE s.id = p_school_id AND s.status IN ('active', 'suspended')) THEN
        RAISE EXCEPTION 'school % is not available to system jobs', p_school_id USING ERRCODE = '55000';
    END IF;
    PERFORM app.set_request_context(p_school_id, NULL, NULL, NULL, 'system', ARRAY[]::text[], 'system');
END
$$;

-- ---------------------------------------------------------------------------------------------
-- New entry functions
-- ---------------------------------------------------------------------------------------------

-- Ends the one session whose token hash is given (FR-010 single sign-out; the API /auth/sign-out).
-- Possessing the token is the proof of identity, so no request context is needed. Returns whether
-- a live session was ended; an unknown, expired-and-revoked or already revoked token returns false.
CREATE FUNCTION app.sign_out(p_session_token_hash bytea) RETURNS boolean
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_count integer;
BEGIN
    UPDATE public.auth_sessions SET revoked_at = now(), revoked_reason = 'sign out'
     WHERE token_hash = p_session_token_hash AND revoked_at IS NULL;
    GET DIAGNOSTICS v_count = ROW_COUNT;
    RETURN v_count > 0;
END
$$;

-- The daily job's cleanup (data-model.md One-time sign-in code): codes older than 24 hours are
-- transient credentials, not history. Returns the number of rows removed.
CREATE FUNCTION app.purge_sign_in_codes() RETURNS bigint
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_count bigint;
BEGIN
    DELETE FROM public.sign_in_codes WHERE created_at < now() - interval '24 hours';
    GET DIAGNOSTICS v_count = ROW_COUNT;
    RETURN v_count;
END
$$;

-- Free-tier usage (research R14). Operator or system context only: the actor kind comes from the
-- unforgeable context written by app.begin_operator_request / app.begin_job.
CREATE FUNCTION app.require_platform_actor() RETURNS void
    LANGUAGE plpgsql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF coalesce(app.current_actor_kind(), '') NOT IN ('operator', 'system') THEN
        RAISE EXCEPTION 'usage figures are for operators and system jobs only' USING ERRCODE = '42501';
    END IF;
END
$$;

-- Stores the day's absolute figure for a metric (a second call for the same day and metric
-- replaces it: the figures are read from analytics, not counted here).
CREATE FUNCTION app.record_usage(p_day date, p_metric text, p_value bigint) RETURNS void
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
BEGIN
    PERFORM app.require_platform_actor();
    INSERT INTO public.usage_daily (day, metric, value) VALUES (p_day, p_metric, p_value)
    ON CONFLICT (day, metric) DO UPDATE SET value = EXCLUDED.value;
END
$$;

-- The figures of the half-open range [p_from, p_to), oldest day first.
CREATE FUNCTION app.usage_summary(p_from date, p_to date) RETURNS TABLE (day date, metric text, value bigint)
    LANGUAGE plpgsql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
BEGIN
    PERFORM app.require_platform_actor();
    RETURN QUERY SELECT u.day, u.metric, u.value FROM public.usage_daily u
                  WHERE u.day >= p_from AND u.day < p_to
                  ORDER BY u.day, u.metric;
END
$$;

GRANT EXECUTE ON FUNCTION
    app.sign_out(bytea),
    app.purge_sign_in_codes(),
    app.record_usage(date, text, bigint),
    app.usage_summary(date, date)
    TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- Closing the default: EXECUTE for PUBLIC
-- ---------------------------------------------------------------------------------------------
-- 0001 ran `ALTER DEFAULT PRIVILEGES IN SCHEMA app REVOKE EXECUTE ON FUNCTIONS FROM PUBLIC`, which
-- cannot work: a schema-level default can only add to the built-in default (EXECUTE for PUBLIC),
-- never remove it. So every function of 0001-0007 was executable by manbitna_app, including the
-- private helpers (app.start_session, app.session_account, app.account_memberships, ...), which
-- would let injected SQL open a session for any account. Remove the privilege from everything that
-- exists; the functions manbitna_app may call hold a direct grant and keep it (see the GRANT
-- statements of 0001-0008). A function created later is PUBLIC-executable until its migration
-- revokes it: the access suite (request_context.rs) lists exactly which functions manbitna_app can
-- execute, so a forgotten REVOKE fails the build.
REVOKE EXECUTE ON ALL FUNCTIONS IN SCHEMA app FROM PUBLIC;
