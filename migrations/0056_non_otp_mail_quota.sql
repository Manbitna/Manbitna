-- FR-026: one UTC-day budget for invitations and fallback email, with no school identifiers.
CREATE TABLE mail_quota_reservations (
    day date NOT NULL,
    kind text NOT NULL CHECK (kind IN ('invitation', 'inbox')),
    id uuid NOT NULL,
    accepted boolean NOT NULL DEFAULT false,
    PRIMARY KEY (day, kind, id)
);
ALTER TABLE mail_quota_reservations ENABLE ROW LEVEL SECURITY;

CREATE FUNCTION app.non_otp_mail_used(p_day date)
RETURNS bigint LANGUAGE plpgsql STABLE SECURITY DEFINER
SET search_path = pg_catalog, public, pg_temp AS $$
BEGIN
    PERFORM app.require_platform_actor();
    RETURN coalesce((SELECT value FROM public.usage_daily WHERE day = p_day AND metric = 'emails_sent'), 0)
         + (SELECT count(*) FROM public.mail_quota_reservations WHERE day = p_day AND NOT accepted);
END
$$;

CREATE FUNCTION app.reserve_non_otp_mail(p_day date, p_kind text, p_id uuid, p_capacity integer)
RETURNS boolean LANGUAGE plpgsql SECURITY DEFINER
SET search_path = pg_catalog, public, pg_temp AS $$
BEGIN
    PERFORM app.require_platform_actor();
    PERFORM pg_advisory_xact_lock(6182, p_day - date '1970-01-01');
    IF EXISTS (SELECT FROM public.mail_quota_reservations WHERE day = p_day AND kind = p_kind AND id = p_id) THEN
        RETURN true;
    END IF;
    IF app.non_otp_mail_used(p_day) >= p_capacity THEN
        RETURN false;
    END IF;
    INSERT INTO public.mail_quota_reservations (day, kind, id) VALUES (p_day, p_kind, p_id);
    RETURN true;
END
$$;

CREATE FUNCTION app.confirm_non_otp_mail(p_day date, p_kind text, p_id uuid)
RETURNS void LANGUAGE plpgsql SECURITY DEFINER
SET search_path = pg_catalog, public, pg_temp AS $$
BEGIN
    PERFORM app.require_platform_actor();
    PERFORM pg_advisory_xact_lock(6182, p_day - date '1970-01-01');
    UPDATE public.mail_quota_reservations SET accepted = true
    WHERE day = p_day AND kind = p_kind AND id = p_id AND NOT accepted;
    IF FOUND THEN
        INSERT INTO public.usage_daily (day, metric, value) VALUES (p_day, 'emails_sent', 1)
        ON CONFLICT (day, metric) DO UPDATE SET value = public.usage_daily.value + 1;
    END IF;
END
$$;

CREATE FUNCTION app.prune_non_otp_mail(p_day date)
RETURNS void LANGUAGE plpgsql SECURITY DEFINER
SET search_path = pg_catalog, public, pg_temp AS $$
BEGIN
    PERFORM app.require_platform_actor();
    DELETE FROM public.mail_quota_reservations WHERE day < p_day - 2;
END
$$;

REVOKE EXECUTE ON FUNCTION app.non_otp_mail_used(date), app.reserve_non_otp_mail(date, text, uuid, integer),
    app.confirm_non_otp_mail(date, text, uuid), app.prune_non_otp_mail(date) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION app.non_otp_mail_used(date), app.reserve_non_otp_mail(date, text, uuid, integer),
    app.confirm_non_otp_mail(date, text, uuid), app.prune_non_otp_mail(date) TO manbitna_app;
