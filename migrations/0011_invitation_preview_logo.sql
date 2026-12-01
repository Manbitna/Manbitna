-- 0011: the invitation landing wears the school's logo, and campuses follow the settings rule
-- (feature 001 T055, T056; FR-002, FR-004). Part 1: invitation_preview.
--
-- `app.invitation_preview` gains `logo_object_key`, so the page a person opens before they have an
-- account can show the school's logo beside its name. A function's result columns cannot change in
-- place, so it is dropped and created again with the same name, signature and privileges: it stays
-- executable by `manbitna_app` only (it is already in APP_CALLABLE_FUNCTIONS) and revoked from PUBLIC.
-- It still returns a row only for a pending, unexpired invitation of a school that is not closed,
-- and the key is a public object name (logos are served from /logos/{key}).

DROP FUNCTION app.invitation_preview(bytea);

CREATE FUNCTION app.invitation_preview(p_token_hash bytea)
    RETURNS TABLE (school_slug text, school_name_ar text, school_name_latin text, palette_id text,
                   typeface text, default_language text, digit_system text, role text,
                   person_name_ar text, person_name_latin text, logo_object_key text)
    LANGUAGE sql STABLE
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
    SELECT s.slug, s.name_ar, s.name_latin, s.palette_id, s.typeface, s.default_language,
           s.digit_system::text, m.role::text, p.name_ar, p.name_latin, s.logo_object_key
      FROM public.invitations i
      JOIN public.schools s ON s.id = i.school_id AND s.status <> 'closed'
      JOIN public.memberships m ON m.school_id = i.school_id AND m.id = i.membership_id AND m.status = 'invited'
      JOIN public.persons p ON p.school_id = m.school_id AND p.id = m.person_id
     WHERE i.token_hash = p_token_hash AND i.status = 'pending' AND i.expires_at > now()
$$;

REVOKE EXECUTE ON FUNCTION app.invitation_preview(bytea) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.invitation_preview(bytea) TO manbitna_app;

-- Part 2: who may add or archive a campus. A campus is part of the school's setup, so it follows the
-- rule of `schools` (migration 0002): the director, or an administrator holding manage_roles, through
-- `app.can_manage_school()`, which is already callable by manbitna_app. Until now only tenant
-- isolation held at the database, and the role was checked by the application alone. Reading
-- campuses stays open to every role of the school (a teacher's screens name the campus). The owner
-- role keeps its own policy, so provisioning and the seed are not affected. No new function.
CREATE POLICY campuses_manage_insert ON campuses AS RESTRICTIVE FOR INSERT TO manbitna_app
    WITH CHECK ((SELECT app.can_manage_school()));
CREATE POLICY campuses_manage_update ON campuses AS RESTRICTIVE FOR UPDATE TO manbitna_app
    USING ((SELECT app.can_manage_school())) WITH CHECK ((SELECT app.can_manage_school()));
