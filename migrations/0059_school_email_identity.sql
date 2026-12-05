-- 016 FR-009: public branding for one validated school host, without tenant context.
CREATE FUNCTION app.school_email_identity(p_slug text)
    RETURNS TABLE (id uuid, name_ar text, name_latin text, palette_id text, logo_object_key text)
    LANGUAGE sql STABLE STRICT
    SECURITY DEFINER
    SET search_path = pg_catalog, pg_temp
    AS $$
        SELECT s.id, s.name_ar, s.name_latin, s.palette_id, s.logo_object_key
          FROM public.schools s
         WHERE s.slug = p_slug AND s.status <> 'closed'::public.school_status
    $$;

REVOKE EXECUTE ON FUNCTION app.school_email_identity(text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.school_email_identity(text) TO manbitna_app;
