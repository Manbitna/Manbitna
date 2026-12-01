-- 0024: correcting the start of a stint that has not begun (feature 003 US2 T041; research R6,
-- contracts `StaffUpdate`: "starts_on can change only while it is in the future"). Forward-only.
--
-- 0017 left `starts_on` out of the column grants ("the start is never rewritten"). A start in the
-- future is not history yet, so it may be corrected until it takes effect. The grant is paired with a
-- guard that does not trust the caller: the start of a stint that has begun, or a new start in the
-- past, is refused for every path to the table. "Today" is the school's own, in its time zone.

GRANT UPDATE (starts_on) ON staff TO manbitna_app;

-- SECURITY INVOKER: it reads the caller's own school (RLS), like the other guards of 003.
CREATE FUNCTION app.staff_start_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
DECLARE
    v_today date;
BEGIN
    SELECT (now() AT TIME ZONE s.timezone)::date INTO v_today FROM public.schools s WHERE s.id = OLD.school_id;
    IF v_today IS NULL OR OLD.starts_on <= v_today OR NEW.starts_on < v_today THEN
        RAISE EXCEPTION 'the start of a stint that has begun is never rewritten, and a start is never in the past'
            USING ERRCODE = '23514', CONSTRAINT = 'staff_start_locked';
    END IF;
    RETURN NEW;
END
$$;
REVOKE EXECUTE ON FUNCTION app.staff_start_guard() FROM PUBLIC;

CREATE TRIGGER staff_start_guard BEFORE UPDATE OF starts_on ON staff
    FOR EACH ROW WHEN (NEW.starts_on IS DISTINCT FROM OLD.starts_on)
    EXECUTE FUNCTION app.staff_start_guard();
