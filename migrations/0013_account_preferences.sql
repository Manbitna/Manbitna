-- 0013: the signed-in person's own account (feature 001 T067, T072; feature 009 T072).
-- data-model.md "Database functions": app.my_account, app.my_sessions, app.update_account_preferences.
--
-- Why. The `accounts` and `auth_sessions` tables are global: no grant to manbitna_app. GET /me, the
-- account page and PATCH /me need no school context (a person with no usable membership, or one on
-- the context chooser, has none), so the token is the proof, as for app.sign_out and
-- app.sign_out_all. `accounts.appearance` (009 FR-019) and `accounts.preferred_language` already
-- exist (0003) and begin_request already returns them in the actor (0007, 0008); these functions
-- are the way to read them without a membership and to change them.
--
-- Every function is SECURITY DEFINER with an explicit search_path, revoked from PUBLIC and granted
-- to manbitna_app alone. They are listed in access_tests::APP_CALLABLE_FUNCTIONS in the same change.

-- The languages a person may choose: those enabled by a school of their active memberships; every
-- supported language for an account with none. Private: called by the functions below only.
CREATE FUNCTION app.account_languages(p_account_id uuid) RETURNS text[]
    LANGUAGE sql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
    SELECT coalesce(
        (SELECT array_agg(DISTINCT l ORDER BY l)
           FROM public.memberships m
           JOIN public.schools s ON s.id = m.school_id AND s.status <> 'closed'
           CROSS JOIN LATERAL unnest(s.enabled_languages) AS l
          WHERE m.account_id = p_account_id AND m.status = 'active'),
        ARRAY['ar', 'fr', 'en'])
$$;

-- The account of a live session. No row for an unknown, revoked, expired or idle session, or a
-- disabled account (app.session_account decides, and refreshes last_seen_at).
CREATE FUNCTION app.my_account(p_token_hash bytea)
    RETURNS TABLE (account_id uuid, email text, preferred_language text, appearance text, available_languages text[])
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_account_id uuid := app.session_account(p_token_hash);
BEGIN
    IF v_account_id IS NULL THEN
        RETURN;
    END IF;
    RETURN QUERY SELECT a.id, a.email::text, a.preferred_language, a.appearance, app.account_languages(a.id)
                   FROM public.accounts a WHERE a.id = v_account_id;
END
$$;

-- The live sessions of the caller's account (not revoked, not expired): device and last use, and
-- which one is this request's. Never returns a token or its hash.
CREATE FUNCTION app.my_sessions(p_token_hash bytea)
    RETURNS TABLE (session_id uuid, client text, device_label text, created_at timestamptz,
                   last_seen_at timestamptz, is_current boolean)
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_account_id uuid := app.session_account(p_token_hash);
BEGIN
    IF v_account_id IS NULL THEN
        RETURN;
    END IF;
    RETURN QUERY SELECT s.id, s.client::text, s.device_label, s.created_at, s.last_seen_at,
                        s.token_hash = p_token_hash
                   FROM public.auth_sessions s
                  WHERE s.account_id = v_account_id AND s.revoked_at IS NULL AND s.expires_at > now()
                  ORDER BY (s.token_hash = p_token_hash) DESC, s.last_seen_at DESC, s.id;
END
$$;

-- Changes the caller's own preferences. Only what is flagged is changed:
--   * p_set_language: preferred_language becomes p_language (NULL returns to the school default). A
--     language must be one that a school of the person's active memberships enables (Arabic is
--     always enabled, because a school's default language is among its enabled ones); an account
--     with no active membership may choose any supported language. Otherwise SQLSTATE 22023.
--   * p_set_appearance: appearance becomes p_appearance (system, light or dark; 009 FR-019).
-- Returns the updated account. No row for a session that is not live.
CREATE FUNCTION app.update_account_preferences(p_token_hash bytea, p_set_language boolean, p_language text,
                                               p_set_appearance boolean, p_appearance text)
    RETURNS TABLE (account_id uuid, email text, preferred_language text, appearance text, available_languages text[])
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_account_id uuid := app.session_account(p_token_hash);
BEGIN
    IF v_account_id IS NULL THEN
        RETURN;
    END IF;
    IF p_set_language AND p_language IS NOT NULL THEN
        IF p_language NOT IN ('ar', 'fr', 'en') THEN
            RAISE EXCEPTION 'unsupported language' USING ERRCODE = '22023';
        END IF;
        IF NOT p_language = ANY (app.account_languages(v_account_id)) THEN
            RAISE EXCEPTION 'language not enabled by any of the person''s schools' USING ERRCODE = '22023';
        END IF;
    END IF;
    IF p_set_appearance AND (p_appearance IS NULL OR p_appearance NOT IN ('system', 'light', 'dark')) THEN
        RAISE EXCEPTION 'unsupported appearance' USING ERRCODE = '22023';
    END IF;
    UPDATE public.accounts a
       SET preferred_language = CASE WHEN p_set_language THEN p_language ELSE a.preferred_language END,
           appearance = CASE WHEN p_set_appearance THEN p_appearance ELSE a.appearance END
     WHERE a.id = v_account_id;
    RETURN QUERY SELECT a.id, a.email::text, a.preferred_language, a.appearance, app.account_languages(a.id)
                   FROM public.accounts a WHERE a.id = v_account_id;
END
$$;

REVOKE EXECUTE ON FUNCTION
    app.account_languages(uuid),
    app.my_account(bytea),
    app.my_sessions(bytea),
    app.update_account_preferences(bytea, boolean, text, boolean, text)
    FROM PUBLIC;
GRANT EXECUTE ON FUNCTION
    app.my_account(bytea),
    app.my_sessions(bytea),
    app.update_account_preferences(bytea, boolean, text, boolean, text)
    TO manbitna_app;
