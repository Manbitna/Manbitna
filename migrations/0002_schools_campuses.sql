-- 0002: schools and campuses (feature 001 T018; data-model.md School, Campus).

CREATE FUNCTION app.valid_weekend_days(p_days smallint[]) RETURNS boolean
    LANGUAGE sql IMMUTABLE PARALLEL SAFE
    AS $$
        SELECT cardinality(p_days) <= 3
           AND p_days <@ ARRAY[1, 2, 3, 4, 5, 6, 7]::smallint[]
           AND cardinality(p_days) = (SELECT count(DISTINCT d) FROM unnest(p_days) AS d)
    $$;
GRANT EXECUTE ON FUNCTION app.valid_weekend_days(smallint[]) TO manbitna_app;

CREATE TABLE schools (
    id                    uuid PRIMARY KEY,
    slug                  text NOT NULL UNIQUE CHECK (slug ~ '^[a-z0-9-]{3,40}$'),
    name_ar               text NOT NULL CHECK (btrim(name_ar) <> ''),
    name_latin            text,
    status                school_status NOT NULL DEFAULT 'provisioning',
    timezone              text NOT NULL,
    currency              char(3) NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
    currency_minor_units  smallint NOT NULL DEFAULT 2 CHECK (currency_minor_units BETWEEN 0 AND 4),
    weekend_days          smallint[] NOT NULL DEFAULT '{}' CHECK (app.valid_weekend_days(weekend_days)),
    digit_system          digit_system NOT NULL DEFAULT 'latn',
    month_names           month_names NOT NULL DEFAULT 'maghreb',
    calendar_display      calendar_display NOT NULL DEFAULT 'gregorian',
    default_language      text NOT NULL DEFAULT 'ar' CHECK (default_language IN ('ar', 'fr', 'en')),
    enabled_languages     text[] NOT NULL DEFAULT '{ar}',
    attendance_mode       attendance_mode NOT NULL DEFAULT 'daily',
    phone_region          char(2) NOT NULL DEFAULT 'DZ' CHECK (phone_region ~ '^[A-Z]{2}$'),
    palette_id            text NOT NULL CHECK (palette_id ~ '^[a-z0-9_-]+$'),
    typeface              text NOT NULL CHECK (typeface IN ('readex_pro', 'rubik')),
    logo_object_key       text,
    contact_phone         text,
    contact_email         text,
    contact_address       text,
    created_at            timestamptz NOT NULL DEFAULT now(),
    updated_at            timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT schools_enabled_languages_valid
        CHECK (enabled_languages <@ ARRAY['ar', 'fr', 'en'] AND default_language = ANY (enabled_languages))
);

-- The timezone must be a real IANA zone (the supported list itself lives with the product).
CREATE FUNCTION app.check_school_timezone() RETURNS trigger
    LANGUAGE plpgsql
    SET search_path = pg_catalog, pg_temp
    AS $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_catalog.pg_timezone_names WHERE name = NEW.timezone) THEN
        RAISE EXCEPTION 'unknown IANA timezone: %', NEW.timezone USING ERRCODE = '22023';
    END IF;
    RETURN NEW;
END
$$;
CREATE TRIGGER schools_timezone BEFORE INSERT OR UPDATE OF timezone ON schools
    FOR EACH ROW EXECUTE FUNCTION app.check_school_timezone();

SELECT app.enable_tenant_rls('schools', 'id');

-- Who may change school settings: the director, or an administrator holding manage_roles
-- (policy crate, contracts/web-routes.md). The role and permissions come from app.begin_request.
CREATE FUNCTION app.can_manage_school() RETURNS boolean
    LANGUAGE sql STABLE PARALLEL SAFE
    AS $$
        SELECT current_setting('app.role', true) = 'director'
            OR (current_setting('app.role', true) = 'administrator'
                AND 'manage_roles' = ANY (string_to_array(coalesce(current_setting('app.permissions', true), ''), ',')))
    $$;
GRANT EXECUTE ON FUNCTION app.can_manage_school() TO manbitna_app;

CREATE POLICY schools_manage_only ON schools AS RESTRICTIVE FOR UPDATE TO manbitna_app
    USING (app.can_manage_school()) WITH CHECK (app.can_manage_school());

-- manbitna_app reads its school and updates settings. It never creates schools, changes the slug or
-- the status (provisioning and exit belong to feature 008).
GRANT SELECT ON schools TO manbitna_app;
GRANT UPDATE (name_ar, name_latin, timezone, currency, currency_minor_units, weekend_days,
              digit_system, month_names, calendar_display, default_language, enabled_languages,
              attendance_mode, phone_region, palette_id, typeface, logo_object_key,
              contact_phone, contact_email, contact_address, updated_at)
    ON schools TO manbitna_app;

CREATE TABLE campuses (
    id           uuid PRIMARY KEY,
    school_id    uuid NOT NULL REFERENCES schools (id),
    name         text NOT NULL CHECK (btrim(name) <> ''),
    archived_at  timestamptz,
    created_at   timestamptz NOT NULL DEFAULT now(),
    UNIQUE (school_id, id)
);
-- Unique per school among non-archived campuses.
CREATE UNIQUE INDEX campuses_name_active ON campuses (school_id, name) WHERE archived_at IS NULL;

SELECT app.enable_tenant_rls('campuses');
GRANT SELECT, INSERT ON campuses TO manbitna_app;
GRANT UPDATE (name, archived_at) ON campuses TO manbitna_app;
