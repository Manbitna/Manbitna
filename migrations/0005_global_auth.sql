-- 0005: global authentication tables (feature 001 T021; data-model.md Session, One-time sign-in
-- code, Platform operator). `accounts` is in 0003.
--
-- These tables have no grants to manbitna_app. They are reached only through the SECURITY DEFINER
-- functions of 0007. RLS is enabled with no policy as a second wall (the owner is not subject to
-- it, so the definer functions still work).

-- Named auth_sessions: `sessions` is feature 003's dated class meetings.
CREATE TABLE auth_sessions (
    id              uuid PRIMARY KEY,
    account_id      uuid NOT NULL REFERENCES accounts (id),
    -- SHA-256 of the 32-byte token.
    token_hash      bytea NOT NULL UNIQUE CHECK (octet_length(token_hash) = 32),
    client          client_kind NOT NULL,
    device_label    text,
    created_at      timestamptz NOT NULL DEFAULT now(),
    -- Refreshed at most every 5 minutes (app.begin_request).
    last_seen_at    timestamptz NOT NULL DEFAULT now(),
    -- Absolute limit: 30 days, extended by use.
    expires_at      timestamptz NOT NULL,
    -- 30 days by default; 12 hours once a membership holding tuition or salary_visibility is used.
    idle_timeout    interval NOT NULL DEFAULT interval '30 days' CHECK (idle_timeout > interval '0'),
    revoked_at      timestamptz,
    -- "sign out", "sign out all", "role removed", "admin ended sessions".
    revoked_reason  text,
    CONSTRAINT auth_sessions_revoked CHECK (revoked_at IS NULL
        OR (revoked_reason IS NOT NULL AND btrim(revoked_reason) <> ''))
);
CREATE INDEX auth_sessions_account ON auth_sessions (account_id);
ALTER TABLE auth_sessions ENABLE ROW LEVEL SECURITY;

CREATE TABLE sign_in_codes (
    id           uuid PRIMARY KEY,
    email        citext NOT NULL,
    -- HMAC-SHA256(pepper, email || code). The pepper never reaches the database.
    code_hmac    bytea NOT NULL CHECK (octet_length(code_hmac) = 32),
    created_at   timestamptz NOT NULL DEFAULT now(),
    expires_at   timestamptz NOT NULL,
    -- At 5 wrong attempts the code is locked.
    attempts     smallint NOT NULL DEFAULT 0 CHECK (attempts BETWEEN 0 AND 5),
    consumed_at  timestamptz,
    CONSTRAINT sign_in_codes_expiry CHECK (expires_at > created_at)
);
CREATE INDEX sign_in_codes_email ON sign_in_codes (email, created_at DESC);
ALTER TABLE sign_in_codes ENABLE ROW LEVEL SECURITY;

CREATE TABLE platform_operators (
    account_id  uuid PRIMARY KEY REFERENCES accounts (id),
    added_at    timestamptz NOT NULL DEFAULT now(),
    removed_at  timestamptz
);
ALTER TABLE platform_operators ENABLE ROW LEVEL SECURITY;
