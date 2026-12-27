-- 055 FR-007: a lesson ended because its release was switched off (data-model.md).
ALTER TABLE voice_lessons DROP CONSTRAINT voice_lessons_close_reason_check;
ALTER TABLE voice_lessons ADD CONSTRAINT voice_lessons_close_reason_check
    CHECK (close_reason IN ('teacher_ended', 'opted_out', 'deadline', 'host_absent', 'authority_lost', 'withdrawn'));
