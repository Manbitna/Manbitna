-- 0025: spreadsheet import of students and guardians (feature 002 T075, T076; research R10;
-- data-model.md Import batch, Import row). Forward-only.
--
-- 0010 left the import tables and enums to this migration ("the import enums belong to the import
-- migration"). Parsing happens in the browser and on the phone; the Worker only validates and
-- normalises 50-row chunks, so everything heavy is set-based SQL here:
--
--   app.analyse_import(batch)           matches students (R7), guardians by number, duplicates in the file
--   app.apply_import_chunk(batch, n)    creates the next n rows, audit included, client-driven and resumable
--   app.purge_stale_imports()           the daily job: cancels batches unconfirmed for 7 days, erases payloads
--
-- The two first are SECURITY INVOKER: row-level security of the caller applies, and the school
-- comes from the unforgeable request context (app.current_school_id()), never from a setting. The
-- purge is SECURITY DEFINER and runs only for a system job entered through app.begin_job.
--
-- The personal payload of a batch (`input`, `student_name_key`, `guardian_name_keys`, `student_dob`,
-- `guardian_phones`) is erased in the transaction that ends the batch (completion, cancellation).

-- ---------------------------------------------------------------------------------------------
-- Part 1: enumerations and tables (T075)
-- ---------------------------------------------------------------------------------------------

CREATE TYPE import_status AS ENUM ('uploading', 'analysed', 'applying', 'completed', 'cancelled');
CREATE TYPE import_source AS ENUM ('csv', 'xlsx');
CREATE TYPE import_date_format AS ENUM ('auto', 'dmy', 'mdy', 'ymd');
CREATE TYPE import_row_status AS ENUM ('pending', 'ready', 'needs_review', 'error');
CREATE TYPE import_decision AS ENUM ('create', 'skip');
CREATE TYPE import_outcome AS ENUM ('pending', 'created', 'skipped', 'failed');

CREATE TABLE import_batches (
    id                   uuid PRIMARY KEY,
    school_id            uuid NOT NULL REFERENCES schools (id),
    file_name            text NOT NULL CHECK (btrim(file_name) <> '' AND char_length(file_name) <= 200),
    source_format        import_source NOT NULL,
    date_format          import_date_format NOT NULL,
    rows_expected        integer NOT NULL CHECK (rows_expected BETWEEN 1 AND 2000),
    status               import_status NOT NULL DEFAULT 'uploading',
    skip_errors          boolean NOT NULL DEFAULT false,
    rows_ready           integer NOT NULL DEFAULT 0 CHECK (rows_ready >= 0),
    rows_needs_review    integer NOT NULL DEFAULT 0 CHECK (rows_needs_review >= 0),
    rows_error           integer NOT NULL DEFAULT 0 CHECK (rows_error >= 0),
    students_created     integer NOT NULL DEFAULT 0 CHECK (students_created >= 0),
    guardians_created    integer NOT NULL DEFAULT 0 CHECK (guardians_created >= 0),
    guardians_linked     integer NOT NULL DEFAULT 0 CHECK (guardians_linked >= 0),
    links_created        integer NOT NULL DEFAULT 0 CHECK (links_created >= 0),
    rows_skipped         integer NOT NULL DEFAULT 0 CHECK (rows_skipped >= 0),
    rows_failed          integer NOT NULL DEFAULT 0 CHECK (rows_failed >= 0),
    created_by           uuid NOT NULL,
    created_at           timestamptz NOT NULL DEFAULT now(),
    confirmed_by         uuid,
    confirmed_at         timestamptz,
    completed_at         timestamptz,
    -- `import_rows.input` and the derived keys were erased.
    payload_purged_at    timestamptz,
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, created_by) REFERENCES memberships (school_id, id),
    FOREIGN KEY (school_id, confirmed_by) REFERENCES memberships (school_id, id),
    CONSTRAINT import_batches_confirmed_together CHECK ((confirmed_by IS NULL) = (confirmed_at IS NULL))
);
-- One open batch per school: creating a new one needs the previous completed or cancelled.
CREATE UNIQUE INDEX import_batches_one_open ON import_batches (school_id)
    WHERE status IN ('uploading', 'analysed', 'applying');
CREATE INDEX import_batches_history ON import_batches (school_id, created_at DESC);

SELECT app.enable_tenant_rls('import_batches');
GRANT SELECT, INSERT ON import_batches TO manbitna_app;
GRANT UPDATE (status, skip_errors, rows_ready, rows_needs_review, rows_error, students_created,
              guardians_created, guardians_linked, links_created, rows_skipped, rows_failed,
              confirmed_by, confirmed_at, completed_at, payload_purged_at)
    ON import_batches TO manbitna_app;

CREATE TABLE import_rows (
    id                  uuid PRIMARY KEY DEFAULT app.uuid_v7(),
    school_id           uuid NOT NULL REFERENCES schools (id),
    batch_id            uuid NOT NULL,
    row_no              integer NOT NULL CHECK (row_no >= 1),
    chunk_index         integer NOT NULL CHECK (chunk_index >= 0),
    -- Canonical row `{student: {...}, guardians: [...]}` as normalised by the Worker. Personal data:
    -- NULL once the batch has ended.
    input               jsonb,
    -- Computed in Rust (crates/arabic): arabic.normalise(name_ar) || ' ' || lower(name_latin), for the
    -- student and for each guardian slot. Personal data: NULL / empty once the batch has ended.
    student_name_key    text,
    guardian_name_keys  text[] NOT NULL DEFAULT '{}',
    student_dob         date,
    -- E.164 numbers of the guardian slots, one element per slot (NULL where a slot has none). Empty
    -- when the importer lacks contact_visibility. Personal data.
    guardian_phones     text[] NOT NULL DEFAULT '{}',
    status              import_row_status NOT NULL DEFAULT 'pending',
    -- [{code, severity, field?, related?: {student_id?, row_no?, guardian_id?}}]: no names.
    issues              jsonb NOT NULL DEFAULT '[]' CHECK (jsonb_typeof(issues) = 'array'),
    proposal            jsonb NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(proposal) = 'object'),
    decision            import_decision,
    outcome             import_outcome NOT NULL DEFAULT 'pending',
    student_id          uuid,
    applied_at          timestamptz,
    UNIQUE (school_id, id),
    UNIQUE (school_id, batch_id, row_no),
    FOREIGN KEY (school_id, batch_id) REFERENCES import_batches (school_id, id),
    -- Deferred: apply gives a row its new student id before the student is inserted, in one transaction.
    FOREIGN KEY (school_id, student_id) REFERENCES students (school_id, id) DEFERRABLE INITIALLY DEFERRED
);
CREATE INDEX import_rows_status ON import_rows (school_id, batch_id, status);
CREATE INDEX import_rows_pending ON import_rows (school_id, batch_id, row_no) WHERE outcome = 'pending';

SELECT app.enable_tenant_rls('import_rows');
GRANT SELECT, INSERT ON import_rows TO manbitna_app;
GRANT UPDATE (chunk_index, input, student_name_key, guardian_name_keys, student_dob, guardian_phones,
              status, issues, proposal, decision, outcome, student_id, applied_at)
    ON import_rows TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- Part 2: analysis (T076)
-- ---------------------------------------------------------------------------------------------

-- Matches the staged rows of a batch against the school's records and against each other and writes
-- `issues`, `proposal` and `status` per row (nothing is created). Safe to repeat: the issues the
-- Worker wrote at upload (parse errors) are kept; the ones computed here are replaced.
--
-- Names are compatible when their keys are equal, one contains the other, or similarity >= 0.5. A
-- guardian is linked by number only when exactly one current guardian holds it and the names are
-- compatible; a shared number never links on its own (constitution III).
--
-- Row status: `error` for any error issue except `dob_ambiguous`; `needs_review` for
-- `dob_ambiguous` (the date format of the mapping step resolves it; the row can only be skipped
-- otherwise) and for a possible or in-file duplicate or a shared number; otherwise `ready`.
CREATE FUNCTION app.analyse_import(p_batch_id uuid)
    RETURNS TABLE (ready_count integer, review_count integer, error_count integer)
    LANGUAGE plpgsql
    AS $$
DECLARE
    v_school uuid := (SELECT app.current_school_id());
    v_status public.import_status;
    v_expected integer;
BEGIN
    IF v_school IS NULL THEN
        RAISE EXCEPTION 'analysing an import needs a signed-in member of the school' USING ERRCODE = '55000';
    END IF;
    SELECT b.status, b.rows_expected INTO v_status, v_expected FROM public.import_batches b
     WHERE b.school_id = v_school AND b.id = p_batch_id;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'no import batch %', p_batch_id USING ERRCODE = 'P0002';
    END IF;
    -- Only a batch whose every row has arrived can be analysed.
    IF v_status NOT IN ('uploading', 'analysed')
       OR (SELECT count(*) FROM public.import_rows r WHERE r.school_id = v_school AND r.batch_id = p_batch_id) <> v_expected THEN
        RAISE EXCEPTION 'import batch % cannot be analysed', p_batch_id USING ERRCODE = '55000';
    END IF;

    WITH
    rows_ AS MATERIALIZED (
        SELECT r.id, r.row_no, r.input, r.student_name_key AS skey, r.student_dob AS dob,
               r.guardian_name_keys AS gkeys, r.guardian_phones AS gphones, r.issues
          FROM public.import_rows r
         WHERE r.school_id = v_school AND r.batch_id = p_batch_id AND r.input IS NOT NULL),
    -- The issues written at upload, without those this function computes.
    kept AS (
        SELECT r.id, coalesce(jsonb_agg(i.issue) FILTER (WHERE i.issue IS NOT NULL), '[]'::jsonb) AS issues
          FROM rows_ r
          LEFT JOIN LATERAL jsonb_array_elements(r.issues) AS i(issue)
                 ON i.issue->>'code' <> ALL (ARRAY['possible_duplicate', 'duplicate_in_file', 'phone_shared',
                        'phone_name_mismatch', 'school_number_taken', 'school_number_in_file', 'email_in_use'])
         GROUP BY r.id),
    -- A student of the school with the same date of birth and the same or a similar name (R7).
    s_dup AS (
        SELECT r.id, m.student_id, m.ord,
               jsonb_build_object('code', 'possible_duplicate', 'severity', 'warning',
                                  'related', jsonb_build_object('student_id', m.student_id, 'basis', m.basis)) AS issue
          FROM rows_ r
          CROSS JOIN LATERAL (
                SELECT s.id AS student_id,
                       CASE WHEN p.name_search = r.skey THEN 'name_dob' ELSE 'similar_name_dob' END AS basis,
                       row_number() OVER (ORDER BY (p.name_search = r.skey) DESC, s.school_number, s.id) AS ord
                  FROM public.students s
                  JOIN public.persons p ON p.school_id = s.school_id AND p.id = s.person_id
                 WHERE s.school_id = v_school AND r.dob IS NOT NULL AND r.skey <> ''
                   AND s.date_of_birth = r.dob
                   AND (p.name_search = r.skey OR public.similarity(p.name_search, r.skey) >= 0.6)
                 ORDER BY (p.name_search = r.skey) DESC, s.school_number, s.id
                 LIMIT 5) m),
    -- The same student twice in the file: both rows are flagged.
    f_dup AS (
        SELECT a.id,
               jsonb_build_object('code', 'duplicate_in_file', 'severity', 'warning',
                                  'related', jsonb_build_object('row_no', b.row_no)) AS issue
          FROM rows_ a
          CROSS JOIN LATERAL (
                SELECT o.row_no FROM rows_ o
                 WHERE o.row_no <> a.row_no AND a.dob IS NOT NULL AND o.dob = a.dob
                   AND a.skey <> '' AND o.skey <> ''
                   AND (a.skey = o.skey OR public.similarity(a.skey, o.skey) >= 0.6)
                 ORDER BY o.row_no LIMIT 3) b),
    sn AS (SELECT r.id, NULLIF(r.input->'student'->>'school_number', '') AS no FROM rows_ r),
    s_no AS (
        SELECT sn.id,
               jsonb_build_object('code', 'school_number_taken', 'severity', 'error', 'field', 'school_number') AS issue
          FROM sn
         WHERE sn.no IS NOT NULL
           AND EXISTS (SELECT 1 FROM public.students s WHERE s.school_id = v_school AND s.school_number = sn.no)
        UNION ALL
        SELECT sn.id,
               jsonb_build_object('code', 'school_number_in_file', 'severity', 'error', 'field', 'school_number',
                                  'related', jsonb_build_object('row_no', o.row_no))
          FROM sn
          CROSS JOIN LATERAL (
                SELECT r2.row_no FROM rows_ r2 JOIN sn sn2 ON sn2.id = r2.id
                 WHERE sn2.no = sn.no AND r2.id <> sn.id ORDER BY r2.row_no LIMIT 1) o
         WHERE sn.no IS NOT NULL),
    -- The guardian slots of the file.
    slots AS MATERIALIZED (
        SELECT r.id AS row_id, r.row_no, g.ord::integer AS slot,
               coalesce(r.gkeys[g.ord::integer], '') AS nk,
               NULLIF(r.gphones[g.ord::integer], '') AS phone,
               NULLIF(lower(btrim(g.elem->>'email')), '') AS email
          FROM rows_ r
          CROSS JOIN LATERAL jsonb_array_elements(coalesce(r.input->'guardians', '[]'::jsonb)) WITH ORDINALITY AS g(elem, ord)),
    -- Earlier slots of the file with the same number, compatible or not.
    pairs AS (
        SELECT s.row_id, s.slot, a.row_no AS a_row, a.slot AS a_slot,
               (s.nk <> '' AND a.nk <> ''
                AND (s.nk = a.nk OR position(s.nk IN a.nk) > 0 OR position(a.nk IN s.nk) > 0
                     OR public.similarity(s.nk, a.nk) >= 0.5)) AS compat
          FROM slots s
          JOIN slots a ON s.phone IS NOT NULL AND a.phone = s.phone AND (a.row_no, a.slot) < (s.row_no, s.slot)),
    nonroot AS (SELECT DISTINCT row_id, slot FROM pairs WHERE compat),
    -- A slot links to the earliest compatible slot that is not itself a link (a root), so apply never
    -- follows a chain.
    anchors AS (
        SELECT DISTINCT ON (p.row_id, p.slot) p.row_id, p.slot, p.a_row, p.a_slot
          FROM pairs p
          JOIN slots a ON a.row_no = p.a_row AND a.slot = p.a_slot
         WHERE p.compat
           AND NOT EXISTS (SELECT 1 FROM nonroot n WHERE n.row_id = a.row_id AND n.slot = a.slot)
         ORDER BY p.row_id, p.slot, p.a_row, p.a_slot),
    clash AS (
        SELECT DISTINCT ON (row_id, slot) row_id, slot, a_row
          FROM pairs WHERE NOT compat ORDER BY row_id, slot, a_row),
    -- The current guardians of the school holding the number.
    holders AS (
        SELECT s.row_id, s.slot, count(*) AS n, (array_agg(h.guardian_id))[1] AS gid, bool_or(h.compat) AS compat
          FROM slots s
          CROSS JOIN LATERAL (
                SELECT gu.id AS guardian_id,
                       (s.nk <> '' AND pe.name_search <> ''
                        AND (s.nk = pe.name_search OR position(s.nk IN pe.name_search) > 0
                             OR position(pe.name_search IN s.nk) > 0
                             OR public.similarity(s.nk, pe.name_search) >= 0.5)) AS compat
                  FROM public.contact_numbers n
                  JOIN public.guardians gu ON gu.school_id = n.school_id AND gu.person_id = n.person_id
                  JOIN public.persons pe ON pe.school_id = gu.school_id AND pe.id = gu.person_id
                 WHERE n.school_id = v_school AND n.ends_on IS NULL AND n.number_e164 = s.phone) h
         WHERE s.phone IS NOT NULL
         GROUP BY s.row_id, s.slot),
    acts AS (
        SELECT s.row_id, s.row_no, s.slot, s.email,
               CASE WHEN an.a_row IS NOT NULL THEN 'link_in_file'
                    WHEN h.n = 1 AND h.compat THEN 'link_existing'
                    WHEN h.n >= 1 OR cl.a_row IS NOT NULL THEN 'create_shared_phone'
                    ELSE 'create' END AS action,
               CASE WHEN an.a_row IS NULL AND h.n = 1 AND h.compat THEN h.gid END AS guardian_id,
               an.a_row, an.a_slot,
               CASE WHEN an.a_row IS NOT NULL THEN NULL
                    WHEN h.n >= 2 THEN
                         jsonb_build_object('code', 'phone_shared', 'severity', 'warning',
                                            'field', 'guardians.' || (s.slot - 1) || '.phone')
                    WHEN h.n = 1 AND NOT h.compat THEN
                         jsonb_build_object('code', 'phone_name_mismatch', 'severity', 'warning',
                                            'field', 'guardians.' || (s.slot - 1) || '.phone',
                                            'related', jsonb_build_object('guardian_id', h.gid))
                    WHEN cl.a_row IS NOT NULL THEN
                         jsonb_build_object('code', 'phone_shared', 'severity', 'warning',
                                            'field', 'guardians.' || (s.slot - 1) || '.phone',
                                            'related', jsonb_build_object('row_no', cl.a_row))
               END AS issue
          FROM slots s
          LEFT JOIN anchors an ON an.row_id = s.row_id AND an.slot = s.slot
          LEFT JOIN holders h ON h.row_id = s.row_id AND h.slot = s.slot
          LEFT JOIN clash cl ON cl.row_id = s.row_id AND cl.slot = s.slot),
    -- An email already used by another person of the school (or earlier in the file): the guardian is
    -- created without it.
    e_use AS (
        SELECT a.row_id,
               jsonb_build_object('code', 'email_in_use', 'severity', 'warning',
                                  'field', 'guardians.' || (a.slot - 1) || '.email') AS issue
          FROM acts a
         WHERE a.email IS NOT NULL AND a.action IN ('create', 'create_shared_phone')
           AND (EXISTS (SELECT 1 FROM public.persons p WHERE p.school_id = v_school AND p.email = a.email::citext)
                OR EXISTS (SELECT 1 FROM acts b
                            WHERE b.email = a.email AND b.action IN ('create', 'create_shared_phone')
                              AND (b.row_no, b.slot) < (a.row_no, a.slot)))),
    allissues AS (
        SELECT id, issue FROM s_dup
        UNION ALL SELECT id, issue FROM f_dup
        UNION ALL SELECT id, issue FROM s_no
        UNION ALL SELECT row_id, issue FROM acts WHERE issue IS NOT NULL
        UNION ALL SELECT row_id, issue FROM e_use),
    merged AS (
        SELECT r.id,
               k.issues || coalesce((SELECT jsonb_agg(ai.issue) FROM allissues ai WHERE ai.id = r.id), '[]'::jsonb) AS issues
          FROM rows_ r JOIN kept k ON k.id = r.id),
    props AS (
        SELECT r.id,
               jsonb_build_object('student',
                                  CASE WHEN EXISTS (SELECT 1 FROM s_dup d WHERE d.id = r.id) THEN 'existing' ELSE 'create' END)
               || coalesce((SELECT jsonb_build_object('student_id', d.student_id) FROM s_dup d WHERE d.id = r.id AND d.ord = 1),
                           '{}'::jsonb)
               || jsonb_build_object('guardians', coalesce((
                        SELECT jsonb_agg(
                                 jsonb_build_object('slot', a.slot, 'action', a.action)
                                 || CASE WHEN a.guardian_id IS NOT NULL
                                         THEN jsonb_build_object('guardian_id', a.guardian_id) ELSE '{}'::jsonb END
                                 || CASE WHEN a.a_row IS NOT NULL
                                         THEN jsonb_build_object('row_no', a.a_row, 'of_slot', a.a_slot) ELSE '{}'::jsonb END
                                 ORDER BY a.slot)
                          FROM acts a WHERE a.row_id = r.id), '[]'::jsonb)) AS proposal
          FROM rows_ r)
    UPDATE public.import_rows r
       SET issues = m.issues,
           proposal = p.proposal,
           status = (CASE
                       WHEN EXISTS (SELECT 1 FROM jsonb_array_elements(m.issues) i
                                     WHERE i->>'severity' = 'error' AND i->>'code' <> 'dob_ambiguous') THEN 'error'
                       WHEN EXISTS (SELECT 1 FROM jsonb_array_elements(m.issues) i
                                     WHERE i->>'code' IN ('dob_ambiguous', 'possible_duplicate', 'duplicate_in_file',
                                                          'phone_shared', 'phone_name_mismatch')) THEN 'needs_review'
                       ELSE 'ready'
                     END)::public.import_row_status
      FROM merged m JOIN props p ON p.id = m.id
     WHERE r.id = m.id;

    UPDATE public.import_batches b
       SET status = 'analysed',
           rows_ready = (SELECT count(*) FROM public.import_rows r
                          WHERE r.school_id = v_school AND r.batch_id = p_batch_id AND r.status = 'ready'),
           rows_needs_review = (SELECT count(*) FROM public.import_rows r
                                 WHERE r.school_id = v_school AND r.batch_id = p_batch_id AND r.status = 'needs_review'),
           rows_error = (SELECT count(*) FROM public.import_rows r
                          WHERE r.school_id = v_school AND r.batch_id = p_batch_id AND r.status = 'error')
     WHERE b.school_id = v_school AND b.id = p_batch_id;

    RETURN QUERY
    SELECT b.rows_ready, b.rows_needs_review, b.rows_error
      FROM public.import_batches b WHERE b.school_id = v_school AND b.id = p_batch_id;
END
$$;
REVOKE EXECUTE ON FUNCTION app.analyse_import(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.analyse_import(uuid) TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- Part 3: apply (T076)
-- ---------------------------------------------------------------------------------------------

-- Applies the next `p_limit` pending rows of an `applying` batch in the caller's transaction and
-- returns the chunk's counts (all zero for a batch that is already completed). Idempotent and resumable: rows are claimed with FOR UPDATE SKIP LOCKED
-- and marked in the same transaction as the inserts, so re-running creates nothing twice and any
-- administrator can resume. The last chunk completes the batch and erases its payload.
--
-- A row is created when it is `ready` (and not decided `skip`) or `needs_review` with the decision
-- `create`; every other pending row is skipped. A row whose entered school ID was taken since the
-- analysis is `failed`. Creates students as `enrolled` from `enrolled_on` (blank is today) with the
-- reason `import`, new guardians with their number (when one was staged), links, the first status
-- row, a `distinct` pair per match for a possible duplicate created by decision, and the learner's own
-- guardian and `self` link for an adult learner. Audit events are written in the same statement; the
-- request id of the events is a fresh one per chunk.
--
-- Staged numbers are written only for a caller holding contact_visibility.
CREATE FUNCTION app.apply_import_chunk(p_batch_id uuid, p_limit integer DEFAULT 50)
    RETURNS TABLE (chunk_students integer, chunk_guardians integer, chunk_linked integer, chunk_links integer,
                   chunk_skipped integer, chunk_failed integer, rows_left integer)
    LANGUAGE plpgsql
    AS $$
DECLARE
    v_school uuid := (SELECT app.current_school_id());
    v_member uuid := (SELECT app.current_membership_id());
    v_account uuid := (SELECT app.current_account_id());
    v_request uuid := app.uuid_v7();
    v_now timestamptz := now();
    v_batch public.import_batches%ROWTYPE;
    v_today date;
    v_need integer;
    v_numbers text[] := ARRAY[]::text[];
    v_try text[];
    v_students integer := 0;
    v_guardians integer := 0;
    v_links integer := 0;
    v_skipped integer := 0;
    v_failed integer := 0;
    v_left integer := 0;
BEGIN
    IF v_school IS NULL OR v_member IS NULL OR p_limit IS NULL OR p_limit < 1 THEN
        RAISE EXCEPTION 'applying an import needs a signed-in member of the school' USING ERRCODE = '55000';
    END IF;
    SELECT * INTO v_batch FROM public.import_batches b
     WHERE b.school_id = v_school AND b.id = p_batch_id FOR UPDATE;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'no import batch %', p_batch_id USING ERRCODE = 'P0002';
    END IF;
    -- Repeating the last call of a finished batch changes nothing.
    IF v_batch.status = 'completed' THEN
        RETURN QUERY SELECT 0, 0, 0, 0, 0, 0, 0;
        RETURN;
    END IF;
    IF v_batch.status <> 'applying' THEN
        RAISE EXCEPTION 'import batch % is not being applied', p_batch_id USING ERRCODE = '55000';
    END IF;
    IF NOT ('contact_visibility' = ANY (coalesce((SELECT app.current_permissions()), ARRAY[]::text[])))
       AND EXISTS (SELECT 1 FROM public.import_rows r
                    WHERE r.school_id = v_school AND r.batch_id = p_batch_id AND r.outcome = 'pending'
                      AND EXISTS (SELECT 1 FROM unnest(r.guardian_phones) p WHERE p IS NOT NULL)) THEN
        RAISE EXCEPTION 'creating guardians with numbers needs contact_visibility' USING ERRCODE = '42501';
    END IF;
    SELECT (now() AT TIME ZONE s.timezone)::date INTO v_today FROM public.schools s WHERE s.id = v_school;

    -- 1. Claim the next rows. Skipped and failed rows are settled now; the rows to create keep
    --    `pending` and carry the marker `applied_at = v_now` and their new student id.
    WITH picked AS (
        SELECT r.id,
               ((r.status = 'ready' AND r.decision IS DISTINCT FROM 'skip')
                OR (r.status = 'needs_review' AND r.decision = 'create')) AS to_create,
               (NULLIF(r.input->'student'->>'school_number', '') IS NOT NULL
                AND EXISTS (SELECT 1 FROM public.students s
                             WHERE s.school_id = v_school
                               AND s.school_number = NULLIF(r.input->'student'->>'school_number', ''))) AS taken
          FROM public.import_rows r
         WHERE r.school_id = v_school AND r.batch_id = p_batch_id AND r.outcome = 'pending'
         ORDER BY r.row_no
         LIMIT p_limit
           FOR UPDATE SKIP LOCKED)
    UPDATE public.import_rows r
       SET outcome = (CASE WHEN NOT p.to_create THEN 'skipped' WHEN p.taken THEN 'failed' ELSE 'pending' END)::public.import_outcome,
           applied_at = v_now,
           student_id = CASE WHEN p.to_create AND NOT p.taken THEN gen_random_uuid() END
      FROM picked p
     WHERE r.id = p.id;

    -- 2. School IDs for the rows that entered none: the next generated ones, skipping any that a row of
    --    this batch still has to take.
    SELECT count(*) INTO v_need FROM public.import_rows r
     WHERE r.school_id = v_school AND r.batch_id = p_batch_id AND r.applied_at = v_now AND r.outcome = 'pending'
       AND NULLIF(r.input->'student'->>'school_number', '') IS NULL;
    WHILE cardinality(v_numbers) < v_need LOOP
        SELECT array_agg(g.n) INTO v_try
          FROM (SELECT app.next_school_number(v_school) AS n
                  FROM generate_series(1, v_need - cardinality(v_numbers))) g;
        v_numbers := v_numbers || coalesce((
            SELECT array_agg(t.n) FROM unnest(v_try) AS t(n)
             WHERE NOT EXISTS (SELECT 1 FROM public.import_rows r2
                                WHERE r2.school_id = v_school AND r2.batch_id = p_batch_id AND r2.outcome = 'pending'
                                  AND r2.input->'student'->>'school_number' = t.n)), ARRAY[]::text[]);
    END LOOP;

    -- 3. Create everything for the claimed rows in one statement.
    WITH
    base AS MATERIALIZED (
        SELECT r.*, row_number() OVER (PARTITION BY (NULLIF(r.input->'student'->>'school_number', '') IS NULL)
                                       ORDER BY r.row_no) AS rn
          FROM public.import_rows r
         WHERE r.school_id = v_school AND r.batch_id = p_batch_id AND r.applied_at = v_now AND r.outcome = 'pending'),
    cr AS MATERIALIZED (
        SELECT b.id AS row_id, b.row_no, b.student_id, b.input, b.student_name_key, b.guardian_name_keys AS gkeys,
               b.guardian_phones AS gphones, b.student_dob, b.issues, b.proposal, b.decision,
               gen_random_uuid() AS student_person_id,
               gen_random_uuid() AS status_id,
               CASE WHEN coalesce((b.input->'student'->>'adult_learner')::boolean, false) THEN gen_random_uuid() END AS own_guardian_id,
               CASE WHEN coalesce((b.input->'student'->>'adult_learner')::boolean, false) THEN gen_random_uuid() END AS own_link_id,
               coalesce(NULLIF(b.input->'student'->>'enrolled_on', '')::date, v_today) AS enrolled_on,
               coalesce(NULLIF(b.input->'student'->>'school_number', ''), v_numbers[b.rn::integer]) AS school_no
          FROM base b),
    sl AS MATERIALIZED (
        SELECT c.row_id, c.row_no, c.student_id, c.enrolled_on, (c.own_guardian_id IS NOT NULL) AS adult,
               g.ord::integer AS slot, g.elem,
               coalesce(c.gkeys[g.ord::integer], '') AS nk,
               NULLIF(c.gphones[g.ord::integer], '') AS phone,
               pp.p->>'action' AS action, (pp.p->>'guardian_id')::uuid AS target,
               (pp.p->>'row_no')::integer AS of_row, (pp.p->>'of_slot')::integer AS of_slot,
               gen_random_uuid() AS new_guardian_id, gen_random_uuid() AS new_person_id,
               gen_random_uuid() AS link_id, gen_random_uuid() AS number_id
          FROM cr c
          CROSS JOIN LATERAL jsonb_array_elements(coalesce(c.input->'guardians', '[]'::jsonb)) WITH ORDINALITY AS g(elem, ord)
          LEFT JOIN LATERAL (
                SELECT e AS p FROM jsonb_array_elements(coalesce(c.proposal->'guardians', '[]'::jsonb)) e
                 WHERE (e->>'slot')::integer = g.ord::integer LIMIT 1) pp ON true),
    -- Who each slot is: an existing guardian, the one another row of the file creates or links (in this
    -- chunk or an earlier one), or a new guardian (also when that other row was not created).
    res AS MATERIALIZED (
        SELECT s.*,
               CASE s.action
                 WHEN 'link_existing' THEN s.target
                 WHEN 'link_in_file' THEN coalesce(
                      (SELECT CASE a.action WHEN 'link_existing' THEN a.target ELSE a.new_guardian_id END
                         FROM sl a
                        WHERE a.row_no = s.of_row AND a.slot = s.of_slot
                          AND a.action IN ('create', 'create_shared_phone', 'link_existing')),
                      (SELECT (e->>'guardian_id')::uuid
                         FROM public.import_rows ar
                        CROSS JOIN LATERAL jsonb_array_elements(coalesce(ar.proposal->'guardians', '[]'::jsonb)) e
                        WHERE ar.school_id = v_school AND ar.batch_id = p_batch_id AND ar.row_no = s.of_row
                          AND (e->>'slot')::integer = s.of_slot AND e->>'guardian_id' IS NOT NULL
                          AND (ar.outcome = 'created' OR e->>'action' = 'link_existing')
                        LIMIT 1))
               END AS linked_to
          FROM sl s),
    rs AS MATERIALIZED (
        SELECT r.*, coalesce(r.linked_to, r.new_guardian_id) AS guardian_id, (r.linked_to IS NULL) AS is_new
          FROM res r),
    -- Emails: kept for the first new person that uses one, and only if no person of the school has it.
    em AS (
        SELECT x.row_id, x.slot, x.e
          FROM (SELECT r.row_id, r.slot, lower(btrim(r.elem->>'email')) AS e,
                       row_number() OVER (PARTITION BY lower(btrim(r.elem->>'email')) ORDER BY r.row_no, r.slot) AS n
                  FROM rs r
                 WHERE r.is_new AND NULLIF(lower(btrim(r.elem->>'email')), '') IS NOT NULL) x
         WHERE x.n = 1
           AND NOT EXISTS (SELECT 1 FROM public.persons p WHERE p.school_id = v_school AND p.email = x.e::citext)),
    ins_persons AS (
        INSERT INTO public.persons (id, school_id, name_ar, name_latin, name_search, email)
        SELECT c.student_person_id, v_school, NULLIF(btrim(c.input->'student'->>'name_ar'), ''),
               NULLIF(btrim(c.input->'student'->>'name_latin'), ''), c.student_name_key, NULL::citext
          FROM cr c
        UNION ALL
        SELECT r.new_person_id, v_school, NULLIF(btrim(r.elem->>'name_ar'), ''), NULLIF(btrim(r.elem->>'name_latin'), ''),
               r.nk, em.e::citext
          FROM rs r LEFT JOIN em ON em.row_id = r.row_id AND em.slot = r.slot
         WHERE r.is_new
        RETURNING id),
    ins_students AS (
        INSERT INTO public.students (id, school_id, person_id, school_number, sex, date_of_birth, adult_learner, status,
                                     status_since, created_by)
        SELECT c.student_id, v_school, c.student_person_id, c.school_no, (c.input->'student'->>'sex')::public.sex_kind,
               c.student_dob, coalesce((c.input->'student'->>'adult_learner')::boolean, false),
               'enrolled'::public.student_status, c.enrolled_on, v_member
          FROM cr c
        RETURNING id),
    ins_guardians AS (
        INSERT INTO public.guardians (id, school_id, person_id, contact_language, created_by)
        SELECT r.new_guardian_id, v_school, r.new_person_id, 'ar'::public.contact_language, v_member
          FROM rs r WHERE r.is_new
        UNION ALL
        SELECT c.own_guardian_id, v_school, c.student_person_id, 'ar'::public.contact_language, v_member
          FROM cr c WHERE c.own_guardian_id IS NOT NULL
        RETURNING id),
    ins_numbers AS (
        INSERT INTO public.contact_numbers (id, school_id, person_id, number_e164, starts_on, created_by)
        SELECT r.number_id, v_school, r.new_person_id, r.phone, r.enrolled_on, v_member
          FROM rs r WHERE r.is_new AND r.phone IS NOT NULL
        RETURNING id),
    -- One link per student and guardian: a guardian named twice in a row is linked once.
    ln AS (
        SELECT DISTINCT ON (r.student_id, r.guardian_id)
               r.link_id, r.guardian_id, r.student_id, r.enrolled_on,
               coalesce(NULLIF(r.elem->>'relationship', ''), 'other')::public.guardian_relationship AS relationship,
               (r.slot + CASE WHEN r.adult THEN 1 ELSE 0 END)::smallint AS priority,
               coalesce((r.elem->>'receives_attendance')::boolean, true) AS att,
               coalesce((r.elem->>'can_see_charges')::boolean, false) AS charges,
               coalesce((r.elem->>'is_payer')::boolean, false) AS payer
          FROM rs r
         ORDER BY r.student_id, r.guardian_id, r.slot),
    ins_links AS (
        INSERT INTO public.guardian_links (id, school_id, guardian_id, student_id, relationship, priority, receives_attendance,
                                           can_see_charges, is_payer, starts_on, reason, created_by)
        SELECT l.link_id, v_school, l.guardian_id, l.student_id, l.relationship, l.priority, l.att, l.charges, l.payer,
               l.enrolled_on, 'import', v_member
          FROM ln l
        UNION ALL
        SELECT c.own_link_id, v_school, c.own_guardian_id, c.student_id, 'self'::public.guardian_relationship, 1::smallint,
               true, true, true, c.enrolled_on, 'import', v_member
          FROM cr c WHERE c.own_guardian_id IS NOT NULL
        RETURNING id),
    ins_status AS (
        INSERT INTO public.student_status_changes (id, school_id, student_id, from_status, to_status, effective_on, reason, changed_by)
        SELECT c.status_id, v_school, c.student_id, NULL::public.student_status, 'enrolled'::public.student_status,
               c.enrolled_on, 'import', v_member
          FROM cr c
        RETURNING id),
    -- A possible duplicate created by decision: the office says the two are different people.
    pr AS (
        SELECT gen_random_uuid() AS id, c.student_id,
               least(c.student_id, (i->'related'->>'student_id')::uuid) AS a,
               greatest(c.student_id, (i->'related'->>'student_id')::uuid) AS b,
               coalesce(i->'related'->>'basis', 'name_dob') AS basis
          FROM cr c
          CROSS JOIN LATERAL jsonb_array_elements(c.issues) i
         WHERE c.decision = 'create' AND i->>'code' = 'possible_duplicate' AND i->'related'->>'student_id' IS NOT NULL),
    ins_pairs AS (
        INSERT INTO public.duplicate_candidates (id, school_id, student_a_id, student_b_id, basis, detected_via, status, reason, resolved_by)
        SELECT p.id, v_school, p.a, p.b, p.basis, 'import', 'distinct'::public.duplicate_status,
               'confirmed_distinct_at_import', v_member
          FROM pr p
        RETURNING id),
    ins_audit AS (
        INSERT INTO public.audit_events (school_id, actor_kind, actor_account_id, actor_membership_id, action, entity_type,
                                         entity_id, reason, changes, request_id)
        SELECT v_school, 'user'::public.actor_kind, v_account, v_member, e.action, e.entity_type, e.entity_id, e.reason,
               e.changes, v_request
          FROM (
                SELECT 'student.created' AS action, 'student' AS entity_type, c.student_id AS entity_id, NULL::text AS reason,
                       jsonb_build_object('school_number', jsonb_build_array(NULL::text, c.school_no),
                                          'status', jsonb_build_array(NULL::text, 'enrolled'),
                                          'adult_learner', jsonb_build_array(NULL::boolean, c.own_guardian_id IS NOT NULL),
                                          'import_batch_id', p_batch_id::text) AS changes
                  FROM cr c
                UNION ALL
                SELECT 'guardian.created', 'guardian', r.new_guardian_id, NULL::text,
                       jsonb_build_object('contact_language', jsonb_build_array(NULL::text, 'ar'),
                                          'student_id', jsonb_build_array(NULL::text, r.student_id::text),
                                          'has_email', jsonb_build_array(NULL::boolean, em.e IS NOT NULL),
                                          'import_batch_id', p_batch_id::text)
                  FROM rs r LEFT JOIN em ON em.row_id = r.row_id AND em.slot = r.slot WHERE r.is_new
                UNION ALL
                SELECT 'guardian.created', 'guardian', c.own_guardian_id, NULL::text,
                       jsonb_build_object('contact_language', jsonb_build_array(NULL::text, 'ar'),
                                          'student_id', jsonb_build_array(NULL::text, c.student_id::text),
                                          'self', jsonb_build_array(NULL::boolean, true),
                                          'import_batch_id', p_batch_id::text)
                  FROM cr c WHERE c.own_guardian_id IS NOT NULL
                UNION ALL
                SELECT 'guardian_link.created', 'guardian_link', l.link_id, NULL::text,
                       jsonb_build_object('student_id', jsonb_build_array(NULL::text, l.student_id::text),
                                          'guardian_id', jsonb_build_array(NULL::text, l.guardian_id::text),
                                          'relationship', jsonb_build_array(NULL::text, l.relationship::text),
                                          'priority', jsonb_build_array(NULL::int, l.priority),
                                          'starts_on', jsonb_build_array(NULL::text, l.enrolled_on::text),
                                          'import_batch_id', p_batch_id::text)
                  FROM ln l
                UNION ALL
                SELECT 'guardian_link.created', 'guardian_link', c.own_link_id, NULL::text,
                       jsonb_build_object('student_id', jsonb_build_array(NULL::text, c.student_id::text),
                                          'guardian_id', jsonb_build_array(NULL::text, c.own_guardian_id::text),
                                          'relationship', jsonb_build_array(NULL::text, 'self'),
                                          'priority', jsonb_build_array(NULL::int, 1),
                                          'starts_on', jsonb_build_array(NULL::text, c.enrolled_on::text),
                                          'import_batch_id', p_batch_id::text)
                  FROM cr c WHERE c.own_guardian_id IS NOT NULL
                UNION ALL
                SELECT 'contact_number.added', 'contact_number', r.number_id, NULL::text,
                       jsonb_build_object('number', jsonb_build_array(NULL::text, '…' || right(r.phone, 4)),
                                          'import_batch_id', p_batch_id::text)
                  FROM rs r WHERE r.is_new AND r.phone IS NOT NULL
                UNION ALL
                SELECT 'duplicate.resolved', 'duplicate_candidate', p.id, 'confirmed_distinct_at_import',
                       jsonb_build_object('status', jsonb_build_array(NULL::text, 'distinct'),
                                          'student_a_id', jsonb_build_array(NULL::text, p.a::text),
                                          'student_b_id', jsonb_build_array(NULL::text, p.b::text),
                                          'import_batch_id', p_batch_id::text)
                  FROM pr p
               ) e
        RETURNING id),
    -- The rows are done; the guardian each slot resolved to is written back, so a later chunk can link to it.
    done AS (
        UPDATE public.import_rows r
           SET outcome = 'created'::public.import_outcome,
               proposal = jsonb_set(r.proposal, '{guardians}', coalesce(g.arr, '[]'::jsonb))
          FROM cr c
          LEFT JOIN LATERAL (
                SELECT jsonb_agg(jsonb_build_object('slot', s.slot, 'action', s.action, 'guardian_id', s.guardian_id,
                                                    'new', s.is_new)
                                 || CASE WHEN s.of_row IS NOT NULL
                                         THEN jsonb_build_object('row_no', s.of_row, 'of_slot', s.of_slot) ELSE '{}'::jsonb END
                                 ORDER BY s.slot) AS arr
                  FROM rs s WHERE s.row_id = c.row_id) g ON true
         WHERE r.id = c.row_id
        RETURNING r.id)
    SELECT (SELECT count(*) FROM ins_students), (SELECT count(*) FROM ins_guardians), (SELECT count(*) FROM ins_links),
           (SELECT count(*) FROM ins_persons) + (SELECT count(*) FROM ins_numbers) + (SELECT count(*) FROM ins_status)
           + (SELECT count(*) FROM ins_pairs) + (SELECT count(*) FROM ins_audit) + (SELECT count(*) FROM done)
      INTO v_students, v_guardians, v_links, v_left;

    SELECT count(*) FILTER (WHERE r.outcome = 'skipped'), count(*) FILTER (WHERE r.outcome = 'failed')
      INTO v_skipped, v_failed
      FROM public.import_rows r
     WHERE r.school_id = v_school AND r.batch_id = p_batch_id AND r.applied_at = v_now;

    UPDATE public.import_batches b
       SET students_created = b.students_created + v_students,
           guardians_created = b.guardians_created + v_guardians,
           guardians_linked = b.guardians_linked + (v_links - v_guardians),
           links_created = b.links_created + v_links,
           rows_skipped = b.rows_skipped + v_skipped,
           rows_failed = b.rows_failed + v_failed
     WHERE b.school_id = v_school AND b.id = p_batch_id;

    SELECT count(*) INTO v_left FROM public.import_rows r
     WHERE r.school_id = v_school AND r.batch_id = p_batch_id AND r.outcome = 'pending';

    -- 4. The last chunk completes the batch and erases the payload in the same transaction.
    IF v_left = 0 THEN
        UPDATE public.import_batches b
           SET status = 'completed', completed_at = now(), payload_purged_at = now()
         WHERE b.school_id = v_school AND b.id = p_batch_id;
        UPDATE public.import_rows r
           SET input = NULL, student_name_key = NULL, guardian_name_keys = ARRAY[]::text[],
               student_dob = NULL, guardian_phones = ARRAY[]::text[]
         WHERE r.school_id = v_school AND r.batch_id = p_batch_id;
        INSERT INTO public.audit_events (school_id, actor_kind, actor_account_id, actor_membership_id, action, entity_type,
                                         entity_id, reason, changes, request_id)
        SELECT v_school, 'user'::public.actor_kind, v_account, v_member, 'import.completed', 'import_batch', b.id, NULL,
               jsonb_build_object('students_created', jsonb_build_array(NULL::int, b.students_created),
                                  'guardians_created', jsonb_build_array(NULL::int, b.guardians_created),
                                  'guardians_linked', jsonb_build_array(NULL::int, b.guardians_linked),
                                  'links_created', jsonb_build_array(NULL::int, b.links_created),
                                  'rows_skipped', jsonb_build_array(NULL::int, b.rows_skipped),
                                  'rows_failed', jsonb_build_array(NULL::int, b.rows_failed)),
               v_request
          FROM public.import_batches b WHERE b.school_id = v_school AND b.id = p_batch_id;
    END IF;

    RETURN QUERY SELECT v_students, v_guardians, v_links - v_guardians, v_links, v_skipped, v_failed, v_left;
END
$$;
REVOKE EXECUTE ON FUNCTION app.apply_import_chunk(uuid, integer) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.apply_import_chunk(uuid, integer) TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- Part 4: the daily purge (T076; research R10)
-- ---------------------------------------------------------------------------------------------

-- For the school of the system job (entered through app.begin_job): cancels the batches left
-- unconfirmed for 7 days and erases the payload and the derived keys of every ended batch that
-- still has any. At most 50 batches per call. Returns how many batches it handled.
--
-- SECURITY DEFINER because a system job holds no membership and the erasure must not depend on the
-- caller's column grants; it refuses any caller that is not a system job of a school.
CREATE FUNCTION app.purge_stale_imports() RETURNS integer
    LANGUAGE plpgsql
    SECURITY DEFINER
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_school uuid := (SELECT app.current_school_id());
    v_ids uuid[];
    v_cancelled uuid[];
BEGIN
    IF v_school IS NULL OR (SELECT app.current_actor_kind()) IS DISTINCT FROM 'system' THEN
        RAISE EXCEPTION 'purge_stale_imports runs only inside a system job (app.begin_job)' USING ERRCODE = '42501';
    END IF;

    SELECT coalesce(array_agg(x.id), ARRAY[]::uuid[]) INTO v_ids
      FROM (SELECT b.id FROM public.import_batches b
             WHERE b.school_id = v_school
               AND ((b.status IN ('uploading', 'analysed') AND b.created_at < now() - interval '7 days')
                    OR (b.status IN ('completed', 'cancelled')
                        AND (b.payload_purged_at IS NULL
                             OR EXISTS (SELECT 1 FROM public.import_rows r
                                         WHERE r.school_id = b.school_id AND r.batch_id = b.id
                                           AND (r.input IS NOT NULL OR r.student_name_key IS NOT NULL
                                                OR r.student_dob IS NOT NULL
                                                OR cardinality(r.guardian_name_keys) > 0
                                                OR cardinality(r.guardian_phones) > 0)))))
             ORDER BY b.created_at
             LIMIT 50) x;

    IF cardinality(v_ids) = 0 THEN
        RETURN 0;
    END IF;

    WITH c AS (
        UPDATE public.import_batches b SET status = 'cancelled'
         WHERE b.school_id = v_school AND b.id = ANY (v_ids) AND b.status IN ('uploading', 'analysed')
        RETURNING b.id)
    SELECT coalesce(array_agg(c.id), ARRAY[]::uuid[]) INTO v_cancelled FROM c;

    UPDATE public.import_rows r
       SET input = NULL, student_name_key = NULL, guardian_name_keys = ARRAY[]::text[],
           student_dob = NULL, guardian_phones = ARRAY[]::text[]
     WHERE r.school_id = v_school AND r.batch_id = ANY (v_ids);

    UPDATE public.import_batches b SET payload_purged_at = coalesce(b.payload_purged_at, now())
     WHERE b.school_id = v_school AND b.id = ANY (v_ids);

    INSERT INTO public.audit_events (school_id, actor_kind, actor_account_id, actor_membership_id, action, entity_type,
                                     entity_id, reason, changes, request_id)
    SELECT v_school, 'system'::public.actor_kind, NULL, NULL, 'import.cancelled', 'import_batch', b.id, 'stale_after_7_days',
           jsonb_build_object('status', jsonb_build_array('uploading', 'cancelled'),
                              'rows_expected', jsonb_build_array(NULL::int, b.rows_expected)),
           app.uuid_v7()
      FROM public.import_batches b
     WHERE b.school_id = v_school AND b.id = ANY (v_cancelled);

    RETURN cardinality(v_ids);
END
$$;
REVOKE EXECUTE ON FUNCTION app.purge_stale_imports() FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.purge_stale_imports() TO manbitna_app;
