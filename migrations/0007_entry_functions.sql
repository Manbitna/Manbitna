-- 0007: the SECURITY DEFINER entry functions (feature 001 T023; data-model.md "Database
-- functions", research R2, R4, R16).
--
-- These are the only doors to the global tables. They run as the owner, so every one sets
-- search_path explicitly (pg_temp last) and schema-qualifies what it touches. Only manbitna_app is
-- granted EXECUTE, and only on the nine functions of the data model; the helpers below stay private.
--
-- Return types are composites made of text, uuid and arrays only, so tokio-postgres decodes them
-- without custom enum types.

-- What a request needs to know about its caller (research R2: "returns the actor: account,
-- membership, role, permissions and school settings").
CREATE TYPE app.actor AS (
    session_id           uuid,
    account_id           uuid,
    membership_id        uuid,
    person_id            uuid,
    school_id            uuid,
    role                 text,
    permissions          text[],
    person_name_ar       text,
    person_name_latin    text,
    account_email        text,
    preferred_language   text,
    appearance           text,
    school_slug          text,
    school_status        text,
    school_name_ar       text,
    school_name_latin    text,
    timezone             text,
    currency             text,
    currency_minor_units smallint,
    weekend_days         smallint[],
    digit_system         text,
    month_names          text,
    calendar_display     text,
    default_language     text,
    enabled_languages    text[],
    attendance_mode      text,
    phone_region         text,
    palette_id           text,
    typeface             text,
    logo_object_key      text,
    contact_phone        text,
    contact_email        text,
    contact_address      text
);

-- One row per membership of an account, for the context switcher. session_id is filled by the
-- functions that start or check a session. A freshly signed-in account without any membership
-- yields a single row where only session_id and account_id are set.
CREATE TYPE app.membership_choice AS (
    session_id         uuid,
    account_id         uuid,
    membership_id      uuid,
    school_id          uuid,
    school_slug        text,
    school_name_ar     text,
    school_name_latin  text,
    school_status      text,
    role               text,
    person_id          uuid,
    person_name_ar     text,
    person_name_latin  text,
    palette_id         text,
    typeface           text
);

CREATE TYPE app.operator_access AS (
    account_id        uuid,
    school_id         uuid,
    support_grant_id  uuid,
    purpose           text,
    ends_at           timestamptz
);

-- ---------------------------------------------------------------------------------------------
-- Private helpers (no grant to manbitna_app)
-- ---------------------------------------------------------------------------------------------

-- The account of a valid session, or NULL: the token exists, is not revoked, has not expired, has
-- not been idle longer than its idle_timeout, and the account is not disabled. Refreshes
-- last_seen_at (and extends expires_at by 30 days) at most every 5 minutes.
CREATE FUNCTION app.session_account(p_token_hash bytea) RETURNS uuid
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_session public.auth_sessions;
BEGIN
    SELECT * INTO v_session FROM public.auth_sessions s
    WHERE s.token_hash = p_token_hash AND s.revoked_at IS NULL AND s.expires_at > now();
    IF NOT FOUND OR v_session.last_seen_at + v_session.idle_timeout < now() THEN
        RETURN NULL;
    END IF;
    IF NOT EXISTS (SELECT FROM public.accounts a WHERE a.id = v_session.account_id AND a.disabled_at IS NULL) THEN
        RETURN NULL;
    END IF;
    IF v_session.last_seen_at < now() - interval '5 minutes' THEN
        UPDATE public.auth_sessions
           SET last_seen_at = now(), expires_at = now() + interval '30 days'
         WHERE id = v_session.id;
    END IF;
    RETURN v_session.account_id;
END
$$;

-- The memberships of an account that can be used now: active, started, not ended, school not closed.
CREATE FUNCTION app.account_memberships(p_session_id uuid, p_account_id uuid) RETURNS SETOF app.membership_choice
    LANGUAGE sql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
    SELECT p_session_id, p_account_id, m.id, s.id, s.slug, s.name_ar, s.name_latin, s.status::text,
           m.role::text, p.id, p.name_ar, p.name_latin, s.palette_id, s.typeface
      FROM public.memberships m
      JOIN public.schools s ON s.id = m.school_id
      JOIN public.persons p ON p.school_id = m.school_id AND p.id = m.person_id
     WHERE m.account_id = p_account_id
       AND m.status = 'active'
       AND s.status <> 'closed'
       AND m.starts_on <= (now() AT TIME ZONE s.timezone)::date
       AND (m.ends_on IS NULL OR m.ends_on > (now() AT TIME ZONE s.timezone)::date)
     ORDER BY s.slug, m.role
$$;

-- Starts a session for an account and returns its memberships (one empty row when there are none).
CREATE FUNCTION app.start_session(p_account_id uuid, p_token_hash bytea, p_client public.client_kind, p_device_label text)
    RETURNS SETOF app.membership_choice
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_session_id uuid := app.uuid_v7();
    v_row app.membership_choice;
    v_any boolean := false;
BEGIN
    INSERT INTO public.auth_sessions (id, account_id, token_hash, client, device_label, expires_at, idle_timeout)
    VALUES (v_session_id, p_account_id, p_token_hash, p_client, p_device_label,
            now() + interval '30 days', interval '30 days');
    FOR v_row IN SELECT * FROM app.account_memberships(v_session_id, p_account_id) LOOP
        v_any := true;
        RETURN NEXT v_row;
    END LOOP;
    IF NOT v_any THEN
        v_row := ROW(v_session_id, p_account_id, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL);
        RETURN NEXT v_row;
    END IF;
END
$$;

-- ---------------------------------------------------------------------------------------------
-- Sign-in
-- ---------------------------------------------------------------------------------------------

-- Rate-limits and stores a code. Returns whether the caller should send an email. Unknown or
-- disabled addresses and rate-limited requests return false; the caller answers identically in
-- every case. The code's HMAC is computed by the caller (the pepper never reaches the database).
-- p_ip_hash is accepted for the interface of data-model.md but not stored: the per-IP limit is the
-- Workers rate-limit binding (research R4) and no column holds it.
CREATE FUNCTION app.request_sign_in_code(p_email citext, p_code_hmac bytea, p_ip_hash bytea DEFAULT NULL)
    RETURNS boolean
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
BEGIN
    IF NOT EXISTS (SELECT FROM public.accounts a WHERE a.email = p_email AND a.disabled_at IS NULL) THEN
        RETURN false;
    END IF;
    -- At most 3 codes per email per 15 minutes.
    IF (SELECT count(*) FROM public.sign_in_codes c
         WHERE c.email = p_email AND c.created_at > now() - interval '15 minutes') >= 3 THEN
        RETURN false;
    END IF;
    INSERT INTO public.sign_in_codes (id, email, code_hmac, expires_at)
    VALUES (app.uuid_v7(), p_email, p_code_hmac, now() + interval '10 minutes');
    RETURN true;
END
$$;

-- Checks attempts and expiry, consumes the code and starts a session whose token hash the caller
-- supplies. Returns the session id and the memberships; no rows when the code is wrong, expired,
-- locked or used. A wrong code counts an attempt against every outstanding code of the address
-- (5 attempts lock them), and that count is committed because the function does not raise.
CREATE FUNCTION app.verify_sign_in_code(p_email citext, p_code_hmac bytea, p_session_token_hash bytea,
                                        p_client public.client_kind, p_device_label text DEFAULT NULL)
    RETURNS SETOF app.membership_choice
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_code_id uuid;
    v_account_id uuid;
BEGIN
    SELECT c.id INTO v_code_id FROM public.sign_in_codes c
     WHERE c.email = p_email AND c.consumed_at IS NULL AND c.expires_at > now() AND c.attempts < 5
       AND c.code_hmac = p_code_hmac
     ORDER BY c.created_at DESC LIMIT 1 FOR UPDATE;
    IF NOT FOUND THEN
        UPDATE public.sign_in_codes c SET attempts = c.attempts + 1
         WHERE c.email = p_email AND c.consumed_at IS NULL AND c.expires_at > now() AND c.attempts < 5;
        RETURN;
    END IF;
    SELECT a.id INTO v_account_id FROM public.accounts a WHERE a.email = p_email AND a.disabled_at IS NULL;
    IF NOT FOUND THEN
        RETURN;
    END IF;
    UPDATE public.sign_in_codes SET consumed_at = now() WHERE id = v_code_id;
    RETURN QUERY SELECT * FROM app.start_session(v_account_id, p_session_token_hash, p_client, p_device_label);
END
$$;

-- Accepts an invitation: single use, 7-day expiry (expires_at), not revoked. Links the account of
-- the invited address or creates it, activates the membership, starts a session and writes the audit
-- event. Returns the session id and memberships; no rows when the link is unknown, used, expired or
-- revoked (the web page for all four is the same "contact the office" page).
CREATE FUNCTION app.accept_invitation(p_token_hash bytea, p_session_token_hash bytea,
                                      p_client public.client_kind, p_device_label text DEFAULT NULL)
    RETURNS SETOF app.membership_choice
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_inv public.invitations;
    v_m public.memberships;
    v_account_id uuid;
BEGIN
    SELECT * INTO v_inv FROM public.invitations i WHERE i.token_hash = p_token_hash FOR UPDATE;
    IF NOT FOUND OR v_inv.status <> 'pending' THEN
        RETURN;
    END IF;
    IF v_inv.expires_at <= now() THEN
        UPDATE public.invitations SET status = 'expired' WHERE id = v_inv.id;
        RETURN;
    END IF;
    SELECT * INTO v_m FROM public.memberships m
     WHERE m.school_id = v_inv.school_id AND m.id = v_inv.membership_id FOR UPDATE;
    IF NOT FOUND OR v_m.status <> 'invited'
       OR NOT EXISTS (SELECT FROM public.schools s WHERE s.id = v_inv.school_id AND s.status <> 'closed') THEN
        RETURN;
    END IF;

    SELECT a.id INTO v_account_id FROM public.accounts a WHERE a.email = v_inv.email;
    IF NOT FOUND THEN
        v_account_id := app.uuid_v7();
        INSERT INTO public.accounts (id, email) VALUES (v_account_id, v_inv.email);
    ELSIF EXISTS (SELECT FROM public.accounts a WHERE a.id = v_account_id AND a.disabled_at IS NOT NULL) THEN
        RETURN;
    END IF;

    UPDATE public.memberships SET account_id = v_account_id, status = 'active' WHERE school_id = v_m.school_id AND id = v_m.id;
    UPDATE public.invitations SET status = 'accepted', accepted_at = now() WHERE id = v_inv.id;
    INSERT INTO public.audit_events (school_id, actor_kind, actor_account_id, actor_membership_id, action,
                                     entity_type, entity_id, changes, request_id)
    VALUES (v_inv.school_id, 'user', v_account_id, v_m.id, 'invitation.accepted', 'invitation', v_inv.id,
            jsonb_build_object('invitation.status', jsonb_build_array('pending', 'accepted'),
                               'membership.status', jsonb_build_array('invited', 'active')),
            app.uuid_v7());

    RETURN QUERY SELECT * FROM app.start_session(v_account_id, p_session_token_hash, p_client, p_device_label);
END
$$;

-- ---------------------------------------------------------------------------------------------
-- Request context
-- ---------------------------------------------------------------------------------------------

-- The single entry of every authenticated request (research R2). Validates the session (exists, not
-- revoked, within its 30-day lifetime, not idle past its timeout) and that the membership is
-- active, started, not ended, belongs to the session's account and sits in a school that is not
-- closed. When the membership holds tuition or salary_visibility the idle timeout is 12 hours, and
-- the session keeps that shorter timeout from then on. Refreshes last_seen_at and extends the
-- lifetime at most every 5 minutes. Sets the transaction-local context and returns the actor; no
-- rows when anything fails, and then no context is set, so every tenant table reads as empty.
CREATE FUNCTION app.begin_request(p_token_hash bytea, p_membership_id uuid) RETURNS SETOF app.actor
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

    PERFORM set_config('app.school_id', v_m.school_id::text, true),
            set_config('app.account_id', v_session.account_id::text, true),
            set_config('app.person_id', v_m.person_id::text, true),
            set_config('app.membership_id', v_m.id::text, true),
            set_config('app.role', v_m.role::text, true),
            set_config('app.permissions', array_to_string(v_perms, ','), true),
            set_config('app.actor_kind', 'user', true);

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

-- The caller's active memberships across schools, for the context switcher (research R6).
CREATE FUNCTION app.my_memberships(p_token_hash bytea) RETURNS SETOF app.membership_choice
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_account_id uuid := app.session_account(p_token_hash);
    v_session_id uuid;
BEGIN
    IF v_account_id IS NULL THEN
        RETURN;
    END IF;
    SELECT s.id INTO v_session_id FROM public.auth_sessions s WHERE s.token_hash = p_token_hash;
    RETURN QUERY SELECT * FROM app.account_memberships(v_session_id, v_account_id);
END
$$;

-- An operator's request into a school. The school context is set only under an active support
-- grant (this operator, this school, now within [starts_at, ends_at), not revoked), and every call
-- writes a support.access audit event. No rows when there is no such grant.
CREATE FUNCTION app.begin_operator_request(p_token_hash bytea, p_school_id uuid) RETURNS SETOF app.operator_access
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

    PERFORM set_config('app.school_id', p_school_id::text, true),
            set_config('app.account_id', v_account_id::text, true),
            set_config('app.person_id', '', true),
            set_config('app.membership_id', '', true),
            set_config('app.role', 'operator', true),
            set_config('app.permissions', '', true),
            set_config('app.actor_kind', 'operator', true);

    INSERT INTO public.audit_events (school_id, actor_kind, actor_account_id, action, entity_type, entity_id,
                                     reason, changes, request_id)
    VALUES (p_school_id, 'operator', v_account_id, 'support.access', 'support_grant', v_grant.id,
            v_grant.purpose, '{}', app.uuid_v7());

    v_result := ROW(v_account_id, p_school_id, v_grant.id, v_grant.purpose, v_grant.ends_at);
    RETURN NEXT v_result;
END
$$;

-- Signs an account out everywhere. Allowed for the account itself, or for a director or
-- administrator for an account that has a membership in their own school; the caller is the actor
-- that app.begin_request set. Returns the number of sessions ended and audits it in the school.
CREATE FUNCTION app.revoke_sessions(p_account_id uuid, p_reason text) RETURNS integer
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_caller uuid := nullif(current_setting('app.account_id', true), '')::uuid;
    v_school uuid := app.current_school_id();
    v_role text := current_setting('app.role', true);
    v_membership uuid := nullif(current_setting('app.membership_id', true), '')::uuid;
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

-- ---------------------------------------------------------------------------------------------
-- System jobs (research R16)
-- ---------------------------------------------------------------------------------------------

-- Sets the transaction-local school context for system work (actor_kind = system). Refuses a
-- school that is not active or suspended.
CREATE FUNCTION app.begin_job(p_school_id uuid) RETURNS void
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
BEGIN
    IF NOT EXISTS (SELECT FROM public.schools s WHERE s.id = p_school_id AND s.status IN ('active', 'suspended')) THEN
        RAISE EXCEPTION 'school % is not available to system jobs', p_school_id USING ERRCODE = '55000';
    END IF;
    PERFORM set_config('app.school_id', p_school_id::text, true),
            set_config('app.account_id', '', true),
            set_config('app.person_id', '', true),
            set_config('app.membership_id', '', true),
            set_config('app.role', 'system', true),
            set_config('app.permissions', '', true),
            set_config('app.actor_kind', 'system', true);
END
$$;

-- The schools system jobs iterate over, without any school data.
CREATE FUNCTION app.active_school_ids() RETURNS SETOF uuid
    LANGUAGE sql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$ SELECT s.id FROM public.schools s WHERE s.status IN ('active', 'suspended') ORDER BY s.id $$;

GRANT EXECUTE ON FUNCTION
    app.request_sign_in_code(citext, bytea, bytea),
    app.verify_sign_in_code(citext, bytea, bytea, public.client_kind, text),
    app.accept_invitation(bytea, bytea, public.client_kind, text),
    app.begin_request(bytea, uuid),
    app.my_memberships(bytea),
    app.begin_operator_request(bytea, uuid),
    app.revoke_sessions(uuid, text),
    app.begin_job(uuid),
    app.active_school_ids()
    TO manbitna_app;
