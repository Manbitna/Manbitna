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

-- Recurring sessions use the same group activity dates as previews and one-off changes.
CREATE OR REPLACE FUNCTION app.desired_sessions(p_from date, p_to date)
RETURNS TABLE (
    school_id            uuid,
    group_id             uuid,
    session_date         date,
    start_time           time,
    end_time             time,
    teacher_id           uuid,
    room_id              uuid,
    slot_key             uuid,
    timetable_slot_id    uuid,
    timetable_id         uuid,
    status               public.session_status,
    cancel_reason        public.cancel_reason,
    cancel_exception_id  uuid
)
    LANGUAGE sql STABLE
    AS $$
    WITH days AS (
        SELECT g.d::date AS day, extract(isodow FROM g.d)::smallint AS weekday
          FROM generate_series(p_from::timestamp, (p_to - 1)::timestamp, interval '1 day') AS g (d)
    ),
    governing AS (
        SELECT days.day, days.weekday, v.id AS timetable_id
          FROM days
         CROSS JOIN LATERAL (
              SELECT t.id
                FROM public.timetables t
               WHERE t.school_id = (SELECT app.current_school_id())
                 AND t.status IN ('published', 'superseded')
                 AND t.effective_from <= days.day
                 AND (t.effective_to IS NULL OR days.day < t.effective_to)
               ORDER BY (t.kind = 'special') DESC, t.effective_from DESC, t.id
               LIMIT 1) AS v
    )
    SELECT sl.school_id,
           sl.group_id,
           gv.day,
           sl.start_time,
           sl.end_time,
           sl.teacher_id,
           sl.room_id,
           sl.slot_key,
           sl.id,
           sl.timetable_id,
           CASE WHEN ex.id IS NULL THEN 'scheduled'::public.session_status ELSE 'cancelled'::public.session_status END,
           ex.kind::text::public.cancel_reason,
           ex.id
      FROM governing gv
      JOIN public.timetable_slots sl
        ON sl.school_id = (SELECT app.current_school_id())
       AND sl.timetable_id = gv.timetable_id
       AND sl.weekday = gv.weekday
       AND sl.removed_at IS NULL
      JOIN public.groups gr
        ON gr.school_id = sl.school_id AND gr.id = sl.group_id AND gr.archived_at IS NULL
       AND gr.active_from <= gv.day AND gv.day < gr.active_until
      LEFT JOIN LATERAL (
           SELECT e.id, e.kind
             FROM public.calendar_exceptions e
            WHERE e.school_id = sl.school_id
              AND e.status = 'published'
              AND e.starts_on <= gv.day AND gv.day < e.ends_on
              AND (e.programme_id IS NULL OR e.programme_id = gr.programme_id)
            ORDER BY e.starts_on, e.id
            LIMIT 1) AS ex ON true
$$;
REVOKE EXECUTE ON FUNCTION app.desired_sessions(date, date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.desired_sessions(date, date) TO manbitna_app;
