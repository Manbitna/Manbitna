-- 008 FR-002, FR-005, FR-006, FR-007, FR-008. No school request context is granted to the operator.

CREATE FUNCTION app.operator_create_school(
    p_token_hash bytea, p_school_id uuid, p_slug text, p_name_ar text, p_name_latin text,
    p_timezone text, p_currency text, p_currency_minor_units smallint,
    p_director_person_id uuid, p_director_name_ar text, p_director_name_latin text,
    p_director_name_search text, p_director_email text, p_membership_id uuid,
    p_permissions text[], p_invitation_id uuid, p_invitation_token_hash bytea,
    p_expires_at timestamptz
) RETURNS void
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
AS $$
DECLARE
    v_account uuid := app.session_account(p_token_hash);
    v_request uuid := app.uuid_v7();
    v_permission text;
    v_grant uuid;
BEGIN
    IF v_account IS NULL OR NOT EXISTS (
        SELECT FROM public.platform_operators WHERE account_id = v_account AND removed_at IS NULL
    ) THEN
        RAISE EXCEPTION 'active operator required' USING ERRCODE = '42501';
    END IF;

    INSERT INTO public.schools (
        id, slug, name_ar, name_latin, timezone, currency, currency_minor_units, palette_id, typeface
    ) VALUES (
        p_school_id, p_slug, p_name_ar, p_name_latin, p_timezone, p_currency, p_currency_minor_units,
        'sidr', 'readex_pro'
    );
    INSERT INTO public.campuses (id, school_id, name)
        VALUES (app.uuid_v7(), p_school_id, p_name_ar);
    INSERT INTO public.persons (id, school_id, name_ar, name_latin, name_search, email)
        VALUES (p_director_person_id, p_school_id, p_director_name_ar, p_director_name_latin,
                p_director_name_search, p_director_email::public.citext);
    INSERT INTO public.memberships (id, school_id, person_id, role, starts_on)
        VALUES (p_membership_id, p_school_id, p_director_person_id, 'director',
                (now() AT TIME ZONE p_timezone)::date);
    INSERT INTO public.invitations (id, school_id, membership_id, email, token_hash, expires_at)
        VALUES (p_invitation_id, p_school_id, p_membership_id, p_director_email::public.citext,
                p_invitation_token_hash, p_expires_at);

    INSERT INTO public.audit_events (
        school_id, actor_kind, actor_account_id, action, entity_type, entity_id, changes, request_id
    ) VALUES
        (p_school_id, 'operator', v_account, 'school.created', 'school', p_school_id,
         jsonb_build_object('school.status', jsonb_build_array(NULL, 'provisioning')), v_request),
        (p_school_id, 'operator', v_account, 'invitation.created', 'invitation', p_invitation_id,
         jsonb_build_object('membership.role', jsonb_build_array(NULL, 'director'),
                            'invitation.status', jsonb_build_array(NULL, 'pending')), v_request);

    FOREACH v_permission IN ARRAY p_permissions LOOP
        v_grant := app.uuid_v7();
        INSERT INTO public.permission_grants (id, school_id, membership_id, permission, reason)
            VALUES (v_grant, p_school_id, p_membership_id, v_permission::public.permission,
                    'role default');
        INSERT INTO public.audit_events (
            school_id, actor_kind, actor_account_id, action, entity_type, entity_id, changes, request_id
        ) VALUES (
            p_school_id, 'operator', v_account, 'grant.created', 'permission_grant', v_grant,
            jsonb_build_object('permission', jsonb_build_array(NULL, v_permission),
                               'membership_id', jsonb_build_array(NULL, p_membership_id)), v_request
        );
    END LOOP;
END
$$;

CREATE FUNCTION app.operator_resend_first_invitation(
    p_token_hash bytea, p_school_id uuid, p_email text, p_invitation_id uuid,
    p_invitation_token_hash bytea, p_expires_at timestamptz
) RETURNS text
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
AS $$
DECLARE
    v_account uuid := app.session_account(p_token_hash);
    v_inv public.invitations;
    v_m public.memberships;
    v_email public.citext;
    v_request uuid := app.uuid_v7();
BEGIN
    IF v_account IS NULL OR NOT EXISTS (
        SELECT FROM public.platform_operators WHERE account_id = v_account AND removed_at IS NULL
    ) THEN
        RAISE EXCEPTION 'active operator required' USING ERRCODE = '42501';
    END IF;

    -- Lock in acceptance order: invitation, membership, school.
    SELECT i.* INTO v_inv FROM public.invitations i
        JOIN public.memberships m ON m.school_id = i.school_id AND m.id = i.membership_id
        WHERE i.school_id = p_school_id AND i.created_by IS NULL
          AND m.created_by IS NULL AND m.role = 'director'
        ORDER BY i.created_at DESC, i.id DESC LIMIT 1 FOR UPDATE OF i;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'first invitation unavailable' USING ERRCODE = '42501';
    END IF;
    SELECT * INTO v_m FROM public.memberships
        WHERE school_id = p_school_id AND id = v_inv.membership_id FOR UPDATE;
    IF NOT FOUND OR v_m.status <> 'invited' THEN
        RAISE EXCEPTION 'first invitation unavailable' USING ERRCODE = '42501';
    END IF;
    PERFORM FROM public.schools WHERE id = p_school_id AND status = 'provisioning' FOR UPDATE;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'school is not provisioning' USING ERRCODE = '42501';
    END IF;
    v_email := coalesce(nullif(btrim(p_email), '')::public.citext, v_inv.email);
    UPDATE public.persons SET email = v_email WHERE school_id = p_school_id AND id = v_m.person_id;
    UPDATE public.invitations SET status = 'revoked', revoked_at = now()
        WHERE school_id = p_school_id AND membership_id = v_m.id AND status = 'pending';
    INSERT INTO public.invitations (id, school_id, membership_id, email, token_hash, expires_at)
        VALUES (p_invitation_id, p_school_id, v_m.id, v_email, p_invitation_token_hash, p_expires_at);
    INSERT INTO public.audit_events (
        school_id, actor_kind, actor_account_id, action, entity_type, entity_id, changes, request_id
    ) VALUES (
        p_school_id, 'operator', v_account, 'invitation.resent', 'invitation', p_invitation_id,
        jsonb_build_object('invitation.replaces', jsonb_build_array(NULL, v_inv.id),
                           'invitation.previous_status', jsonb_build_array(v_inv.status, 'revoked'),
                           'invitation.email', jsonb_build_array(
                               regexp_replace(v_inv.email::text, '^.*@', '…@'),
                               regexp_replace(v_email::text, '^.*@', '…@'))), v_request
    );
    RETURN v_email::text;
END
$$;

CREATE FUNCTION app.operator_first_invitation(p_token_hash bytea, p_school_id uuid)
    RETURNS TABLE (invitation_id uuid, membership_id uuid, email text, state text,
                   name_ar text, name_latin text, can_resend boolean)
    LANGUAGE plpgsql STABLE SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
AS $$
DECLARE
    v_account uuid := app.session_account(p_token_hash);
BEGIN
    IF v_account IS NULL OR NOT EXISTS (
        SELECT FROM public.platform_operators WHERE account_id = v_account AND removed_at IS NULL
    ) THEN
        RAISE EXCEPTION 'active operator required' USING ERRCODE = '42501';
    END IF;
    RETURN QUERY SELECT i.id, i.membership_id, i.email::text,
        CASE WHEN i.status <> 'pending' THEN i.status::text
             WHEN i.expires_at <= now() THEN 'expired'
             WHEN i.sent_at IS NOT NULL THEN 'sent'
             ELSE 'queued' END, coalesce(p.name_ar, ''), p.name_latin,
        s.status = 'provisioning' AND m.status = 'invited'
        FROM public.invitations i
        JOIN public.memberships m ON m.school_id = i.school_id AND m.id = i.membership_id
        JOIN public.persons p ON p.school_id = m.school_id AND p.id = m.person_id
        JOIN public.schools s ON s.id = i.school_id
        WHERE i.school_id = p_school_id AND i.created_by IS NULL
          AND m.created_by IS NULL AND m.role = 'director'
        ORDER BY i.created_at DESC, i.id DESC LIMIT 1;
END
$$;

-- Only the first platform invitation needs mail before the school is activated.
CREATE FUNCTION app.begin_invitation_job(p_school_id uuid, p_invitation_id uuid) RETURNS void
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
AS $$
BEGIN
    IF NOT EXISTS (SELECT FROM public.invitations i
        WHERE i.school_id = p_school_id AND i.id = p_invitation_id) THEN
        RAISE EXCEPTION 'invitation does not belong to school' USING ERRCODE = '42501';
    END IF;
    IF EXISTS (SELECT FROM public.schools s
        JOIN public.invitations i ON i.school_id = s.id
        JOIN public.memberships m ON m.school_id = i.school_id AND m.id = i.membership_id
        WHERE s.id = p_school_id AND s.status = 'provisioning' AND i.id = p_invitation_id
          AND i.created_by IS NULL AND m.created_by IS NULL AND m.role = 'director') THEN
        PERFORM app.set_request_context(p_school_id, NULL, NULL, NULL, 'system', ARRAY[]::text[], 'system');
    ELSE
        PERFORM app.begin_job(p_school_id);
    END IF;
END
$$;
REVOKE EXECUTE ON FUNCTION app.begin_invitation_job(uuid, uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.begin_invitation_job(uuid, uuid) TO manbitna_app;

CREATE FUNCTION app.activate_first_director_school() RETURNS trigger
    LANGUAGE plpgsql SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
AS $$
DECLARE
    v_account uuid;
BEGIN
    SELECT m.account_id INTO v_account FROM public.memberships m
        WHERE m.school_id = NEW.school_id AND m.id = NEW.membership_id
          AND m.role = 'director' AND m.status = 'active' AND m.created_by IS NULL;
    IF NOT FOUND THEN RETURN NEW; END IF;
    UPDATE public.schools SET status = 'active', updated_at = now()
        WHERE id = NEW.school_id AND status = 'provisioning';
    IF FOUND THEN
        INSERT INTO public.audit_events (
            school_id, actor_kind, actor_account_id, actor_membership_id,
            action, entity_type, entity_id, changes, request_id
        ) VALUES (
            NEW.school_id, 'user', v_account, NEW.membership_id, 'school.activated', 'school',
            NEW.school_id, jsonb_build_object('school.status', jsonb_build_array('provisioning', 'active')),
            app.uuid_v7()
        );
    END IF;
    RETURN NEW;
END
$$;
CREATE TRIGGER invitations_activate_first_director
    AFTER UPDATE OF status ON invitations
    FOR EACH ROW WHEN (OLD.status <> 'accepted' AND NEW.status = 'accepted' AND NEW.created_by IS NULL)
    EXECUTE FUNCTION app.activate_first_director_school();

REVOKE EXECUTE ON FUNCTION
    app.operator_create_school(bytea, uuid, text, text, text, text, text, smallint,
        uuid, text, text, text, text, uuid, text[], uuid, bytea, timestamptz),
    app.operator_resend_first_invitation(bytea, uuid, text, uuid, bytea, timestamptz),
    app.operator_first_invitation(bytea, uuid),
    app.activate_first_director_school()
    FROM PUBLIC;
GRANT EXECUTE ON FUNCTION
    app.operator_create_school(bytea, uuid, text, text, text, text, text, smallint,
        uuid, text, text, text, text, uuid, text[], uuid, bytea, timestamptz),
    app.operator_resend_first_invitation(bytea, uuid, text, uuid, bytea, timestamptz),
    app.operator_first_invitation(bytea, uuid)
    TO manbitna_app;
