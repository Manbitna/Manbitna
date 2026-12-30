# Data model: Announced absence

## `pupil_absence_notices` (one row for each version)

| Column | Notes |
|---|---|
| `id` | uuid, one per version; the first version's is the report's |
| `school_id` | tenant, RLS |
| `notice_id` | the report, the same for every version; chosen by the client (`clientId`) |
| `version` | from 1; `(school_id, notice_id, version)` is unique |
| `student_id` | references `students` |
| `starts_on`, `ends_on` | half open: `ends_on` is the day after the last one |
| `category` | `illness`, `appointment`, `family`, `travel`, `other`; null once erased |
| `cancelled` | the whole report is withdrawn |
| `office_reason` | at most 280 characters, office only |
| `channel` | `app`, `web`, `phone`, `desk`, `assistant` |
| `actor_id` | membership |
| `created_at` | |

`active_pupil_absences` (view): the latest version of each report that is not cancelled.

## Who reads and writes

- A restrictive policy lets a row be read by a director, an administrator, a system job, or a guardian
  for whose person `app.verified_child_ids()` returns the pupil: current link, `verified_at` set, pupil enrolled.
- The same rule applies to inserts, which must also name the acting membership and carry a reason.
- `app.announced_absent(day, students)` returns which of the given pupils are announced for a day, to the
  office and teachers. It is all a teacher can learn.
- `UPDATE` is granted on `category` alone. A trigger accepts only a system job setting it to null, 90 days
  after the last day of the version.

## Rules (`domain::pupil_absence`)

- Length 1 to 14 days, last day at most 60 days after today. First day today or later, unless the office acts.
- Change by a guardian: refused when the report is over; the first day is fixed once it has passed, and the last day is today or later.
- Cancel: a report that has not started, or starts today, is cancelled. A started one ends yesterday. One that is over can be cancelled by the office only.
- Overlap is checked while holding a lock on the pupil, against the active reports other than the one changed.

## Audit

`pupil_absence.reported`, `.changed`, `.cancelled`: actor, pupil, days, channel. Never the reason, never the office's text.
