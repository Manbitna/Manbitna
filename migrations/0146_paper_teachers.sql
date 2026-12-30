-- 061 FR-004: whether the school has a teacher on paper, for the menu. A function, like app.chat_enabled:
-- a plain subquery in the context statement cannot see the context that statement just set.
CREATE FUNCTION app.paper_teachers(p_membership_id uuid) RETURNS boolean
    LANGUAGE plpgsql VOLATILE
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF p_membership_id IS DISTINCT FROM app.current_membership_id() THEN
        RETURN false;
    END IF;
    RETURN EXISTS (SELECT FROM public.staff s
                    WHERE s.school_id = app.current_school_id()
                      AND (s.ends_on IS NULL OR s.ends_on > current_date)
                      AND (SELECT w.on_paper FROM public.staff_work_marks w
                            WHERE w.school_id = s.school_id AND w.person_id = s.person_id
                            ORDER BY w.set_at DESC, w.id DESC LIMIT 1));
END
$$;
REVOKE EXECUTE ON FUNCTION app.paper_teachers(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.paper_teachers(uuid) TO manbitna_app;
