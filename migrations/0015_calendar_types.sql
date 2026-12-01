-- 0015: the range type and the enumerations of feature 003 (T008; data-model.md of 003
-- "Conventions specific to 003" and "Enumerations").
--
-- Numbering: 0011 and 0012 belong to features 001 and 002, 0014 to feature 001. Forward-only.
--
-- Conventions of 001 apply to every 003 table (0016 onward): ENABLE + FORCE row-level security
-- through app.enable_tenant_rls, UNIQUE (school_id, id), composite foreign keys that keep a row
-- inside its school, no hard deletes (the app role is never granted DELETE), grants to manbitna_app
-- only, column by column for UPDATE. Date ranges are half-open [starts_on, ends_on): ends_on is the
-- first day not covered, an open range has no ends_on, and overlap is checked on
-- daterange(starts_on, ends_on), whose bounds are [) by default. Calendar dates and class times are
-- school-local `date` and `time`; nothing here defaults to the database's current date.
--
-- btree_gist is created by 0001; 003 relies on it and does not create it.

-- A span of the day. Slots and sessions are checked for double-booking by exclusion constraints
-- over timerange(start_time, end_time), half-open like every range here: 08:00-09:00 and 09:00-10:00
-- do not clash. The constructor timerange(time, time) comes with the type.
CREATE TYPE timerange AS RANGE (subtype = time);

CREATE TYPE staff_kind AS ENUM ('regular', 'occasional', 'external');
CREATE TYPE exception_kind AS ENUM ('holiday', 'closure');
-- Used by calendar_exceptions: draft, published, withdrawn.
CREATE TYPE publishing_status AS ENUM ('draft', 'published', 'withdrawn');
CREATE TYPE timetable_kind AS ENUM ('regular', 'special');
CREATE TYPE timetable_status AS ENUM ('draft', 'published', 'superseded', 'discarded', 'withdrawn');
-- `withdrawn` is internal: a session removed from the schedule by a timetable change. It is hidden
-- from every list and count and kept so that history and foreign keys stay intact.
CREATE TYPE session_status AS ENUM ('scheduled', 'changed', 'cancelled', 'taught', 'withdrawn');
CREATE TYPE session_source AS ENUM ('timetable', 'one_off');
-- `teacher_absence` is set only through db::sessions::cancel by feature 004's cover decision; it is
-- defined here so 004 needs no enumeration migration.
CREATE TYPE cancel_reason AS ENUM ('holiday', 'closure', 'office', 'teacher_absence');
CREATE TYPE override_field AS ENUM ('room', 'time', 'teacher');
CREATE TYPE change_kind AS ENUM ('room', 'time', 'teacher', 'cancel', 'restore', 'add');
CREATE TYPE change_status AS ENUM ('draft', 'published', 'discarded');
CREATE TYPE publication_kind AS ENUM ('timetable', 'changes');
