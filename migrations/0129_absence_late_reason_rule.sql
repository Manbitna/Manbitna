-- 004 FR-011 (amended 2026-12-29): an absence entered on a teacher's behalf needs a dated reason only when an
-- affected session has already started. A row cannot say that about the sessions around it, so the rule is
-- `db::absences::report`'s; the length check of the reason stays.
ALTER TABLE teacher_absences DROP CONSTRAINT teacher_absences_late_reason;
