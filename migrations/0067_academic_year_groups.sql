-- 003 FR-008: retain every group and its historical schedule while moving creation to years.
ALTER TABLE groups
    ADD COLUMN academic_year_id uuid,
    ADD COLUMN active_from date,
    ADD COLUMN active_until date,
    ALTER COLUMN term_id DROP NOT NULL,
    ADD FOREIGN KEY (school_id, academic_year_id) REFERENCES academic_years (school_id, id);

-- The migration owner backfills all tenant rows before restoring forced RLS in this transaction.
ALTER TABLE groups NO FORCE ROW LEVEL SECURITY;
ALTER TABLE terms NO FORCE ROW LEVEL SECURITY;
UPDATE groups g
   SET academic_year_id = t.academic_year_id, active_from = t.starts_on, active_until = t.ends_on
  FROM terms t
 WHERE t.school_id = g.school_id AND t.id = g.term_id;
ALTER TABLE terms FORCE ROW LEVEL SECURITY;
ALTER TABLE groups FORCE ROW LEVEL SECURITY;

ALTER TABLE groups
    ALTER COLUMN academic_year_id SET NOT NULL,
    ALTER COLUMN active_from SET NOT NULL,
    ALTER COLUMN active_until SET NOT NULL,
    ADD CONSTRAINT groups_activity_period CHECK (active_from < active_until);

CREATE INDEX groups_academic_year ON groups (school_id, academic_year_id);
CREATE UNIQUE INDEX groups_year_label_active
    ON groups (school_id, academic_year_id, programme_id, label)
    WHERE archived_at IS NULL AND term_id IS NULL;

CREATE OR REPLACE FUNCTION app.groups_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
DECLARE
    period_start date;
    period_end date;
BEGIN
    IF app.in_maintenance(NEW.school_id) AND (
        TG_OP <> 'INSERT' OR
        (NEW.academic_year_id IS NOT NULL AND NEW.active_from IS NOT NULL AND NEW.active_until IS NOT NULL)
    ) THEN
        RETURN NEW;
    END IF;
    IF TG_OP = 'INSERT' THEN
        IF NOT app.in_maintenance(NEW.school_id)
           AND NOT EXISTS (SELECT FROM public.programmes p
                           WHERE p.school_id = NEW.school_id AND p.id = NEW.programme_id AND p.enabled) THEN
            RAISE EXCEPTION 'a disabled programme takes no new groups'
                USING ERRCODE = '23514', CONSTRAINT = 'groups_programme_enabled';
        END IF;
        IF NEW.term_id IS NOT NULL THEN
            SELECT t.academic_year_id, t.starts_on, t.ends_on
              INTO NEW.academic_year_id, NEW.active_from, NEW.active_until
              FROM public.terms t WHERE t.school_id = NEW.school_id AND t.id = NEW.term_id;
            IF NOT FOUND THEN
                RAISE EXCEPTION 'unknown group term'
                    USING ERRCODE = '23503', CONSTRAINT = 'groups_school_id_term_id_fkey';
            END IF;
        ELSE
            SELECT y.starts_on, y.ends_on INTO period_start, period_end
              FROM public.academic_years y
             WHERE y.school_id = NEW.school_id AND y.id = NEW.academic_year_id
               FOR SHARE;
            IF NOT FOUND THEN
                RAISE EXCEPTION 'unknown group academic year'
                    USING ERRCODE = '23503', CONSTRAINT = 'groups_school_id_academic_year_id_fkey';
            END IF;
            NEW.active_from := coalesce(NEW.active_from, period_start);
            NEW.active_until := coalesce(NEW.active_until, period_end);
            IF NEW.active_from < period_start OR NEW.active_until > period_end THEN
                RAISE EXCEPTION 'group activity dates must be inside the academic year'
                    USING ERRCODE = '23514', CONSTRAINT = 'groups_activity_period';
            END IF;
        END IF;
    ELSIF NOT app.in_maintenance(NEW.school_id) AND (
        NEW.programme_id IS DISTINCT FROM OLD.programme_id
        OR NEW.term_id IS DISTINCT FROM OLD.term_id
        OR NEW.academic_year_id IS DISTINCT FROM OLD.academic_year_id
        OR NEW.active_from IS DISTINCT FROM OLD.active_from
        OR NEW.active_until IS DISTINCT FROM OLD.active_until
    ) THEN
        RAISE EXCEPTION 'group programme and activity period are immutable'
            USING ERRCODE = '23514', CONSTRAINT = 'groups_programme_period_immutable';
    END IF;
    RETURN NEW;
END
$$;
REVOKE EXECUTE ON FUNCTION app.groups_guard() FROM PUBLIC;
