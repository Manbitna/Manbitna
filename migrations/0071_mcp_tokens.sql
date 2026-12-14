-- 026: scoped director personal access tokens for the Manbitna MCP server (FR-002, FR-003, FR-004).
--
-- Reuses auth_sessions with client = 'mcp' and a mandatory scoped_membership_id so every PAT is
-- bound to a single director membership in a single school, participates in sign_out_all and
-- membership-end revocations, and re-checks live role and permission_grants on every request.

ALTER TABLE auth_sessions
    ADD COLUMN scoped_membership_id uuid REFERENCES memberships (id);

ALTER TABLE auth_sessions
    ADD CONSTRAINT auth_sessions_mcp_scope CHECK (
        (client = 'mcp' AND scoped_membership_id IS NOT NULL)
        OR (client <> 'mcp' AND scoped_membership_id IS NULL)
    );

CREATE INDEX auth_sessions_scoped_membership
    ON auth_sessions (scoped_membership_id)
    WHERE scoped_membership_id IS NOT NULL;

-- Interactive session lookup (my_account, my_sessions, my_memberships, update_account_preferences,
-- create/revoke/list_mcp_token) rejects client = 'mcp' so an MCP token cannot modify account
-- settings, enumerate other schools, or mint/revoke tokens.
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

-- app.begin_request of 0057, extended for scoped MCP director tokens:
-- when scoped_membership_id IS NOT NULL, the token may ONLY open that exact membership and only
-- while its role is 'director'; its fixed expires_at is never auto-extended and the 12-hour
-- interactive idle timeout does not apply.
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
    IF v_session.scoped_membership_id IS NOT NULL AND v_session.scoped_membership_id <> p_membership_id THEN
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
                   v_school.contact_email, v_school.contact_address,
                   coalesce(v_person.form_of_address,
                            CASE WHEN v_m.role = 'student' THEN
                                (SELECT left(st.sex::text, 1) FROM public.students st
                                  WHERE st.school_id = v_m.school_id AND st.person_id = v_m.person_id LIMIT 1)
                            END));
    RETURN NEXT v_actor;
END
$$;

-- Creates a scoped director MCP personal access token for an active interactive session.
-- Returns the new token's session UUID, or NULL if the session or director membership is invalid.
CREATE FUNCTION app.create_mcp_token(
    p_session_token_hash bytea,
    p_membership_id uuid,
    p_new_token_hash bytea,
    p_label text,
    p_expires_at timestamptz,
    p_request_id uuid
) RETURNS uuid
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_account_id uuid := app.session_account(p_session_token_hash);
    v_m public.memberships;
    v_school public.schools;
    v_label text := btrim(coalesce(p_label, ''));
    v_id uuid := app.uuid_v7();
BEGIN
    IF v_account_id IS NULL THEN
        RETURN NULL;
    END IF;
    IF v_label = '' OR char_length(v_label) > 80 THEN
        RAISE EXCEPTION 'invalid mcp token label' USING ERRCODE = '22023';
    END IF;
    IF p_expires_at IS NULL OR p_expires_at <= now() OR p_expires_at > now() + interval '366 days' THEN
        RAISE EXCEPTION 'invalid mcp token expiry' USING ERRCODE = '22023';
    END IF;

    SELECT * INTO v_m FROM public.memberships m
     WHERE m.id = p_membership_id
       AND m.account_id = v_account_id
       AND m.role = 'director'
       AND m.status = 'active';
    IF NOT FOUND THEN
        RETURN NULL;
    END IF;
    SELECT * INTO v_school FROM public.schools s WHERE s.id = v_m.school_id AND s.status <> 'closed';
    IF NOT FOUND
       OR v_m.starts_on > (now() AT TIME ZONE v_school.timezone)::date
       OR (v_m.ends_on IS NOT NULL AND v_m.ends_on <= (now() AT TIME ZONE v_school.timezone)::date) THEN
        RETURN NULL;
    END IF;

    INSERT INTO public.auth_sessions (
        id, account_id, token_hash, client, device_label, expires_at, idle_timeout, scoped_membership_id
    ) VALUES (
        v_id, v_account_id, p_new_token_hash, 'mcp', v_label, p_expires_at, interval '366 days', v_m.id
    );

    INSERT INTO public.audit_events (
        school_id, actor_kind, actor_account_id, actor_membership_id,
        action, entity_type, entity_id, changes, request_id
    ) VALUES (
        v_m.school_id, 'user', v_account_id, v_m.id,
        'mcp_token.created', 'mcp_token', v_id,
        jsonb_build_object('label', jsonb_build_array(NULL, v_label),
                           'expires_at', jsonb_build_array(NULL, p_expires_at)),
        p_request_id
    );

    RETURN v_id;
END
$$;

-- Lists active (unrevoked, unexpired) MCP tokens owned by the caller's interactive session.
CREATE FUNCTION app.list_mcp_tokens(p_session_token_hash bytea)
    RETURNS TABLE (
        id uuid,
        membership_id uuid,
        school_id uuid,
        school_slug text,
        school_name_ar text,
        label text,
        created_at timestamptz,
        last_seen_at timestamptz,
        expires_at timestamptz
    )
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_account_id uuid := app.session_account(p_session_token_hash);
BEGIN
    IF v_account_id IS NULL THEN
        RETURN;
    END IF;
    RETURN QUERY
        SELECT s.id, s.scoped_membership_id, m.school_id, sc.slug, sc.name_ar,
               coalesce(s.device_label, ''), s.created_at, s.last_seen_at, s.expires_at
          FROM public.auth_sessions s
          JOIN public.memberships m ON m.id = s.scoped_membership_id
          JOIN public.schools sc ON sc.id = m.school_id
         WHERE s.account_id = v_account_id
           AND s.client = 'mcp'
           AND s.revoked_at IS NULL
           AND s.expires_at > now()
         ORDER BY s.created_at DESC, s.id;
END
$$;

-- Revokes an MCP token owned by the caller's interactive session and records an audit entry.
CREATE FUNCTION app.revoke_mcp_token(
    p_session_token_hash bytea,
    p_token_id uuid,
    p_reason text,
    p_request_id uuid
) RETURNS boolean
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_account_id uuid := app.session_account(p_session_token_hash);
    v_s public.auth_sessions;
    v_m public.memberships;
    v_reason text := coalesce(nullif(btrim(p_reason), ''), 'revoked by owner');
BEGIN
    IF v_account_id IS NULL THEN
        RETURN false;
    END IF;
    SELECT * INTO v_s FROM public.auth_sessions s
     WHERE s.id = p_token_id
       AND s.account_id = v_account_id
       AND s.client = 'mcp'
       AND s.revoked_at IS NULL
     FOR UPDATE;
    IF NOT FOUND THEN
        RETURN false;
    END IF;

    UPDATE public.auth_sessions
       SET revoked_at = now(), revoked_reason = v_reason
     WHERE id = v_s.id;

    SELECT * INTO v_m FROM public.memberships m WHERE m.id = v_s.scoped_membership_id;
    IF FOUND THEN
        INSERT INTO public.audit_events (
            school_id, actor_kind, actor_account_id, actor_membership_id,
            action, entity_type, entity_id, reason, changes, request_id
        ) VALUES (
            v_m.school_id, 'user', v_account_id, v_m.id,
            'mcp_token.revoked', 'mcp_token', v_s.id, v_reason,
            jsonb_build_object('label', jsonb_build_array(v_s.device_label, NULL)),
            p_request_id
        );
    END IF;

    RETURN true;
END
$$;

-- Resolves an incoming POST /mcp Bearer token to its bound active director membership and school.
CREATE FUNCTION app.resolve_mcp_token(p_token_hash bytea)
    RETURNS TABLE (
        session_id uuid,
        membership_id uuid,
        school_id uuid,
        school_slug text
    )
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_s public.auth_sessions;
    v_m public.memberships;
    v_school public.schools;
BEGIN
    SELECT * INTO v_s FROM public.auth_sessions s
     WHERE s.token_hash = p_token_hash
       AND s.client = 'mcp'
       AND s.scoped_membership_id IS NOT NULL
       AND s.revoked_at IS NULL
       AND s.expires_at > now();
    IF NOT FOUND THEN
        RETURN;
    END IF;
    IF NOT EXISTS (SELECT FROM public.accounts a WHERE a.id = v_s.account_id AND a.disabled_at IS NULL) THEN
        RETURN;
    END IF;
    SELECT * INTO v_m FROM public.memberships m
     WHERE m.id = v_s.scoped_membership_id
       AND m.account_id = v_s.account_id
       AND m.role = 'director'
       AND m.status = 'active';
    IF NOT FOUND THEN
        RETURN;
    END IF;
    SELECT * INTO v_school FROM public.schools s WHERE s.id = v_m.school_id AND s.status <> 'closed';
    IF NOT FOUND
       OR v_m.starts_on > (now() AT TIME ZONE v_school.timezone)::date
       OR (v_m.ends_on IS NOT NULL AND v_m.ends_on <= (now() AT TIME ZONE v_school.timezone)::date) THEN
        RETURN;
    END IF;
    RETURN QUERY SELECT v_s.id, v_m.id, v_m.school_id, v_school.slug;
END
$$;

REVOKE ALL ON FUNCTION
    app.create_mcp_token(bytea, uuid, bytea, text, timestamptz, uuid),
    app.list_mcp_tokens(bytea),
    app.revoke_mcp_token(bytea, uuid, text, uuid),
    app.resolve_mcp_token(bytea)
    FROM PUBLIC;

GRANT EXECUTE ON FUNCTION
    app.create_mcp_token(bytea, uuid, bytea, text, timestamptz, uuid),
    app.list_mcp_tokens(bytea),
    app.revoke_mcp_token(bytea, uuid, text, uuid),
    app.resolve_mcp_token(bytea)
    TO manbitna_app;
