-- FR-027: jobs in the demo edition may enter active visitor copies only.
CREATE FUNCTION app.demo_inbox_copies(p_school uuid)
RETURNS SETOF uuid LANGUAGE sql STABLE SECURITY DEFINER
SET search_path = pg_catalog, public, pg_temp AS $$
    SELECT copy.school_id
    FROM public.demo_copies copy JOIN public.schools school ON school.id = copy.school_id
    WHERE school.status = 'active' AND (p_school IS NULL OR copy.school_id = p_school)
    ORDER BY copy.school_id
$$;

REVOKE EXECUTE ON FUNCTION app.demo_inbox_copies(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.demo_inbox_copies(uuid) TO manbitna_app;
