# Data model: Timetables where you look for them

No table, column, migration or SQL function is added. This feature reads existing data through
the models below. See [research.md](research.md) for the reasoning.

## Subject

What a timetable is about. One of:

| Kind | Identifier | Sessions read | Draft slots kept |
|---|---|---|---|
| `group` | `groups.id` | `sessions.group_id` | `slot.group_id` |
| `teacher` | `staff.id` | teacher of record (`app.session_teacher_of_record.staff_id`), cover included | `slot.teacher_id` |
| `room` | `rooms.id` | `sessions.room_id` | `slot.room_id` |
| `student` | `students.id` | sessions of the groups the student is enrolled in on each date | slots of those groups, enrolment as of each date |

A teacher's own week stays the existing "own" read (by person, across all their staff records).

## Subject week (read model)

| Field | Source | Notes |
|---|---|---|
| `subject` | request | kind, id, display name (group label, person name, room name with campus) |
| `week_from`, `week_to` | `week` query, school week start | half-open, seven days |
| `version` | `version` query | `published` (default) or a draft `timetables.id`; office only |
| `drafts` | `timetables` with `status = 'draft'` | office only; regular first, then special by start date |
| `days` | subject calendar read (R3) | per date: rest day, teaching day, holiday or closure shading |
| `cells` | published: `SessionView` without holiday rows; draft: projected slots | see below |
| `active` | subject state today | archived group, ended staff stint, ended enrolments, archived room: "no longer active" note |

**Cell**: date, start, end, group (id, label), teacher (id, name), room (id, name), status and
marks (published only: changed, cancelled, cover), primary link (register or session change, when
the viewer may act on it), subject links (group, teacher, room: only those the viewer may open).
The subject's own kind is not repeated on its cells (FR-008).

## Viewer's reach

Computed per request at **today**, never cached across requests.

| Role | Own week | Group | Teacher (staff) | Room | Student | Draft |
|---|---|---|---|---|---|---|
| Director, administrator | n/a | any | any | any | any | yes |
| Teacher | yes | assignment covering today | own only | no | enrolled pupil of a group they teach today | no |
| Guardian | n/a | no | no | no | child with a guardian link covering today | no |
| Student | n/a | no | no | no | own record | no |
| Finance officer | n/a | no | no | no | no | no |

Policy mapping (`crates/domain/src/policy.rs`):

| Subject | Action | Resource | Teacher rule |
|---|---|---|---|
| Group | `ViewGroupSchedule` (new) | `Group` | `TeacherReachesGroup` |
| Student | `ViewChildSchedule` (teacher arm added) | `Student` | `TeacherReachesStudent` |
| Teacher (staff), room | `ViewSchedule` | `School` | denied |
| Own week | `ViewOwnSchedule` | `School` | allowed |
| Draft | `ViewDraftTimetable` | `School` | denied |

Cover never adds reach. A refused subject and an unknown subject get the same answer (FR-012).

**Link set** for subject links inside cells, computed once per page from the table above: office
links every group, teacher and room; a teacher links only groups they teach today; families link
nothing.

## Draft projection

Input: version rows, the chosen draft, the slots of every version governing a day of the week,
the subject calendar, the subject. Steps in [research.md R4](research.md). Output: cells without
session id, status or marks. Validation: the draft must be `status = 'draft'` in the current
school; any other id is not found.

## State notes

- Ending a teaching assignment, staff stint, enrolment or guardian link removes the related reach
  from that day on.
- Publishing a draft removes it from `drafts`; its slots become sessions through 003's existing
  materialisation, which the published view then reads.
