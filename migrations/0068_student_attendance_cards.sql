-- 020: office and teacher scans of student cards. Historical scan rows and sources are retained.
ALTER TYPE mark_source ADD VALUE 'check_in_card';
ALTER TYPE check_in_code_kind ADD VALUE 'card';

ALTER TABLE check_in_attempts ALTER COLUMN student_id DROP NOT NULL;
ALTER TABLE check_in_attempts ADD CONSTRAINT check_in_attempts_pupil
    CHECK (outcome <> 'accepted' OR student_id IS NOT NULL);

DROP FUNCTION app.lock_session_for_check_in(uuid);
