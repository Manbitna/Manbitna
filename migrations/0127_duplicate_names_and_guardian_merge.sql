-- 0127: names compared spelling by spelling, and duplicate guardians merged by relinking (feature 002
-- FR-026, FR-027; research R7; data-model.md Guardian). Forward-only.
--
--   guardians.merged_into   the guardian of the same school a duplicate was merged into. Nothing is
--                           deleted or rewritten: the duplicate keeps its ended links, charges and
--                           history, and is only no longer offered.
--   app.analyse_import      as in 0025, with two changes: the Arabic names and the Latin spellings are
--                           compared apart (a pupil entered without the optional Latin name was not
--                           recognised), and a merged guardian no longer holds a number.

ALTER TABLE guardians
    ADD COLUMN merged_into uuid,
    ADD CONSTRAINT guardians_merged_into_same_school FOREIGN KEY (school_id, merged_into) REFERENCES guardians (school_id, id),
    ADD CONSTRAINT guardians_not_merged_into_itself CHECK (merged_into <> id);
CREATE INDEX guardians_merged_into ON guardians (school_id, merged_into) WHERE merged_into IS NOT NULL;
GRANT UPDATE (merged_into) ON guardians TO manbitna_app;

CREATE OR REPLACE FUNCTION app.analyse_import(p_batch_id uuid)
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
               btrim(left(r.student_name_key, length(r.student_name_key) - length(l.latin))) AS s_ar, l.latin AS s_latin,
               r.guardian_name_keys AS gkeys, r.guardian_phones AS gphones, r.issues
          FROM public.import_rows r
          CROSS JOIN LATERAL (SELECT lower(btrim(coalesce(r.input->'student'->>'name_latin', ''))) AS latin) l
         WHERE r.school_id = v_school AND r.batch_id = p_batch_id AND r.input IS NOT NULL),
    -- The issues written at upload, without those this function computes.
    kept AS (
        SELECT r.id, coalesce(jsonb_agg(i.issue) FILTER (WHERE i.issue IS NOT NULL), '[]'::jsonb) AS issues
          FROM rows_ r
          LEFT JOIN LATERAL jsonb_array_elements(r.issues) AS i(issue)
                 ON i.issue->>'code' <> ALL (ARRAY['possible_duplicate', 'duplicate_in_file', 'phone_shared',
                        'phone_name_mismatch', 'school_number_taken', 'school_number_in_file', 'email_in_use'])
         GROUP BY r.id),
    -- A student of the school with the same date of birth and the same or a similar name (R7). The
    -- Arabic names and the Latin spellings are compared apart: a missing one lowers nothing (FR-027).
    s_dup AS (
        SELECT r.id, m.student_id, m.ord,
               jsonb_build_object('code', 'possible_duplicate', 'severity', 'warning',
                                  'related', jsonb_build_object('student_id', m.student_id, 'basis', m.basis)) AS issue
          FROM rows_ r
          CROSS JOIN LATERAL (
                SELECT s.id AS student_id,
                       CASE WHEN x.exact THEN 'name_dob' ELSE 'similar_name_dob' END AS basis,
                       row_number() OVER (ORDER BY x.exact DESC, s.school_number, s.id) AS ord
                  FROM public.students s
                  JOIN public.persons p ON p.school_id = s.school_id AND p.id = s.person_id
                  CROSS JOIN LATERAL (
                        SELECT btrim(left(p.name_search, length(p.name_search) - length(lower(coalesce(p.name_latin, ''))))) AS ar,
                               lower(btrim(coalesce(p.name_latin, ''))) AS latin) k
                  CROSS JOIN LATERAL (
                        SELECT (k.ar <> '' AND k.ar = r.s_ar) OR (k.latin <> '' AND k.latin = r.s_latin) AS exact) x
                 WHERE s.school_id = v_school AND r.dob IS NOT NULL AND r.skey <> ''
                   AND s.date_of_birth = r.dob
                   AND (x.exact OR public.similarity(k.ar, r.s_ar) >= 0.6 OR public.similarity(k.latin, r.s_latin) >= 0.6
                        OR public.similarity(p.name_search, r.skey) >= 0.6)
                 ORDER BY x.exact DESC, s.school_number, s.id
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
                   AND ((a.s_ar <> '' AND a.s_ar = o.s_ar) OR (a.s_latin <> '' AND a.s_latin = o.s_latin)
                        OR public.similarity(a.s_ar, o.s_ar) >= 0.6 OR public.similarity(a.s_latin, o.s_latin) >= 0.6
                        OR public.similarity(a.skey, o.skey) >= 0.6)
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
                 WHERE n.school_id = v_school AND n.ends_on IS NULL AND n.number_e164 = s.phone
                   AND gu.merged_into IS NULL) h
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
