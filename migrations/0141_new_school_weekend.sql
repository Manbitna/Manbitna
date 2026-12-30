-- 008 FR-013: a new school in Algeria starts with Friday and Saturday as its weekend. Only the insert into
-- schools differs from 0060; the grants of the function stay.
CREATE OR REPLACE FUNCTION app.operator_create_school(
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
        id, slug, name_ar, name_latin, timezone, currency, currency_minor_units, palette_id, typeface,
        weekend_days
    ) VALUES (
        p_school_id, p_slug, p_name_ar, p_name_latin, p_timezone, p_currency, p_currency_minor_units,
        'sidr', 'readex_pro',
        CASE WHEN p_timezone = 'Africa/Algiers' THEN '{5,6}'::smallint[] ELSE '{}'::smallint[] END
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
