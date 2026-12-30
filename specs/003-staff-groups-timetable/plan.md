# Implementation Plan: Staff, Groups and Weekly Timetable

**Branch**: `003-staff-groups-timetable` | **Date**: 2026-11-30 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/003-staff-groups-timetable/spec.md`

## Summary

Deliver the records the operating day is built on:
- the school calendar: academic years, terms, holidays and closures, programmes and rooms;
- a staff directory (regular, occasional and external staff) with weekly availability, phone numbers
  (002's contact numbers) behind the `contact_visibility` permission, and no pay data;
- groups with teachers and effective-dated student memberships, so rosters change from a date
  forward and never rewrite the past;
- a weekly timetable the office drafts, checks for clashes, previews and publishes, including a
  separate timetable for a special period (Ramadan, exams), which replaces the regular one for
  those dates and hands back to it unchanged;
- dated **sessions** generated from the published timetable, with one-off changes, cancellations and
  holidays published on their own;
- each person's own timetable: the teacher's next session, the family's child schedule with changes
  marked, and the director's "today".

Technical approach (stack and conventions inherited from [001 plan](../001-school-workspace-access/plan.md);
only additions are described here):
- **Versions, not edits.** A timetable is a version (regular or special). A published version is
  immutable; a change is a new draft, cloned with stable slot keys, published from a date forward
  (research R2).
- **The database refuses double-booking.** Exclusion constraints on slots and sessions block a group,
  room or teacher booked twice; student overlaps are flagged by a query (R3).
- **Sessions are rows.** One idempotent rule, `app.desired_sessions`, says what should exist. A
  publish applies it to the first 14 days at once and queues the remaining 14-day windows for the whole
  term; a daily catch-up job in the cron dispatch table repairs gaps (R4, R17).
- **History is protected in the database.** Effective dates are today-or-later, taught or locked sessions
  cannot be altered (a trigger), and one-off changes pin only the fields they change (R5–R7).
- **Access by relationship.** Teacher reach to a group or student comes from `teaching_assignments`,
  re-checked at read time; phone numbers stay in 002's person-keyed `contact_numbers` behind
  `contact_visibility` (R8). Who actually teaches a session is read through
  `app.session_teacher_of_record`, which 004 later extends with cover (R8).
- **Phone and desktop.** The web editor works as day-by-day forms without JavaScript and adds drag and
  resize with one island of at most 4 KB; Android has a complete phone-sized editor over the same API
  (R10, R11).

## Technical Context

**Language/Version**: Rust stable (1.97+) to `wasm32-unknown-unknown` and native; Kotlin 2.x for Android;
SQL for PostgreSQL 17. As 001.

**Primary Dependencies**: those of 001 (`worker` 0.9, `axum` 0.8, `tokio-postgres`, `askama`,
`fluent-bundle`, `uuid`, htmx 2, Jetpack Compose, Ktor client generated from OpenAPI). **No new Rust or
Android dependency.** New database pieces: a `timerange` range type (the `btree_gist` extension is created by
001's first migration). New Cloudflare resource: one Queue (binding `TIMETABLE_QUEUE`, queue
`<prefix>-timetable`, with a dead-letter queue), declared by 003's tasks in `infra/modules/cloudflare` and the
rendered `wrangler.jsonc`. 003 adds **no** cron trigger: its daily job is registered in the dispatch table of
the single `*/10 * * * *` trigger (research R4, R17).

**Storage**: PostgreSQL 17 on Neon Free through Hyperdrive, as 001. Nine canonical tables plus six
supporting tables ([data-model.md](data-model.md)). No files in R2.

**Testing**: as 001, plus:
- SQL tests for the exclusion constraints, the session trigger, reconcile idempotence and the
  regular → special → regular round trip;
- a differential test that compares `app.desired_sessions` with a pure Rust reference in
  `crates/domain/src/timetable.rs` over generated timetables;
- the timetable negative-access suite (`tests/access/tests/timetable.rs`) and tenant isolation with the
  two fixture schools;
- Playwright for the editor (forms and the island), preview, publish, family and teacher views, and RTL
  screenshots;
- Android view-model and Compose tests for the phone editor.

**Target Platform**: as 001 (Workers free plan; current browsers; Android 8.0+).

**Project Type**: Web service + server-rendered web app + native Android app, as 001.

**Performance Goals** (budgets in research R14):
- hot reads (teacher home and week, family schedule, office today): 4 round trips including `BEGIN`,
  `begin_request` and `COMMIT`;
- slot and enrolment writes: 5 round trips; publish about 9 plus one queue batch send (the one rare
  request above the 5-query target, far below 50 subrequests);
- each generation window job: at most ~300 rows (pilot) and 4 round trips;
- editor page: at most 30 KB compressed JavaScript (about 22 KB);
- teacher finds the next session within 5 seconds (SC-005).

**Constraints**: Workers Free (10 ms CPU, 50 subrequests, 100k requests a day); Hyperdrive Free (100k
queries a day); Queues Free (10k operations a day). A publish sends at most 8 queue messages per 16-week
term, so the queue is never the limit. Fictional data only.

**Scale/Scope** (founding school estimate; stated so the budgets are checkable):

| Quantity | Pilot estimate |
|---|---|
| Staff | 15–30 |
| Groups per term | 25–40 |
| Weekly slots | 100–200 |
| Students / memberships | 300–600 / 600–1,200 |
| Sessions per 16-week term / per year | 1,600–3,200 / 5,000–10,000 |
| Rows per 14-day generation window | ≤ ~300 (a 100-group school: ≤ ~1,200) |

003 adds about 35 web pages (office pages share fragments), about 63 API operations in 50 paths, 15
tables, and about 25 Android screens.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle / section | How this plan complies | Status |
|---|---|---|
| I. Arabic first, RTL | Arabic is the source for every label, error, empty state and problem title (Fluent). Weekday order starts at the school's first teaching day; the week grid and day list are RTL (logical start/end); times, rooms and numbers are bidi-isolated; digits, month names and Hijri display follow school settings. Arabic search for staff and students uses the 001 normalisation. Arabic copy review is part of done (quickstart V28). | ✅ |
| II. One school, one tenant | Every table carries `school_id` with `FORCE` RLS and composite foreign keys, so a Nour slot cannot point at a Sidr group. Queue and scheduled jobs enter the database through `app.begin_job(school_id)`, one school per message. Isolation tests with Yusuf's two schools (V22). | ✅ |
| III. Access follows relationships | The spec states the boundaries (FR-021). Teacher reach comes only from `teaching_assignments`, evaluated at read time against the date asked; ending an assignment or a staff stint removes it at once. Students and guardians reach schedules through 002 relationships. Staff phone numbers are in 002's person-keyed table behind `contact_visibility`; the directory has no pay field (FR-007). Negative tests: unrelated child, ended guardian link, sibling under another guardian, ended assignment, other group's roster, colleague's record, draft access, other school (R15, V21). | ✅ |
| IV. History preserved | Timetable versions and slots are effective-dated and immutable once published; memberships and assignments end with a date and reason. A late teaching assignment adds an audited row with its effective start and preserves taught sessions and submitted registers (FR-008c). Taught or locked sessions are protected by a trigger; a session's `group_id` never changes, so registers and charges stay attributable (SC-004). One-off changes and publications record actor, time and reason. | ✅ |
| V. Money ledger | No money here. FR-007 is enforced by absence: no compensation column, and a contract test asserts no 003 response has one. Feature 007 references `staff`. | ✅ n/a |
| VI. Configured per school | Weekend days, timezone, digits, months and calendar display come from 001 school settings; terms, programmes, teaching days, holidays and rooms are school data. The second fixture school differs in weekend, timezone (with daylight saving), digits and terms (V17, V23). | ✅ |
| VII. Phone-first | Teacher and family journeys are single-query reads on phone-first pages and Android screens; the teacher's next session comes first. The office editor works on a phone as a day-by-day list; desktop gains drag and resize. | ✅ |
| VIII. Pilot-first simplicity | No rotating weeks, no per-programme special timetables, no campus-specific closures, no auto roll-over. Copy-on-write versions, one reconcile rule and database constraints replace bespoke conflict code. See Complexity Tracking for the Queue, the island and the extension. | ✅ |
| Data protection | New personal data: none beyond a staff phone number (FR-004), which lives in 002's `contact_numbers` and is visible only under `contact_visibility` or to the person. Rosters carry names only. Availability is not sensitive. Fictional fixtures only. | ✅ |
| Technology constraints | Same stack as 001; no new dependency. Budgets in R14, with expected row counts. The Android app covers every web function (below). JS stays under 30 KB. Free tiers only. | ✅ |
| Android parity | Every web function has an endpoint in `contracts/openapi.yaml` and an Android screen, **including timetable editing** (below). The phone editor has no drag or resize; the plan explains the limits (R11). | ✅ |
| Infrastructure as code | The Queue (`TIMETABLE_QUEUE`, `<prefix>-timetable`) and its dead-letter queue are declared by 003's tasks in `infra/modules/cloudflare/` and rendered into `wrangler.jsonc` by the deploy step (001 R15). The daily job is registered in `crates/worker/src/schedule.rs`; no cron trigger is added. Nothing is created by hand. | ✅ |
| Spec-driven workflow | Plan → tasks → analyze → implement. Tests required for isolation, access, audit entries and RTL screenshots (R15, R16). | ✅ |

**Gate result**: PASS. No unjustified violations.

**Post-design re-check (after Phase 1)**: PASS.
- The data model keeps all 15 tables under RLS with composite foreign keys.
- The contracts expose no cross-school listing and no pay field and no phone number outside the permission-gated phone block.
- The preview and the apply share one query path (`app.desired_sessions`), so a family never sees something the
  office did not preview.
- The one rare request above the 5-query target (publish) is recorded in R14.

## Interfaces with other features

Exact names, so the parallel plans fit. These were agreed across 001-004; where a name is "decided", the
other plan has adopted it. Build order: 001, 002, 003, 004.

### 003 needs

| From | Need |
|---|---|
| **001** | (1) The sign-in table is named `auth_sessions`, so `sessions` is free for class meetings (decided). (2) `app.begin_job(school_id)`: security definer, sets the transaction-local school context for a Queue or scheduled handler and records `actor_kind = 'system'`; and `app.active_school_ids()` for the daily fan-out. (3) `HomeSection.id` values `todays_groups` (director), `timetable` (administrator), `next_session` (teacher) and `todays_classes` (student) already exist in 001's contract (`contracts/openapi.yaml`); 003 fills all four and adds nothing to the enum. (4) `RelationshipProvider` (001 T060, declared in `crates/domain/src/policy.rs`) lists `teacher_reaches_group(person_id, group_id, on) -> bool` and `teacher_reaches_student(person_id, student_id, on) -> bool`, which 003 implements in `crates/db/src/relationships/teacher.rs`, next to 002's `guardian_can_view_child` and `student_owns_record`. 001 T060's text does not list the methods yet, so 003's T020 adds them to the trait if absent. (5) The permission that reveals any phone number is **`contact_visibility`** (renamed from `guardian_contacts`). (6) `btree_gist` is created in 001's first migration. (7) The scheduled handler dispatches from one table in `crates/worker/src/schedule.rs` under the single `*/10 * * * *` cron trigger; 003 registers `timetable.catch_up`. (8) Nour's weekend is Sat–Sun (001 R14); the 003 fixtures are added to `tools/seed` by 003's own tasks. |
| **002** | (1) `students (school_id, id)` with `person_id`, referenced by `group_enrolments`. (2) `guardian_links (school_id, student_id, guardian_id, starts_on, ends_on)`, half-open, read only to count guardians in the publish preview (FR-013). (3) Staff phone numbers: `contact_numbers` keyed by `person_id` (current = `ends_on` null), `db::numbers::change_number`, `domain::phone`, and `app.reveal_contact_number(person_id, on)`. (4) 002's withdrawal calls `db::groups::end_enrolments_for_student`, and its transfer button calls `db::groups::transfer`; 002 never writes `group_enrolments`. 002 declares the `EnrolmentPort` trait and its no-op `NoEnrolments` in `crates/domain/src/ports.rs` (002 T002, T015); 003 implements the trait against these functions and wires it in place of the no-op (T057). (5) 32 active Sidr students in the fixtures (003 creates none). (6) `RelationshipProvider` implementations for student and guardian reach (`guardian_can_view_child`, `student_owns_record`), used by the schedule endpoints. (7) The stub `app.student_ids_in_reach(membership_id, on)` that 003 replaces. |

### 003 provides

| To | What |
|---|---|
| **002** | `db::groups::{enrolments_for_student, transfer, end_enrolments_for_student}` (the `EnrolmentPort` implementation), the transfer endpoint `POST /group-enrolments/transfer`, `GET /students/{studentId}/enrolments`, and the replacement of `app.student_ids_in_reach` with teaching-assignment reach. Rosters also require `students.status = 'enrolled'` |
| **004** | `app.lock_session(session_id, taught)` (the only locking mechanism); `app.session_teacher_of_record` (a view returning `sessions.teacher_id`, which 004's migration replaces to prefer the active cover substitute); `db::sessions::cancel` and `reinstate` (cancel refuses a session with register marks through `RegisterMarksPort::has_marks`; the trait is declared by 003 in `crates/domain/src/ports.rs`, its always-false stub lives in `crates/db/src/sessions.rs` as the single injection point, and 004 replaces the stub); `app.next_teaching_day(after)`; sessions for the whole term, generated by 003 in chunks (004 never asks for generation); `GET /staff/free` and `db::timetable::free_teachers`; `staff` (`starts_on`, `ends_on`), `staff_availability` (`weekday`, `start_time`, `end_time`), `groups`, `group_enrolments`, `teaching_assignments`; the `teacher_absence` cancel reason; the extension points `db::timetable::teacher_sessions` (reads the teacher-of-record view, so cover appears with no change), `db::timetable::needs_teacher` (004 adds `absent_uncovered`) and `SessionView.cover`, all in `crates/db/src/timetable/reads.rs` |
| **005** | `timetable_publications` (`affected_group_ids`, `affected_staff_ids`, `affected_from`, `affected_to`) for the audience of "timetable changed" notices. 003 sends nothing itself |
| **007** | `staff (school_id, id)` and `sessions (school_id, id)` |
| **008** | Term roll-over composes 003's `POST /groups` and `POST /timetables` with `clone_from_id`; nothing extra needed |
| **009** | (1) `ui::week_grid` and `MbWeekGrid` (read-only on tablets) are built here from tokens; promote them to the component contract if reused. (2) Session-change status words use the existing `neutral` status chip (#24); if the design wants hues for them, add schedule variants. (3) **A time-of-day field.** Slots, availability windows and one-off time changes need one, and #4 has only `text`, `ltr`, `number` and `amount`. 003 asks 009 to add a `time` variant to #4 (`ui::field(kind="time")`: native `<input type="time" step="300">`; `MbTextField(kind = Time)` on Android with 5-minute steps, times shown in the school's digit style, bidi-isolated). Until 009 has it, 003 renders the same field locally from tokens |

### Ports that cross features

Every trait that one feature declares and another implements lives in **`crates/domain/src/ports.rs`** (created by 002 T002; 003 only adds to it):

| Port | Declared by | Implemented by | Until then |
|---|---|---|---|
| `EnrolmentPort` (`list_for_student`, `end_enrolments_for_student`) | 002 (T015) | 003 (T057, in `crates/db/src/groups.rs`) | 002's no-op `NoEnrolments` |
| `RegisterMarksPort` (`has_marks(session_id)`) | 003 (T020) | 004 (T071, `db::registers::has_marks`) | 003's always-false stub in `crates/db/src/sessions.rs` (T096) |

`RelationshipProvider` is not in `ports.rs`: it is 001's trait in `crates/domain/src/policy.rs`, and 003 adds its teacher methods there.

## Android screens

Constitution parity: every function of the web has an endpoint and an Android screen. Kotlin packages under
`android/app/src/main/java/com/manbitna/app/`; every screen is a thin form or list over the API (001 R11),
with no rule re-implemented.

| Package | Screens | Role |
|---|---|---|
| `calendar/` | Years and terms, holidays and closures (draft, withdraw), programmes (teaching days), rooms | Office |
| `staff/` | Directory with Arabic search, staff detail with availability editor and the phone number (shown only when the API returns it), add and end | Office |
| `groups/` | Group list, group detail (teachers, roster by date, history), add student, end membership, transfer | Office |
| `timetable/` | Versions list; **phone editor** (day tabs, time-ordered list, slot bottom sheet); clone and create special timetable; check and warnings; publish preview and publish with generation progress; read-only week grid on tablets | Office |
| `changes/` | Session list for a day or week, change sheet (room, time, teacher, cancel, restore, add), drafts to publish, preview and publish | Office |
| `schedule/` | Office today and needs-a-teacher; teacher home (next session first) and week; teacher's own group rosters; student week; guardian child week | All |

**Editor limits on phones** (research R11): no drag or resize, times chosen in 5-minute steps; the full
function (create, change, remove, clone, check, preview, publish, withdraw) is present. Tablets also show the
read-only week grid. These limits are a gesture difference only.

## Project Structure

### Documentation (this feature)

```text
specs/003-staff-groups-timetable/
├── plan.md              # This file
├── research.md          # Phase 0: decisions R1–R17
├── data-model.md        # Phase 1: tables, constraints, state transitions
├── quickstart.md        # Phase 1: validation scenarios V1–V28
├── contracts/
│   ├── openapi.yaml     # JSON API used by the Android app (OpenAPI 3.1)
│   └── web-routes.md    # Server-rendered pages, fragments, the editor island
└── tasks.md             # Phase 2 (/speckit-tasks), not created by this step
```

### Source Code (additions to the 001 layout)

```text
crates/
├── domain/src/
│   ├── calendar.rs       # week order from weekend days, teaching days, effective-date rules (E ≥ today)
│   ├── timetable.rs      # slot validation, clash and warning types, pure reference of the desired-session rule
│   ├── groups.rs         # capacity, transfer, roster-as-of rules
│   ├── staff.rs          # active-on-date, availability containment
│   ├── policy.rs         # (extended) timetable, staff, group and session actions; teacher reach
│   └── ports.rs          # (002 creates it) 003 adds `RegisterMarksPort`; `EnrolmentPort` is implemented by 003
├── db/src/
│   ├── calendar/ staff/ changes/   # repositories, hand-written SQL (changes: drafts, exceptions, publish)
│   ├── groups.rs sessions.rs       # groups and enrolments; session cancel and reinstate, the `RegisterMarksPort` stub
│   ├── relationships/teacher.rs    # teacher side of `RelationshipProvider`
│   └── timetable/                  # slots, clone, check, preview, publish, reconcile_window,
│                                   #   reads (teacher_sessions, needs_teacher), free_teachers, publication_audience
├── app/src/
│   ├── jobs.rs                      # the `TimetableJobs` port (publish sends through it)
│   ├── web/{office,teacher}/ + web/family/schedule.rs  # office, teacher and family schedule pages (family.rs is 001's)
│   ├── api/                         # calendar, staff, groups, timetable, changes, schedule
│   └── templates/{office,schedule,components/week_grid.html}
└── worker/src/{queue.rs,schedule.rs} # `timetable.materialise` consumer (TIMETABLE_QUEUE); `timetable.catch_up` registered in the dispatch table
migrations/                          # NNNN_calendar_types … NNNN_timetable_functions (data-model.md)
locales/ar.ftl (+ fr, en)            # 003 strings
static/js/timetable-grid.js          # the editor island (≤ 4 KB compressed)
tools/seed/                          # extended with the 003 fixtures
tests/
├── access/tests/timetable.rs        # negative-access and isolation suite
└── e2e/timetable/                   # Playwright
android/app/src/main/java/com/manbitna/app/{calendar,staff,groups,timetable,changes,schedule}/
infra/modules/cloudflare/            # (extended) Queue `<prefix>-timetable` (binding TIMETABLE_QUEUE) and its dead-letter queue
```

**Structure Decision**: no new crate. Pure rules go to `domain`, SQL to `db`, pages and API to `app`, and the
Workers-only queue and scheduled-job adapters to `worker`, exactly as 001 separates them. The pure reference of the
desired-session rule lives in `domain` so it can be tested natively against the SQL function.

## Complexity Tracking

| Choice | Why needed | Simpler alternative rejected because |
|---|---|---|
| A Cloudflare Queue and a daily dispatch-table job for session generation | Constitution: work that cannot fit must run through queues in small idempotent chunks. A term is 1,600–10,000 rows; 14-day windows keep each transaction short and make a retried message harmless. The first window is synchronous, so tomorrow is right at once | One statement for the whole term holds a long transaction and does not scale past the pilot; cron-only generation would make a published change invisible until the next run (SC-002, SC-003) |
| `btree_gist` (created by 001) and a `timerange` type | Exclusion constraints give correct, race-free double-booking checks with no Worker CPU and no extra round trip | Application-side checks cost extra round trips and race between two office users |
| Copy-on-write timetable versions with `slot_key` | Gives "from next week", drafts, previews, a separate special-period timetable and "regular resumes unchanged" with no special cases; unchanged slots keep their sessions | Per-slot effective dates have no unit to preview or publish; overrides on one slot set do not model a timetable that changes every time |
| One small JavaScript island (≤ 4 KB) | Drag and resize is the efficient way to edit a week on a desktop; constitution allows an island for timetable editing | No island: usable but slow for the office's largest task. The island is optional; forms are the tested baseline |
| Six supporting tables beyond the nine canonical ones | Each is required by the spec: academic years, programmes, calendar exceptions, staff availability, session changes (drafts that publish on their own), publications (FR-013 audience) | Folding them into the canonical tables would mix draft and published state |

## Staff onboarding amendment (FR-022, FR-023)

Extend the existing web task form using its Manbitna school styles and Fluent catalogs.
Use the same person selection and one explicit access choice: no login or an allowed staff
role. Keep the standalone invite, acceptance, quota, queue, and demo mailbox unchanged.

On submission, recheck `ManageStaff` and, for an invitation, `ManageInvitations`. Reuse
the existing staff and invitation writers in the same tenant transaction. Give each rendered
form a fresh key and derive the staff row ID from that key, school and membership. Serialize retries using
the existing transaction-lock pattern (see R18), and recognize a replay only for the same
school and creating membership. A replay never writes or queues. For the original submission
only, commit before calling the existing mail dispatcher. Have the shared dispatcher take
and release the request lease before it attempts a new one; the Worker has one connection,
and standalone invite and resend use the same dispatcher. Report successful handoff as
accepted for processing, quota-held as delayed, and any dispatch error as unconfirmed.
Give the operator a link to find the existing invitation and use Resend rather than adding
the employee again. Keep the submitted values when pre-commit validation refuses the request.

**Constitution check**: Existing request context, audit writes, role windows, account
acceptance and school branding are reused. No new data fields, SQL functions, dependencies or
sender. Only the web Add employee surface changes: it is the reported office workflow.
Android keeps its current staff and invite flows; combining them there needs its own API
contract and client update. Validate both fixture schools and Arabic RTL with fictional data
and the local mail adapter, including denied permissions and failed/ambiguous handoff (V29).

## Open risks

- **Late pupil placements** use a dated entry from today plus an explicit charge in 006 where needed
  (research R6). Late teaching assignments follow FR-008c.
- **Sessions exist for the whole term**, but generation is chunked. A family may briefly miss later weeks
  right after a publish; the banner and the progress poll make this visible, and the daily catch-up repairs a
  lost message.
- **003 depends on 002 for phone numbers** (person-keyed `contact_numbers`), so a staff phone number cannot be
  entered before 002's numbers migration exists. Build order is 001, 002, 003.
- **Runtime proof** of the budgets (≤ 5 ms CPU, round trips) still depends on 001's spike T009; the budget test
  (V25) re-measures with the 003 queries.

## Staff save failure diagnosis (FR-004)

Keep the existing transaction, validation, and permissions. Log elapsed wall time separately for the
connection lease, authenticated transaction entry, save, commit, and (on a form refusal) rollback and
redisplay. Emit timings only for a 5xx or a save taking at least one second, correlated by request ID
with no form values or school identifiers in the timing line. Do not retry on a lost connection.
A failed commit gets a localized error asking the user to verify the directory before resubmitting.

The local PostgreSQL regression uses fictional records. It distinguishes a terminated connection
reported at transaction entry from a delayed commit, confirms that a refused start date redisplays
the form, and verifies that a commit fault rolls back the person and never replays the save. A
successful save delayed past one second still redirects and carries timings for the Worker log.
These checks do not reproduce the production Hyperdrive closure; its trigger is unconfirmed.

## Late teaching assignment entry (FR-008c)

Use the shared assignment repository for the office form and API. Reuse the tenant-scoped staff
lookup to reject ended stints on late entry, and the existing trigger to validate the effective
date. Write only the assignment and its existing audit event, in the same transaction. On a
refused web submission, await rollback before starting the transaction that reloads the populated
form. Attach the inactive-teacher error to the assignment date. Verify the API, the web form and
tenant isolation through the existing suites. The request and response shapes are unchanged.

## Academic-year groups amendment (FR-008 to FR-008b)

Add a school-scoped year reference and an effective date range to groups. Backfill each existing
group from its term, preserving IDs and attached records. Keep legacy term input and filters for
older API clients. New office creation selects a year and can override its start or exclusive
end. Validate dates under the same tenant scope as creation and preserve them when calendar dates
are edited. Timetable checks, publication, previews, reconciliation, one-off scheduling and the
office home use the group dates. Use the existing Arabic-first templates, date inputs, calendar
read APIs and phone group screens. No new dependency or public SQL function is required.


## Amendment · One-step office creation

Use the existing directory routes, typed creation forms, tenant-scoped Arabic search and
invitation transaction. Extend the OpenAPI contract before the native clients consume it.
Reuse the existing invitation email port and demo mailbox. There is no new dependency,
schema change or push notification. Display validation and mail outcomes in the existing
localized feedback components. Check unauthorized invitation requests, other-school
search and IDs, shared guardian links, and replay using the same submission identifier.

## Amendment 2026-12-29 · changes that apply and reach people (FR-024 to FR-028)

A change draft equal to the session is refused in `db::changes::drafts::create`. The web form sends every
differing value as one publication. Publishing writes one `notify_families` outbox row for the families and staff
alerts for the teachers, in the same transaction; the queue projects one notice per group and day, as 038 does
for a cancellation. No new dependency.
