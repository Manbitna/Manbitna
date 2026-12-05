-- 0058: school hostname labels and the public address lookup (014 T002; FR-001, FR-006).
-- Report legacy conflicts before rollout; never rename an existing school.

DO $$
DECLARE
    v_conflicts text;
BEGIN
    SELECT string_agg(quote_literal(s.slug), ', ' ORDER BY s.slug)
      INTO v_conflicts
      FROM public.schools s
     WHERE s.slug COLLATE "C" !~ '^[a-z0-9][a-z0-9-]{1,38}[a-z0-9]$'
        OR s.slug LIKE 'xn--%'
        OR s.slug IN ('demo', 'staging', 'send', 'rsend', 'www');
    IF v_conflicts IS NOT NULL THEN
        RAISE EXCEPTION 'school host migration refused conflicting school slugs'
            USING ERRCODE = '23514', DETAIL = v_conflicts,
                  HINT = 'School slugs must be nonreserved 3-40 character lowercase ASCII hostname labels, without an xn-- prefix.';
    END IF;
END
$$;

-- These checks also validate existing rows; no NOT VALID constraint is left behind.
ALTER TABLE public.schools
    ADD CONSTRAINT schools_slug_host_label
        CHECK (slug COLLATE "C" ~ '^[a-z0-9][a-z0-9-]{1,38}[a-z0-9]$' AND slug NOT LIKE 'xn--%'),
    ADD CONSTRAINT schools_slug_not_reserved
        CHECK (slug NOT IN ('demo', 'staging', 'send', 'rsend', 'www'));

CREATE FUNCTION app.school_host_id(p_slug text) RETURNS uuid
    LANGUAGE sql STABLE STRICT
    SECURITY DEFINER
    SET search_path = pg_catalog, pg_temp
    AS $$
        SELECT s.id
          FROM public.schools s
         WHERE s.slug = p_slug AND s.status <> 'closed'::public.school_status
    $$;

REVOKE EXECUTE ON FUNCTION app.school_host_id(text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.school_host_id(text) TO manbitna_app;
