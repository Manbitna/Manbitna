-- Feature 006, receipts milestone (FR-008, FR-009, FR-011): one numbered, immutable receipt per payment.
-- specs/006-family-tuition/data-model.md "Receipts milestone", research R14 to R19.
--
-- A receipt is issued by app.tuition_record_payment in the payment's transaction. Its number is the
-- school's next integer under an advisory lock, so a rolled-back payment leaves no gap (SC-004). The
-- receipt freezes what can change later (the school's identity, the payer's and pupils' names, the
-- group of the billed period). Amounts, dates and charge descriptions stay in the insert-only ledger
-- rows. Receipt rows are insert-only: no UPDATE and no DELETE grant.

CREATE TYPE receipt_print_kind AS ENUM ('original', 'copy');

-- ---------------------------------------------------------------------------------------------
-- Legal identifiers printed on the receipt (research R19): at most five {label, value} pairs.
CREATE FUNCTION app.valid_legal_identifiers(p jsonb) RETURNS boolean
    LANGUAGE sql IMMUTABLE
    SET search_path = pg_catalog, pg_temp
    AS $$
    SELECT CASE
        WHEN jsonb_typeof(p) <> 'array' THEN false
        WHEN jsonb_array_length(p) > 5 THEN false
        ELSE NOT EXISTS (
            SELECT FROM jsonb_array_elements(p) e
             WHERE jsonb_typeof(e) <> 'object'
                OR char_length(btrim(coalesce(e->>'label', ''))) NOT BETWEEN 1 AND 40
                OR char_length(btrim(coalesce(e->>'value', ''))) NOT BETWEEN 1 AND 60)
    END
$$;
REVOKE EXECUTE ON FUNCTION app.valid_legal_identifiers(jsonb) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.valid_legal_identifiers(jsonb) TO manbitna_app;

ALTER TABLE tuition_settings
    ADD COLUMN legal_identifiers jsonb NOT NULL DEFAULT '[]'::jsonb
        CONSTRAINT tuition_settings_legal_identifiers CHECK (app.valid_legal_identifiers(legal_identifiers));
GRANT UPDATE (legal_identifiers) ON tuition_settings TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- receipts (data-model.md receipts).
CREATE TABLE receipts (
    id             uuid PRIMARY KEY,
    school_id      uuid NOT NULL REFERENCES schools (id),
    payment_id     uuid NOT NULL,
    number         bigint NOT NULL CONSTRAINT receipts_number CHECK (number >= 1),
    payer_name     text NOT NULL,
    credit_amount  bigint NOT NULL CONSTRAINT receipts_credit CHECK (credit_amount >= 0),
    identity       jsonb NOT NULL,
    backfilled     boolean NOT NULL DEFAULT false,
    issued_by      uuid NOT NULL,
    issued_at      timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    UNIQUE (payment_id),
    UNIQUE (school_id, number),
    FOREIGN KEY (school_id, payment_id) REFERENCES payments (school_id, id),
    FOREIGN KEY (school_id, issued_by) REFERENCES memberships (school_id, id)
);

CREATE TABLE receipt_lines (
    id             uuid PRIMARY KEY,
    school_id      uuid NOT NULL REFERENCES schools (id),
    receipt_id     uuid NOT NULL,
    seq            smallint NOT NULL CONSTRAINT receipt_lines_seq CHECK (seq >= 1),
    allocation_id  uuid NOT NULL UNIQUE,
    student_name   text NOT NULL,
    group_name     text,
    UNIQUE (school_id, id),
    UNIQUE (receipt_id, seq),
    FOREIGN KEY (school_id, receipt_id) REFERENCES receipts (school_id, id),
    FOREIGN KEY (school_id, allocation_id) REFERENCES payment_allocations (school_id, id)
);

CREATE TABLE receipt_prints (
    id          uuid PRIMARY KEY,
    school_id   uuid NOT NULL REFERENCES schools (id),
    receipt_id  uuid NOT NULL,
    kind        receipt_print_kind NOT NULL,
    printed_by  uuid NOT NULL,
    printed_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id),
    FOREIGN KEY (school_id, receipt_id) REFERENCES receipts (school_id, id),
    FOREIGN KEY (school_id, printed_by) REFERENCES memberships (school_id, id)
);
-- At most one original per receipt: a race on the first print makes the loser a copy (research R17).
CREATE UNIQUE INDEX receipt_prints_original ON receipt_prints (receipt_id) WHERE kind = 'original';

SELECT app.enable_tenant_rls('receipts');
SELECT app.enable_tenant_rls('receipt_lines');
SELECT app.enable_tenant_rls('receipt_prints');
GRANT SELECT, INSERT ON receipts, receipt_lines, receipt_prints TO manbitna_app;

DO $$
DECLARE
    v_finance constant text :=
        '((SELECT app.current_actor_role()) IN (''director'', ''administrator'', ''finance_officer'') '
        'AND ''tuition'' = ANY (coalesce((SELECT app.current_permissions()), ARRAY[]::text[])))';
BEGIN
    -- Writes: finance only.
    EXECUTE format('CREATE POLICY tuition_write ON receipts AS RESTRICTIVE FOR INSERT TO manbitna_app WITH CHECK (%s)', v_finance);
    EXECUTE format('CREATE POLICY tuition_write ON receipt_lines AS RESTRICTIVE FOR INSERT TO manbitna_app WITH CHECK (%s)', v_finance);
    EXECUTE format('CREATE POLICY tuition_write ON receipt_prints AS RESTRICTIVE FOR INSERT TO manbitna_app WITH CHECK (%s)', v_finance);
    -- A receipt is readable by whoever reads its payment (finance, or the payer and nobody else: a
    -- guardian who may only see one child's charges reads no receipt, research R19). The payments
    -- policy applies inside the subquery.
    CREATE POLICY tuition_read ON receipts AS RESTRICTIVE FOR SELECT TO manbitna_app
        USING (EXISTS (SELECT FROM public.payments p WHERE p.id = receipts.payment_id));
    CREATE POLICY tuition_read ON receipt_lines AS RESTRICTIVE FOR SELECT TO manbitna_app
        USING (EXISTS (SELECT FROM public.receipts r WHERE r.id = receipt_lines.receipt_id));
    -- Prints are finance's record.
    EXECUTE format('CREATE POLICY tuition_read ON receipt_prints AS RESTRICTIVE FOR SELECT TO manbitna_app USING (%s)', v_finance);
END
$$;

-- ---------------------------------------------------------------------------------------------
-- What a receipt freezes (research R15). Plain reads, shared by the issue function and the backfill.
CREATE FUNCTION app.tuition_receipt_identity(p_school uuid) RETURNS jsonb
    LANGUAGE sql STABLE
    SET search_path = pg_catalog, public, pg_temp
    AS $$
    SELECT jsonb_build_object(
               'name_ar', s.name_ar, 'name_latin', s.name_latin,
               'address', s.contact_address, 'phone', s.contact_phone, 'email', s.contact_email,
               'logo_object_key', s.logo_object_key,
               'digit_system', s.digit_system::text, 'month_names', s.month_names::text,
               'currency', s.currency, 'currency_minor_units', s.currency_minor_units,
               'language', s.default_language,
               'legal_identifiers', coalesce(t.legal_identifiers, '[]'::jsonb))
      FROM public.schools s
      LEFT JOIN public.tuition_settings t ON t.school_id = s.id
     WHERE s.id = p_school
$$;
REVOKE EXECUTE ON FUNCTION app.tuition_receipt_identity(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.tuition_receipt_identity(uuid) TO manbitna_app;

-- The group of the pupil for the billed period (a charge without a month: on the given day); NULL when
-- unknown, and the document leaves the field out.
CREATE FUNCTION app.tuition_receipt_group(p_charge uuid, p_on date) RETURNS text
    LANGUAGE sql STABLE
    SET search_path = pg_catalog, public, pg_temp
    AS $$
    SELECT g.label
      FROM public.charges c
      JOIN public.group_enrolments e ON e.school_id = c.school_id AND e.student_id = c.student_id
      JOIN public.groups g ON g.school_id = e.school_id AND g.id = e.group_id
     WHERE c.id = p_charge
       AND CASE WHEN c.period_month IS NOT NULL
                THEN e.starts_on < (c.period_month + interval '1 month')::date
                     AND (e.ends_on IS NULL OR e.ends_on > c.period_month)
                ELSE e.starts_on <= p_on AND (e.ends_on IS NULL OR p_on < e.ends_on)
           END
     ORDER BY e.starts_on, e.id
     LIMIT 1
$$;
REVOKE EXECUTE ON FUNCTION app.tuition_receipt_group(uuid, date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.tuition_receipt_group(uuid, date) TO manbitna_app;

-- Issues the receipt of a payment (research R14). Called by app.tuition_record_payment, after its
-- allocations. The number is max + 1 under the school's lock. Returns the receipt id.
CREATE FUNCTION app.tuition_issue_receipt(p_payment uuid) RETURNS uuid
    LANGUAGE plpgsql
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_p public.payments;
    v_id uuid := app.uuid_v7();
    v_number bigint;
    v_payer_name text;
    v_allocated bigint;
BEGIN
    PERFORM app.tuition_require_finance();
    SELECT * INTO v_p FROM public.payments p WHERE p.id = p_payment;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'not_found' USING ERRCODE = 'P0002';
    END IF;
    IF v_p.kind <> 'payment' THEN
        RAISE EXCEPTION 'validation_failed' USING ERRCODE = '22023';
    END IF;
    PERFORM pg_advisory_xact_lock(hashtextextended('receipt:' || app.current_school_id()::text, 0));
    SELECT coalesce(max(r.number), 0) + 1 INTO v_number FROM public.receipts r;
    SELECT coalesce(p.name_ar, p.name_latin, '') INTO v_payer_name
      FROM public.guardians g JOIN public.persons p ON p.school_id = g.school_id AND p.id = g.person_id
     WHERE g.id = v_p.payer_guardian_id;
    SELECT coalesce(sum(a.amount), 0) INTO v_allocated
      FROM public.payment_allocations a WHERE a.payment_id = v_p.id AND a.amount > 0;
    INSERT INTO public.receipts (id, school_id, payment_id, number, payer_name, credit_amount, identity, issued_by)
    VALUES (v_id, app.current_school_id(), v_p.id, v_number, coalesce(v_payer_name, ''), v_p.amount - v_allocated,
            app.tuition_receipt_identity(app.current_school_id()), app.current_membership_id());
    INSERT INTO public.receipt_lines (id, school_id, receipt_id, seq, allocation_id, student_name, group_name)
    SELECT app.uuid_v7(), app.current_school_id(), v_id, (row_number() OVER (ORDER BY a.id))::smallint, a.id,
           coalesce(sp.name_ar, sp.name_latin, ''), app.tuition_receipt_group(a.charge_id, v_p.received_on)
      FROM public.payment_allocations a
      JOIN public.charges c ON c.id = a.charge_id
      JOIN public.students s ON s.id = c.student_id
      JOIN public.persons sp ON sp.school_id = s.school_id AND sp.id = s.person_id
     WHERE a.payment_id = v_p.id AND a.amount > 0
     ORDER BY a.id;
    RETURN v_id;
END
$$;
REVOKE EXECUTE ON FUNCTION app.tuition_issue_receipt(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.tuition_issue_receipt(uuid) TO manbitna_app;

-- A payment now comes with its receipt (FR-008). Same body as 0065 plus the call at the end.
CREATE OR REPLACE FUNCTION app.tuition_record_payment(p jsonb) RETURNS uuid
    LANGUAGE plpgsql
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_id uuid := app.uuid_v7();
    v_payer uuid := (p->>'payerId')::uuid;
    v_amount bigint := (p->>'amount')::bigint;
    v_replaces uuid := (p->>'replacesId')::uuid;
BEGIN
    PERFORM app.tuition_require_finance();
    IF v_amount IS NULL OR v_amount <= 0 THEN
        RAISE EXCEPTION 'amount_invalid' USING ERRCODE = '22023';
    END IF;
    IF NOT EXISTS (SELECT FROM public.guardians g WHERE g.id = v_payer) THEN
        RAISE EXCEPTION 'not_found' USING ERRCODE = 'P0002';
    END IF;
    PERFORM app.tuition_lock_payer(v_payer);
    -- A replacement corrects a reversed payment of the same payer, once (US3).
    IF v_replaces IS NOT NULL AND NOT EXISTS (
            SELECT FROM public.payments o
             WHERE o.id = v_replaces AND o.kind = 'payment' AND o.payer_guardian_id = v_payer
               AND EXISTS (SELECT FROM public.payments r WHERE r.reverses_id = o.id)
               AND NOT EXISTS (SELECT FROM public.payments x WHERE x.replaces_id = o.id)) THEN
        RAISE EXCEPTION 'validation_failed' USING ERRCODE = '22023';
    END IF;
    INSERT INTO public.payments (id, school_id, payer_guardian_id, kind, received_on, method, reference, amount,
                                 replaces_id, created_by)
    VALUES (v_id, app.current_school_id(), v_payer, 'payment', (p->>'receivedOn')::date,
            (p->>'method')::public.payment_method, nullif(btrim(p->>'reference'), ''), v_amount, v_replaces,
            app.current_membership_id());
    PERFORM app.tuition_allocate(v_id, p->'allocations');
    PERFORM app.tuition_issue_receipt(v_id);
    RETURN v_id;
END
$$;

-- Records a print (research R17): the first print of a receipt that was issued with its payment is the
-- original, every other is a copy. A receipt backfilled by this migration is always a copy: the paper
-- handed over earlier carried no number. Returns 'original' or 'copy'.
CREATE FUNCTION app.tuition_print_receipt(p_receipt uuid) RETURNS text
    LANGUAGE plpgsql
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_r public.receipts;
    v_kind text := 'copy';
BEGIN
    PERFORM app.tuition_require_finance();
    SELECT * INTO v_r FROM public.receipts r WHERE r.id = p_receipt;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'not_found' USING ERRCODE = 'P0002';
    END IF;
    IF NOT v_r.backfilled THEN
        INSERT INTO public.receipt_prints (id, school_id, receipt_id, kind, printed_by)
        VALUES (app.uuid_v7(), app.current_school_id(), v_r.id, 'original', app.current_membership_id())
        ON CONFLICT (receipt_id) WHERE kind = 'original' DO NOTHING;
        IF FOUND THEN
            RETURN 'original';
        END IF;
    END IF;
    INSERT INTO public.receipt_prints (id, school_id, receipt_id, kind, printed_by)
    VALUES (app.uuid_v7(), app.current_school_id(), v_r.id, v_kind::public.receipt_print_kind, app.current_membership_id());
    RETURN v_kind;
END
$$;
REVOKE EXECUTE ON FUNCTION app.tuition_print_receipt(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.tuition_print_receipt(uuid) TO manbitna_app;

-- The document behind the page, the PDF and the API: one row per line, or one row with NULL line
-- columns when the whole amount is credit. Row-level security decides who gets rows (research R19).
CREATE FUNCTION app.tuition_receipt(p_receipt uuid)
    RETURNS TABLE (receipt_id uuid, payment_id uuid, number bigint, payer_name text, credit_amount bigint,
                   backfilled boolean, identity jsonb, issued_at timestamptz, received_on date, method text,
                   reference text, amount bigint, reversed_on date, replacement_number bigint,
                   seq smallint, student_name text, group_name text, description text, charge_kind text,
                   period_month date, line_amount bigint)
    LANGUAGE sql STABLE
    SET search_path = pg_catalog, public, pg_temp
    AS $$
    SELECT r.id, r.payment_id, r.number, r.payer_name, r.credit_amount, r.backfilled, r.identity, r.issued_at,
           p.received_on, p.method::text, p.reference, p.amount,
           rev.received_on,
           (SELECT x.number FROM public.payments rp JOIN public.receipts x ON x.payment_id = rp.id WHERE rp.replaces_id = p.id),
           l.seq, l.student_name, l.group_name, c.description, c.kind::text, c.period_month, a.amount
      FROM public.receipts r
      JOIN public.payments p ON p.id = r.payment_id
      LEFT JOIN public.payments rev ON rev.reverses_id = p.id
      LEFT JOIN public.receipt_lines l ON l.receipt_id = r.id
      LEFT JOIN public.payment_allocations a ON a.id = l.allocation_id
      LEFT JOIN public.charges c ON c.id = a.charge_id
     WHERE r.id = p_receipt
     ORDER BY l.seq
$$;
REVOKE EXECUTE ON FUNCTION app.tuition_receipt(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.tuition_receipt(uuid) TO manbitna_app;

-- The payer's receipts, newest first, for the statement and the payer account.
CREATE FUNCTION app.tuition_receipts_for_payer(p_payer uuid)
    RETURNS TABLE (receipt_id uuid, payment_id uuid, number bigint, received_on date, amount bigint,
                   reversed boolean, replacement_number bigint)
    LANGUAGE sql STABLE
    SET search_path = pg_catalog, public, pg_temp
    AS $$
    SELECT r.id, p.id, r.number, p.received_on, p.amount,
           EXISTS (SELECT FROM public.payments rev WHERE rev.reverses_id = p.id),
           (SELECT x.number FROM public.payments rp JOIN public.receipts x ON x.payment_id = rp.id WHERE rp.replaces_id = p.id)
      FROM public.receipts r
      JOIN public.payments p ON p.id = r.payment_id
     WHERE p.payer_guardian_id = p_payer
     ORDER BY r.number DESC
$$;
REVOKE EXECUTE ON FUNCTION app.tuition_receipts_for_payer(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.tuition_receipts_for_payer(uuid) TO manbitna_app;

-- ---------------------------------------------------------------------------------------------
-- Backfill: payments recorded before this migration get a receipt, numbered per school in the order
-- they were recorded (research R14). The school details are those of today, and these receipts are
-- always copies (`backfilled`). Runs as the owner, so the helpers take the school explicitly.
INSERT INTO receipts (id, school_id, payment_id, number, payer_name, credit_amount, identity, backfilled, issued_by, issued_at)
SELECT app.uuid_v7(), p.school_id, p.id,
       row_number() OVER (PARTITION BY p.school_id ORDER BY p.created_at, p.id),
       coalesce(gp.name_ar, gp.name_latin, ''),
       p.amount - coalesce((SELECT sum(a.amount) FROM payment_allocations a WHERE a.payment_id = p.id AND a.amount > 0), 0),
       app.tuition_receipt_identity(p.school_id), true, p.created_by, p.created_at
  FROM payments p
  JOIN guardians g ON g.school_id = p.school_id AND g.id = p.payer_guardian_id
  JOIN persons gp ON gp.school_id = g.school_id AND gp.id = g.person_id
 WHERE p.kind = 'payment'
 ORDER BY p.created_at, p.id;

INSERT INTO receipt_lines (id, school_id, receipt_id, seq, allocation_id, student_name, group_name)
SELECT app.uuid_v7(), r.school_id, r.id, (row_number() OVER (PARTITION BY r.id ORDER BY a.id))::smallint, a.id,
       coalesce(sp.name_ar, sp.name_latin, ''), app.tuition_receipt_group(a.charge_id, p.received_on)
  FROM receipts r
  JOIN payments p ON p.id = r.payment_id
  JOIN payment_allocations a ON a.payment_id = p.id AND a.amount > 0
  JOIN charges c ON c.id = a.charge_id
  JOIN students s ON s.id = c.student_id
  JOIN persons sp ON sp.school_id = s.school_id AND sp.id = s.person_id
 WHERE r.backfilled;
