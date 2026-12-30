-- 0124: one payment per request (006 FR-018; issue 166). The caller may send the payment's id. Under
-- the payer lock, the same request again returns the payment already recorded and writes nothing.
-- Same body as 0072 plus the `id` branch. Insert-only as before: no payment is updated or deleted.
CREATE OR REPLACE FUNCTION app.tuition_record_payment(p jsonb) RETURNS uuid
    LANGUAGE plpgsql
    SET search_path = pg_catalog, public, pg_temp
    AS $$
DECLARE
    v_id uuid := coalesce((p->>'id')::uuid, app.uuid_v7());
    v_payer uuid := (p->>'payerId')::uuid;
    v_amount bigint := (p->>'amount')::bigint;
    v_replaces uuid := (p->>'replacesId')::uuid;
    v_reference text := nullif(btrim(p->>'reference'), '');
    v_old public.payments;
BEGIN
    PERFORM app.tuition_require_finance();
    IF v_amount IS NULL OR v_amount <= 0 THEN
        RAISE EXCEPTION 'amount_invalid' USING ERRCODE = '22023';
    END IF;
    IF NOT EXISTS (SELECT FROM public.guardians g WHERE g.id = v_payer) THEN
        RAISE EXCEPTION 'not_found' USING ERRCODE = 'P0002';
    END IF;
    PERFORM app.tuition_lock_payer(v_payer);
    SELECT * INTO v_old FROM public.payments o WHERE o.id = v_id;
    IF FOUND THEN
        -- The allocations made with the payment carry its created_at; later ones do not.
        IF v_old.kind = 'payment' AND v_old.payer_guardian_id = v_payer AND v_old.amount = v_amount
           AND v_old.received_on = (p->>'receivedOn')::date AND v_old.method::text = p->>'method'
           AND v_old.reference IS NOT DISTINCT FROM v_reference AND v_old.replaces_id IS NOT DISTINCT FROM v_replaces
           AND (SELECT coalesce(jsonb_agg(jsonb_build_array(a.charge_id, a.amount) ORDER BY a.charge_id, a.amount), '[]')
                  FROM public.payment_allocations a
                 WHERE a.payment_id = v_id AND a.amount > 0 AND a.created_at = v_old.created_at)
             = (SELECT coalesce(jsonb_agg(jsonb_build_array((e->>'chargeId')::uuid, (e->>'amount')::bigint)
                                          ORDER BY (e->>'chargeId')::uuid, (e->>'amount')::bigint), '[]')
                  FROM jsonb_array_elements(coalesce(p->'allocations', '[]'::jsonb)) e) THEN
            RETURN v_id;
        END IF;
        RAISE EXCEPTION 'validation_failed' USING ERRCODE = '22023';
    END IF;
    -- A replacement corrects a reversed payment of the same payer, once (US3).
    IF v_replaces IS NOT NULL AND NOT EXISTS (
            SELECT FROM public.payments o
             WHERE o.id = v_replaces AND o.kind = 'payment' AND o.payer_guardian_id = v_payer
               AND EXISTS (SELECT FROM public.payments r WHERE r.reverses_id = o.id)
               AND NOT EXISTS (SELECT FROM public.payments x WHERE x.replaces_id = o.id)) THEN
        RAISE EXCEPTION 'validation_failed' USING ERRCODE = '22023';
    END IF;
    BEGIN
        INSERT INTO public.payments (id, school_id, payer_guardian_id, kind, received_on, method, reference, amount,
                                     replaces_id, created_by)
        VALUES (v_id, app.current_school_id(), v_payer, 'payment', (p->>'receivedOn')::date,
                (p->>'method')::public.payment_method, v_reference, v_amount, v_replaces,
                app.current_membership_id());
    EXCEPTION WHEN unique_violation THEN
        -- The id is held by a payment this caller cannot see, or by another payer's in the same instant.
        RAISE EXCEPTION 'validation_failed' USING ERRCODE = '22023';
    END;
    PERFORM app.tuition_allocate(v_id, p->'allocations');
    PERFORM app.tuition_issue_receipt(v_id);
    RETURN v_id;
END
$$;
