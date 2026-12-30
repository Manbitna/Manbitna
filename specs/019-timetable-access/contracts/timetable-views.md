# Contract: timetable views

Web routes and JSON API changes for 019. Access rules are in [data-model.md](../data-model.md).
The API source of truth stays `specs/003-staff-groups-timetable/contracts/openapi.yaml`; the
endpoints below are added to it and the file is copied to
`ios/ManbitnaAPI/Sources/Scheduling003/openapi.yaml`.

## Web routes

All are `GET`, server-rendered, `Cache-Control: no-store`, and accept `week` (an ISO date inside
the wanted week; default this week) and `day` (ISO weekday for the phone day view).

| Route | Who | Page |
|---|---|---|
| `/s/{slug}/{role}/office/groups/{id}/timetable` | director, administrator | group week; `version` accepted |
| `/s/{slug}/{role}/office/staff/{id}/timetable` | director, administrator | teacher week (teacher of record, cover marked); `version` accepted |
| `/s/{slug}/{role}/office/rooms/{id}` | director, administrator | room page = room week; `version` accepted |
| `/s/{slug}/{role}/students/{id}/timetable` | director, administrator, teacher with reach | student week; `version` accepted for office only |
| `/s/{slug}/teacher/groups/{id}` | teacher with reach | group's full week (changed: was the viewer's sessions only) and roster with links to pupils' weeks |
| `/s/{slug}/guardian/schedule` | guardian | existing `/s/{slug}/{role}/schedule` handler, new guardian arm: redirect (303) to the first authorised child's week |
| `/s/{slug}/guardian/child/{id}/schedule` | guardian with a current link | child week with a child switcher when there are two or more children |

`version`: a draft timetable id of the current school. For non-office roles it is ignored. An id
that is not an open draft answers not found.

Refusals: an unknown id and an id outside the viewer's reach both render the not-found page
(404). A wrong role in the path keeps the existing 404. The two pages that predate 019, the
teacher's group page and the guardian's child week, keep 003's 403 page for both cases, so the
two answers still match (FR-012).

Header band links ("الجدول", key `subject-timetable-action`) are added to:
`office/group.html`, `office/staff_detail.html`, the student record page, and each row of the
rooms tab in the calendar page (row name links to `office/rooms/{id}`).

Navigation: guardians get an item (key `nav-children-timetable`) to `/guardian/schedule`; the
subject week routes mark the subject's own section active (groups, teachers, students, calendar).

## JSON API (`/api/v1/m/{membershipId}`)

Windows are `[from, to)`, ISO dates, at most 31 days, as in 003.

### New: `GET /groups/{groupId}/sessions?from&to`

- Director, administrator: any group of the school.
- Teacher: `ViewGroupSchedule` reach at today.
- `200`: array of `SessionView` (003 schema), holiday rows excluded.
- `403 forbidden`: other roles, no reach, or unknown group (same body).

### Widened: `GET /students/{studentId}/sessions?from&to`

- Adds teachers with `TeacherReachesStudent` at today (`Reach::Teacher`). Other behaviour
  unchanged: `403 forbidden` when no reach or unknown.

### New: `GET /calendar/week?from&to&{subject}`

`{subject}` is exactly one of `group_id`, `teacher_id`, `room_id`, `student_id`.

- Access: the same as the subject's sessions, checked by the endpoint before the calendar is read
  (office for teacher and room; a teacher for their own staff id, FR-010; office or teacher reach for group and student; a guardian or
  student for their own student id, through the existing family calendar viewer).
- `200`:

```json
[
  { "date": "2026-12-13", "rest": false, "teaching": true,
    "exceptions": [ { "kind": "holiday", "name": "…", "programme_id": null } ] }
]
```

- `422 validation_failed`: zero or several subjects, bad window. `403 forbidden`: as above.

### New: `GET /timetables/{timetableId}/projection?from&to&{subject}`

- Director, administrator (`ViewDraftTimetable`). The timetable must be an open draft of the school.
- `200`: array of

```json
{ "date": "2027-01-03", "start": "08:00", "end": "09:00",
  "group_id": "…", "group_label": "…",
  "teacher_id": "…", "teacher_name": "…",
  "room_id": "…", "room_name": "…" }
```

- `403 forbidden`: other roles. `404 not_found`: not an open draft of this school.
- `422 validation_failed`: zero or several subjects, bad window.

### Unchanged, used for office teacher and room weeks

`GET /sessions?from&to&teacher_id=…` and `GET /sessions?from&to&room_id=…` (office only).
Clients drop rows whose `cancel_reason` is `holiday` or `closure`.
