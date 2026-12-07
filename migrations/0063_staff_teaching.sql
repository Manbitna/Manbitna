-- 018 FR-002: designate a teaching stint before an account or class assignment exists.
ALTER TABLE staff ADD COLUMN teaching boolean NOT NULL DEFAULT false;
