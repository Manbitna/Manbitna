-- 053 R1, R4: a session bound to an operator access enters through the same function as everyone, so
-- every page, route and policy works unchanged. app.begin_request of 0082 with that branch.
ALTER TYPE app.actor ADD ATTRIBUTE operator_access_id uuid;
ALTER TYPE app.actor ADD ATTRIBUTE operator_access_level text;
-- For the support bar: opened at, on the school's clock, and whether a member is being acted as.
ALTER TYPE app.actor ADD ATTRIBUTE operator_since timestamp;
ALTER TYPE app.actor ADD ATTRIBUTE operator_impersonating boolean;

DROP FUNCTION app.begin_request(bytea, uuid);

-- `p_log` is false on the second pass of a bound session (db::context): its line is already committed.
CREATE FUNCTION app.begin_request(p_token_hash bytea, p_membership_id uuid, p_request text DEFAULT NULL,
                                  p_log boolean DEFAULT true)
    RETURNS SETOF app.actor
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
    v_idle interval;
    v_actor app.actor;
    v_access public.operator_accesses;
    -- The account the request reads as: the member's. A session bound to an access stays the
    -- operator's own, so nothing by session token reaches the member's account.
    v_account_id uuid;
    v_email text;
    v_language text;
    v_appearance text;
    v_role text;
BEGIN
    SELECT * INTO v_session FROM public.auth_sessions s
     WHERE s.token_hash = p_token_hash AND s.revoked_at IS NULL AND s.expires_at > now();
    IF NOT FOUND THEN
        RETURN;
    END IF;
    IF v_session.scoped_membership_id IS NOT NULL AND v_session.scoped_membership_id <> p_membership_id THEN
        RETURN;
    END IF;
    SELECT * INTO v_account FROM public.accounts a WHERE a.id = v_session.account_id AND a.disabled_at IS NULL;
    IF NOT FOUND THEN
        RETURN;
    END IF;
    IF v_session.operator_access_id IS NULL THEN
        SELECT * INTO v_m FROM public.memberships m
         WHERE m.id = p_membership_id AND m.account_id = v_session.account_id AND m.status = 'active';
        IF NOT FOUND THEN
            RETURN;
        END IF;
    ELSE
        -- 053 FR-018: the access, the operator and the membership, on every request.
        SELECT * INTO v_access FROM public.operator_accesses x
         WHERE x.id = v_session.operator_access_id AND x.ended_at IS NULL
           AND x.operator_account_id = v_session.account_id;
        IF NOT FOUND OR NOT EXISTS (SELECT FROM public.platform_operators o
                                     WHERE o.account_id = v_session.account_id AND o.removed_at IS NULL) THEN
            RETURN;
        END IF;
        SELECT * INTO v_m FROM public.memberships m
         WHERE m.id = p_membership_id AND m.school_id = v_access.school_id AND m.status IN ('active', 'invited')
           AND (m.role <> 'support' OR m.id = v_access.membership_id);
        IF NOT FOUND THEN
            RETURN;
        END IF;
    END IF;
    IF v_session.client = 'mcp' AND v_m.role <> 'director' THEN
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
       AND g.scope IS NULL
       AND g.revoked_at IS NULL AND (g.ends_at IS NULL OR g.ends_at > now());

    IF v_session.client = 'mcp' THEN
        IF v_session.last_seen_at < now() - interval '5 minutes' THEN
            UPDATE public.auth_sessions SET last_seen_at = now() WHERE id = v_session.id;
        END IF;
    ELSE
        v_idle := v_session.idle_timeout;
        IF v_session.last_seen_at + v_idle < now() THEN
            RETURN;
        END IF;
        IF v_session.last_seen_at < now() - interval '5 minutes' THEN
            UPDATE public.auth_sessions
               SET last_seen_at = CASE WHEN last_seen_at < now() - interval '5 minutes' THEN now() ELSE last_seen_at END,
                   expires_at = CASE WHEN last_seen_at < now() - interval '5 minutes' THEN now() + interval '30 days' ELSE expires_at END
             WHERE id = v_session.id;
        END IF;
    END IF;

    SELECT * INTO v_person FROM public.persons p WHERE p.school_id = v_m.school_id AND p.id = v_m.person_id;

    v_account_id := v_session.account_id;
    v_email := v_account.email::text;
    v_language := v_account.preferred_language;
    v_appearance := v_account.appearance;
    -- "Manbitna support" works with the director's role; an impersonated member keeps their own.
    v_role := CASE WHEN v_m.role = 'support' THEN 'director' ELSE v_m.role::text END;
    IF v_session.operator_access_id IS NOT NULL AND v_m.role <> 'support' THEN
        IF v_m.account_id IS NULL THEN
            v_email := '';
            v_language := NULL;
            v_appearance := 'system';
        ELSE
            SELECT a.id, a.email::text, a.preferred_language, a.appearance
              INTO v_account_id, v_email, v_language, v_appearance
              FROM public.accounts a WHERE a.id = v_m.account_id;
        END IF;
    END IF;

    PERFORM app.set_request_context(v_m.school_id, v_account_id, v_m.person_id, v_m.id, v_role, v_perms, 'user');

    v_actor := ROW(v_session.id, v_account_id, v_m.id, v_m.person_id, v_m.school_id,
                   v_role, v_perms, v_person.name_ar, v_person.name_latin,
                   v_email, v_language, v_appearance,
                   v_school.slug, v_school.status::text, v_school.name_ar, v_school.name_latin,
                   v_school.timezone, v_school.currency::text, v_school.currency_minor_units,
                   v_school.weekend_days, v_school.digit_system::text, v_school.month_names::text,
                   v_school.calendar_display::text, v_school.default_language, v_school.enabled_languages,
                   v_school.attendance_mode::text, v_school.phone_region::text, v_school.palette_id,
                   v_school.typeface, v_school.logo_object_key, v_school.contact_phone,
                   v_school.contact_email, v_school.contact_address,
                   coalesce(v_person.form_of_address,
                            CASE WHEN v_m.role = 'student' THEN
                                (SELECT left(st.sex::text, 1) FROM public.students st
                                  WHERE st.school_id = v_m.school_id AND st.person_id = v_m.person_id LIMIT 1)
                            END),
                   v_access.id, v_access.level, v_access.opened_at AT TIME ZONE v_school.timezone,
                   v_access.id IS NOT NULL AND v_m.role <> 'support');
    IF v_access.id IS NOT NULL THEN
        UPDATE app.request_context
           SET operator_access_id = v_access.id, operator_account_id = v_access.operator_account_id
         WHERE xid = pg_current_xact_id();
        -- 053 FR-017: one line per request. The trigger writes the operator as its actor.
        IF p_log THEN
            INSERT INTO public.audit_events (school_id, actor_kind, actor_membership_id, action, entity_type,
                                             entity_id, changes, request_id)
            VALUES (v_m.school_id, 'user', v_m.id, 'support.request', 'operator_access', v_access.id,
                    jsonb_build_object('request', jsonb_build_array(NULL, left(p_request, 300))), app.uuid_v7());
        END IF;
        -- 053 FR-007, FR-016: a read access changes nothing, and opening a page changes nothing under
        -- any access. A caller that does not say what it does reads only. A print or an export is the
        -- exception (FR-012): it changes nothing in the school but writes its own audit line.
        IF (v_access.level = 'read' OR p_request IS NULL OR p_request ~ '^(GET|HEAD) ')
           AND coalesce(p_request, '') !~ '^(GET|POST) /.*/(print|print-cards|export|export\.csv)(/[a-z-]+)?$' THEN
            PERFORM set_config('transaction_read_only', 'on', true);
        END IF;
    END IF;
    RETURN NEXT v_actor;
END
$$;

REVOKE ALL ON FUNCTION app.begin_request(bytea, uuid, text, boolean) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.begin_request(bytea, uuid, text, boolean) TO manbitna_app;

-- A bound session has no account of its own to act on: no settings, no other school, no assistant
-- token, no console. Every function by account goes through this one.
CREATE OR REPLACE FUNCTION app.session_account(p_token_hash bytea) RETURNS uuid
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_session public.auth_sessions;
BEGIN
    SELECT * INTO v_session FROM public.auth_sessions s
    WHERE s.token_hash = p_token_hash
      AND s.client <> 'mcp'
      AND s.operator_access_id IS NULL
      AND s.revoked_at IS NULL
      AND s.expires_at > now();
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

-- Signing out everywhere is an account action too.
CREATE OR REPLACE FUNCTION app.sign_out_all(p_session_token_hash bytea) RETURNS integer
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_account_id uuid;
    v_count integer;
BEGIN
    SELECT s.account_id INTO v_account_id FROM public.auth_sessions s
     WHERE s.token_hash = p_session_token_hash AND s.revoked_at IS NULL AND s.expires_at > now()
       AND s.operator_access_id IS NULL;
    IF NOT FOUND THEN
        RETURN 0;
    END IF;
    UPDATE public.auth_sessions SET revoked_at = now(), revoked_reason = 'sign out all'
     WHERE account_id = v_account_id AND revoked_at IS NULL;
    GET DIAGNOSTICS v_count = ROW_COUNT;
    RETURN v_count;
END
$$;

-- Private: what a live bound session opens. The account is the member's, the operator's own when the
-- member has none.
CREATE FUNCTION app.bound_session(p_token_hash bytea)
    RETURNS TABLE (session_id uuid, account_id uuid, membership_id uuid)
    LANGUAGE sql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
    SELECT a.id, coalesce(m.account_id, a.account_id), m.id
      FROM public.auth_sessions a
      JOIN public.operator_accesses x ON x.id = a.operator_access_id AND x.ended_at IS NULL
      JOIN public.platform_operators o ON o.account_id = x.operator_account_id AND o.removed_at IS NULL
      JOIN public.accounts op ON op.id = o.account_id AND op.disabled_at IS NULL
      JOIN public.memberships m ON m.school_id = x.school_id AND m.id = a.scoped_membership_id
                               AND m.status IN ('active', 'invited')
     WHERE a.token_hash = p_token_hash AND a.revoked_at IS NULL AND a.expires_at > now()
$$;
REVOKE ALL ON FUNCTION app.bound_session(bytea) FROM PUBLIC;

CREATE OR REPLACE FUNCTION app.my_memberships(p_token_hash bytea) RETURNS SETOF app.membership_choice
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_account_id uuid := app.session_account(p_token_hash);
    v_session_id uuid;
BEGIN
    IF v_account_id IS NULL THEN
        -- A bound session lists what it opens and nothing else: no other school, no other role.
        RETURN QUERY
        SELECT b.session_id, b.account_id, m.id, s.id, s.slug, s.name_ar, s.name_latin, s.status::text,
               CASE WHEN m.role = 'support' THEN 'director' ELSE m.role::text END,
               p.id, p.name_ar, p.name_latin, s.palette_id, s.typeface
          FROM app.bound_session(p_token_hash) b
          JOIN public.memberships m ON m.id = b.membership_id
          JOIN public.schools s ON s.id = m.school_id AND s.status <> 'closed'
          JOIN public.persons p ON p.school_id = m.school_id AND p.id = m.person_id;
        RETURN;
    END IF;
    SELECT s.id INTO v_session_id FROM public.auth_sessions s WHERE s.token_hash = p_token_hash;
    RETURN QUERY SELECT * FROM app.account_memberships(v_session_id, v_account_id);
END
$$;

CREATE OR REPLACE FUNCTION app.my_account(p_token_hash bytea)
    RETURNS TABLE (account_id uuid, email text, preferred_language text, appearance text, available_languages text[])
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    -- A bound session reads the member's preferences; only app.session_account can change one.
    v_account_id uuid := coalesce(app.session_account(p_token_hash),
                                  (SELECT b.account_id FROM app.bound_session(p_token_hash) b));
BEGIN
    IF v_account_id IS NULL THEN
        RETURN;
    END IF;
    RETURN QUERY SELECT a.id, a.email::text, a.preferred_language, a.appearance, app.account_languages(a.id)
                   FROM public.accounts a WHERE a.id = v_account_id;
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

    -- 053 FR-016: an operator never signs out the member they act as.
    IF p_account_id = v_caller AND EXISTS (SELECT FROM app.request_context c
                                            WHERE c.xid = pg_current_xact_id_if_assigned()
                                              AND c.operator_access_id IS NOT NULL) THEN
        RAISE EXCEPTION 'not from an operator access' USING ERRCODE = '42501';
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
