-- 0138: absences announced by a pupil's family (059; data-model.md). Every version of a report is a row; the
-- highest version is the report. The reason can be health data: a restrictive policy keeps the whole row from
-- everyone but the office and the pupil's verified guardians, and the daily job erases it (FR-013, FR-017).

CREATE TYPE pupil_absence_category AS ENUM ('illness', 'appointment', 'family', 'travel', 'other');
CREATE TYPE pupil_absence_channel AS ENUM ('app', 'web', 'phone', 'desk', 'assistant');

CREATE TABLE pupil_absence_notices (
    id uuid PRIMARY KEY,
    school_id uuid NOT NULL REFERENCES schools (id),
    -- The report: the id of its first version.
    notice_id uuid NOT NULL,
    version smallint NOT NULL CHECK (version >= 1),
    student_id uuid NOT NULL,
    starts_on date NOT NULL,
    ends_on date NOT NULL CHECK (ends_on > starts_on),
    -- Null only once erased, and in the cancellation of a report whose reason is erased.
    category pupil_absence_category,
    cancelled boolean NOT NULL DEFAULT false,
    office_reason text CHECK (char_length(office_reason) BETWEEN 1 AND 280),
    channel pupil_absence_channel NOT NULL,
    actor_id uuid NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    UNIQUE (school_id, notice_id, version),
    CHECK ((version = 1) = (id = notice_id)),
    FOREIGN KEY (school_id, notice_id) REFERENCES pupil_absence_notices (school_id, id),
    FOREIGN KEY (school_id, student_id) REFERENCES students (school_id, id),
    FOREIGN KEY (school_id, actor_id) REFERENCES memberships (school_id, id)
);
CREATE INDEX pupil_absence_notices_student ON pupil_absence_notices (school_id, student_id, ends_on);
CREATE INDEX pupil_absence_notices_days ON pupil_absence_notices (school_id, ends_on, starts_on);

SELECT app.enable_tenant_rls('pupil_absence_notices'::regclass);
GRANT SELECT, INSERT ON pupil_absence_notices TO manbitna_app;
GRANT UPDATE (category) ON pupil_absence_notices TO manbitna_app;

-- The pupils of the signed-in guardian through a verified link (FR-012). `app.guardian_student_ids` does not
-- ask for the verification.
CREATE FUNCTION app.verified_child_ids() RETURNS SETOF uuid
    LANGUAGE sql STABLE
    SET search_path = pg_catalog, public, pg_temp
    AS $$
        SELECT l.student_id
          FROM public.guardian_links l
          JOIN public.guardians g ON g.school_id = l.school_id AND g.id = l.guardian_id
          JOIN public.students s ON s.school_id = l.school_id AND s.id = l.student_id AND s.status = 'enrolled'
          JOIN public.schools school ON school.id = l.school_id
         WHERE l.school_id = (SELECT app.current_school_id())
           AND g.person_id = (SELECT app.current_person_id())
           AND l.verified_at IS NOT NULL
           AND daterange(l.starts_on, l.ends_on) @> (now() AT TIME ZONE school.timezone)::date
    $$;
REVOKE EXECUTE ON FUNCTION app.verified_child_ids() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.verified_child_ids() TO manbitna_app;

CREATE POLICY pupil_absence_notices_readers ON pupil_absence_notices
    AS RESTRICTIVE FOR SELECT TO manbitna_app
    USING ((SELECT app.current_actor_kind()) = 'system'
        OR (SELECT app.current_actor_role()) IN ('director', 'administrator')
        OR ((SELECT app.current_actor_role()) = 'guardian' AND student_id IN (SELECT app.verified_child_ids())));
CREATE POLICY pupil_absence_notices_writers ON pupil_absence_notices
    AS RESTRICTIVE FOR INSERT TO manbitna_app
    WITH CHECK (actor_id = (SELECT app.current_membership_id()) AND (category IS NOT NULL OR cancelled)
        AND ((SELECT app.current_actor_role()) IN ('director', 'administrator')
            OR ((SELECT app.current_actor_role()) = 'guardian' AND student_id IN (SELECT app.verified_child_ids()))));

-- Constitution IV: a version never changes. FR-017: the daily job erases its reason, 90 days after its last day.
CREATE FUNCTION app.pupil_absence_notices_guard() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF app.in_maintenance(OLD.school_id) THEN
        RETURN NEW;
    END IF;
    IF (to_jsonb(NEW) - 'category') IS DISTINCT FROM (to_jsonb(OLD) - 'category')
       OR NEW.category IS NOT NULL
       OR app.current_actor_kind() IS DISTINCT FROM 'system'
       OR OLD.ends_on + 90 > current_date THEN
        RAISE EXCEPTION 'a report of an absence is append-only; its reason is erased by the retention job'
            USING ERRCODE = '42501', CONSTRAINT = 'pupil_absence_notices_append_only';
    END IF;
    RETURN NEW;
END
$$;
REVOKE EXECUTE ON FUNCTION app.pupil_absence_notices_guard() FROM PUBLIC;
CREATE TRIGGER pupil_absence_notices_guard BEFORE UPDATE ON pupil_absence_notices
    FOR EACH ROW EXECUTE FUNCTION app.pupil_absence_notices_guard();

-- The reports that announce something: the latest version, unless cancelled.
CREATE VIEW active_pupil_absences WITH (security_invoker = true) AS
SELECT n.*
  FROM pupil_absence_notices n
 WHERE NOT n.cancelled
   AND NOT EXISTS (SELECT 1 FROM pupil_absence_notices later
                    WHERE later.school_id = n.school_id AND later.notice_id = n.notice_id AND later.version > n.version);
GRANT SELECT ON active_pupil_absences TO manbitna_app;

-- FR-007: which of these pupils are announced absent on a day. The only thing a teacher can learn of a report;
-- the pupils are those of a register the caller has already been allowed to open.
CREATE FUNCTION app.announced_absent(p_day date, p_students uuid[]) RETURNS SETOF uuid
    LANGUAGE sql STABLE SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
        SELECT DISTINCT a.student_id
          FROM public.active_pupil_absences a
         WHERE a.school_id = app.current_school_id()
           AND app.current_actor_role() IN ('director', 'administrator', 'teacher')
           AND a.student_id = ANY (p_students)
           AND a.starts_on <= p_day AND p_day < a.ends_on
    $$;
REVOKE EXECUTE ON FUNCTION app.announced_absent(date, uuid[]) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.announced_absent(date, uuid[]) TO manbitna_app;
