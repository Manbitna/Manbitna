-- 027: where a scan was made (FR-013, FR-022). `entrance` means the scan was made in entrance mode, not a
-- place. Existing rows are session scans. check_in_attempts.session_id is already nullable and only an
-- accepted attempt needs a session, a register and a code kind, so entrance attempts that resolve nothing
-- (choose, no_session, closed, invalid, not_authorised) already fit.
CREATE TYPE check_in_context AS ENUM ('session', 'entrance');
ALTER TABLE check_in_attempts ADD COLUMN context check_in_context NOT NULL DEFAULT 'session';

-- Recent entrance acceptances, newest first (FR-023).
CREATE INDEX check_in_attempts_entrance ON check_in_attempts (school_id, received_at DESC)
    WHERE context = 'entrance' AND outcome = 'accepted';
