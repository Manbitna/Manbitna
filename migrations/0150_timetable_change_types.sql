-- 0150: the types of easy timetable changes (066; data-model.md). Alone in its file: a new enum value cannot
-- be used in the transaction that adds it.

CREATE TYPE timetable_change_action AS ENUM ('move', 'teacher', 'room', 'swap', 'cancel', 'add', 'undo');
CREATE TYPE timetable_change_scope AS ENUM ('once', 'weekly');
ALTER TYPE override_field ADD VALUE 'date';
