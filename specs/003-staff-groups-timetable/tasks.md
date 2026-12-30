---

description: "Tasks for 003-staff-groups-timetable"
---

# Tasks: Staff, Groups and Weekly Timetable

**Input**: Design documents from `/specs/003-staff-groups-timetable/`

**Prerequisites**:
- [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md),
  [data-model.md](data-model.md), [quickstart.md](quickstart.md)
- [contracts/openapi.yaml](contracts/openapi.yaml), [contracts/web-routes.md](contracts/web-routes.md)
- Feature 001 built through its Phase 2 and its role homes (see Dependencies)
- Feature 002 built far enough to provide `students`, `guardian_links`, the person-keyed `contact_numbers` and the `EnrolmentPort` trait (see Dependencies)
- Feature 009 components and tokens (the `ui::` components cited by number in `contracts/web-routes.md`)

**Tests**: Required. The constitution mandates tenant-isolation, access-matrix (with negative cases), audit-entry and RTL tests for every feature touching school data. Each story lists its tests first; they must fail before the implementation makes them pass.

**Citations**: A task that implements a constrained field cites it as data-model.md `Entity.field`, with the entity named as in the data-model.md headings. A task states a constraint only where it adds to or narrows the canonical rule.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task).
- **[Story]**: US1–US6 from [spec.md](spec.md). Setup, Foundational and Polish tasks carry no story label.

## Path Conventions

Repository root, as in [plan.md](plan.md) → Source Code: `crates/`, `migrations/`, `locales/`, `static/`, `tools/`, `tests/`, `android/`, `infra/`. Migration numbers (`NNNN`) are assigned at implementation, after the last 001 and 002 migration.

---

## Phase 1: Setup (Shared Infrastructure)

**Infrastructure first** (constitution, 001 research R15): the Queue is declared as code before any code uses it. 003 adds **no cron trigger** (research R17).

- [x] T001 Register the new pure-rule modules `calendar`, `timetable`, `groups` and `staff` in `crates/domain/src/lib.rs`, each created as an empty file with a module doc comment (`crates/domain/src/calendar.rs`, `timetable.rs`, `groups.rs`, `staff.rs`). `crates/domain/src/ports.rs` already exists (002 T002 creates it and T015 declares `EnrolmentPort` in it): 003 adds to it in T020 and does not create it
- [x] T002 Register the repository modules `calendar`, `staff`, `groups`, `timetable` and `sessions` in `crates/db/src/lib.rs`, each created empty (`crates/db/src/calendar/mod.rs`, `crates/db/src/staff/mod.rs`, `crates/db/src/groups.rs`, `crates/db/src/timetable/mod.rs`, `crates/db/src/sessions.rs`, `crates/db/src/changes/mod.rs`) and `crates/db/src/relationships/teacher.rs` (the teacher side of `RelationshipProvider`, declared with `pub mod teacher;` in 002's `crates/db/src/relationships/mod.rs`)
- [x] T003 Register the web and API module trees in `crates/app/src/lib.rs`: `crates/app/src/web/office/mod.rs`, `crates/app/src/web/teacher/mod.rs` and `crates/app/src/api/mod.rs` route groups for `calendar`, `staff`, `groups`, `timetable`, `changes` and `schedule`, `crates/app/src/jobs.rs` (the `TimetableJobs` port of T081), and, for the family pages, a `schedule` submodule declared inside 001's existing `crates/app/src/web/family.rs` (001 T060) with its file at `crates/app/src/web/family/schedule.rs` (no `family/mod.rs`: it would clash with `family.rs`); template folders `crates/app/templates/office/` and `crates/app/templates/schedule/`
- [x] T004 Declare the timetable Queue in `infra/modules/cloudflare/main.tf`: queue `<prefix>-timetable` and its dead-letter queue `<prefix>-timetable-dlq`, and expose both names in `infra/modules/cloudflare/outputs.tf` (research R17). Add **no** cron schedule: the module keeps the single `*/10 * * * *`
- [x] T005 Pass the new queue names through the deploy outputs in `infra/envs/staging/outputs.tf` and `infra/envs/production/outputs.tf` and confirm with `tofu plan` that the only changes are the two queues (nothing created by hand; `infra/README.md` gets no new manual step)
- [x] T006 Extend `tools/deploy/render-wrangler.sh` to render the producer binding `TIMETABLE_QUEUE`, the consumer for `<prefix>-timetable` with `dead_letter_queue` set to `<prefix>-timetable-dlq`, and keep exactly one cron trigger; mirror the binding for local runs in `wrangler.dev.jsonc` (`manbitna-dev-timetable` and its dead-letter queue)
- [x] T007 [P] Extend `.github/workflows/ci.yml` to run `cargo test -p access-tests --test timetable`, `npx playwright test tests/e2e/timetable` and the 003 budget test `cargo test -p access-tests --test budget` (quickstart "Run")

---

## Phase 2: Foundational (Blocking Prerequisites)

**⚠️ CRITICAL**: No user-story work starts before this phase is complete. Migrations apply in the order below. Every table gets `ENABLE` and `FORCE ROW LEVEL SECURITY` on `school_id = app.current_school_id()`, `UNIQUE (school_id, id)`, composite foreign keys `(school_id, x_id)` and grants to `manbitna_app` only (data-model.md "Conventions"); those rules are not repeated per task.

### Database

- [x] T008 Create `migrations/NNNN_calendar_types.sql`: `CREATE TYPE timerange AS RANGE (subtype = time)` and every enumeration of data-model.md "Enumerations" (`staff_kind`, `exception_kind`, `publishing_status`, `timetable_kind`, `timetable_status`, `session_status`, `session_source`, `cancel_reason` including `teacher_absence`, `override_field`, `change_kind`, `change_status`, `publication_kind`). It does not create `btree_gist` (001's first migration does)
- [x] T009 Create `migrations/NNNN_calendar_programmes_rooms.sql` with `academic_years`, `terms`, `programmes`, `calendar_exceptions` and `rooms`:
  - `academic_years` per data-model.md `Academic year.label` (unique per school), `Academic year.starts_on`, `Academic year.ends_on`;
  - `terms` per data-model.md `Term.academic_year_id`, `Term.label`, `Term.starts_on`, `Term.ends_on`, with the exclusion constraint over `daterange(starts_on, ends_on)` per school;
  - `programmes` per data-model.md `Programme.name`, `Programme.teaching_days`, `Programme.enabled`;
  - `calendar_exceptions` per data-model.md `Calendar exception.kind`, `Calendar exception.label`, `Calendar exception.starts_on`, `Calendar exception.ends_on`, `Calendar exception.programme_id`, `Calendar exception.status`, `Calendar exception.publication_id`, `Calendar exception.reason`;
  - `rooms` per data-model.md `Room.campus_id`, `Room.name` (unique per school, campus and name among non-archived rooms), `Room.archived_at`.
- [x] T010 Create `migrations/NNNN_staff.sql` with `staff` and `staff_availability`:
  - `staff` per data-model.md `Staff member.person_id`, `Staff member.kind`, `Staff member.title`, `Staff member.starts_on`, `Staff member.ends_on` (required for `occasional` and `external`), `Staff member.ended_reason`, with the exclusion constraint on `(person_id, daterange)`; **no compensation column**;
  - `staff_availability` per data-model.md `Staff availability.staff_id`, `Staff availability.weekday`, `Staff availability.start_time`, `Staff availability.end_time`, `Staff availability.removed_at`, with the per-staff, per-weekday non-overlap exclusion `WHERE removed_at IS NULL`.
- [x] T011 Create `migrations/NNNN_groups_enrolments.sql` with `groups`, `teaching_assignments` and `group_enrolments`:
  - `groups` per data-model.md `Group.programme_id`, `Group.term_id` (both immutable after creation, enforced by trigger), `Group.label`, `Group.capacity`, `Group.archived_at`;
  - `teaching_assignments` per data-model.md `Teaching assignment.group_id`, `Teaching assignment.staff_id`, `Teaching assignment.starts_on`, `Teaching assignment.ends_on`, `Teaching assignment.ended_reason`, with the exclusion constraint per group, staff and date range;
  - `group_enrolments` per data-model.md `Group enrolment.group_id`, `Group enrolment.student_id` (composite foreign key to 002 `students`), `Group enrolment.starts_on`, `Group enrolment.ends_on`, `Group enrolment.ended_reason`, `Group enrolment.transferred_from_id`, `Group enrolment.capacity_override_reason`, with the exclusion constraint per group, student and date range; indexes `group_enrolments (student_id, starts_on)`, `(group_id)` and `teaching_assignments (staff_id)` (research R14).
- [x] T012 Create `migrations/NNNN_timetables_slots.sql` with `timetables` and `timetable_slots`:
  - `timetables` per data-model.md `Timetable.kind`, `Timetable.label`, `Timetable.status`, `Timetable.effective_from`, `Timetable.effective_to` (`CHECK` required for `special`), `Timetable.based_on_id`, `Timetable.replaces_id`, `Timetable.publication_id`, `Timetable.closed_reason`, `Timetable.published_by`, `Timetable.published_at`, the partial exclusion over published versions of one kind and the partial unique index for one draft regular version per school;
  - `timetable_slots` per data-model.md `Timetable slot.timetable_id`, `Timetable slot.slot_key`, `Timetable slot.group_id`, `Timetable slot.weekday`, `Timetable slot.start_time`, `Timetable slot.end_time`, `Timetable slot.teacher_id`, `Timetable slot.room_id`, `Timetable slot.revision`, `Timetable slot.removed_at`, the three exclusion constraints `slots_group_excl`, `slots_room_excl`, `slots_teacher_excl` over `(timetable_id, weekday, <resource>, timerange)` and the partial unique `(school_id, timetable_id, slot_key)`;
  - the trigger `app.timetable_slots_guard()` refusing any insert, update or removal on a non-draft timetable; index `timetable_slots (timetable_id, weekday)`.
- [x] T013 Create `migrations/NNNN_sessions.sql` with `sessions` (always the dated class meetings; 001's sign-in table is `auth_sessions`):
  - fields per data-model.md `Session.group_id` (immutable), `Session.session_date`, `Session.start_time`, `Session.end_time`, `Session.teacher_id`, `Session.room_id`, `Session.source`, `Session.slot_key`, `Session.timetable_slot_id`, `Session.status`, `Session.overridden`, `Session.cancel_reason`, `Session.cancel_exception_id`, `Session.cancel_note`, `Session.locked_at`, `Session.taught_at`;
  - `UNIQUE (school_id, slot_key, session_date) WHERE slot_key IS NOT NULL`, `CHECK (status <> 'cancelled' OR cancel_reason IS NOT NULL)` and the three `DEFERRABLE INITIALLY DEFERRED` exclusion constraints over `(school_id, session_date, <resource>, timerange)` for active statuses;
  - the trigger `app.sessions_guard()` (research R7): a locked or taught session refuses changes to `group_id`, `session_date`, `start_time`, `end_time`, `room_id`, `teacher_id`, and its status cannot leave `taught`;
  - indexes `sessions (session_date)`, `(teacher_id, session_date)`, `(group_id, session_date)`.
- [x] T014 Create `migrations/NNNN_changes_publications.sql` with `session_changes` and `timetable_publications`:
  - `session_changes` per data-model.md `Session change.kind`, `Session change.session_id`, `Session change.after`, `Session change.reason` (3–500 characters), `Session change.status`, `Session change.publication_id`, `Session change.applied_before`;
  - `timetable_publications` per data-model.md `Timetable publication.kind`, `Timetable publication.timetable_id`, `Timetable publication.published_by`, `Timetable publication.published_at`, `Timetable publication.affected_from`, `Timetable publication.affected_to`, `Timetable publication.affected_group_ids`, `Timetable publication.affected_staff_ids`, `Timetable publication.summary`, `Timetable publication.materialised_until`, `Timetable publication.materialised_at`;
  - the deferred foreign keys `calendar_exceptions.publication_id`, `timetables.publication_id` and `session_changes.publication_id` to `timetable_publications`.
- [x] T015 Create `migrations/NNNN_timetable_functions.sql` with the functions of data-model.md "Functions and triggers" other than `app.desired_sessions`:
  - `app.lock_session(session_id, taught)` (the only locking mechanism: irreversible, `taught = true` also sets `Session.taught_at` and status `taught`);
  - the view `app.session_teacher_of_record` (`staff_id = sessions.teacher_id`, `source = 'regular'`, security invoker), which 004's migration replaces with `CREATE OR REPLACE`;
  - `app.next_teaching_day(after date)`;
  - `app.end_staff(staff_id, ends_on, reason)` ending the stint and its open assignments together, in one transaction;
  - `CREATE OR REPLACE FUNCTION app.student_ids_in_reach(membership_id uuid, p_on date)` **replacing 002's stub** (same signature and `SETOF uuid` result) with teaching-assignment reach: students on the roster on `on`, with `students.status = 'enrolled'`, of groups the membership's staff stint is assigned to on `on` (004 extends it with cover reach).
- [x] T016 Extend the tenant-isolation and unset-context harness for the 003 tables in `tests/access/tests/timetable_isolation.rs` (quickstart V22; constitution II): every 003 table returns nothing of the other school and zero rows with no request context; a composite foreign key from a Nour slot to a Sidr group is rejected by the database; `manbitna_app` cannot update a taught session through any path. Runs against the 001 harness `tests/access/src/lib.rs` **Built as:** the fixtures fill only the calendar tables (T034), so those five moved into `TENANT_TABLES`; the other ten stay in `TIMETABLE_TABLES` until T049, T064 and T090 seed them, and the suite writes its own rows for them into both schools (`access_tests::timetable::seed_both_schools`).

### Rules shared by every story (domain, ports, problems, strings)

- [x] T017 [P] Property and unit tests in `crates/domain/tests/calendar.rs` (FR-017, research R15): `week_order` for each weekend shape (Fri–Sat gives a Sunday start, Sat–Sun a Monday start, no weekend, three-day weekend), weekend days hidden unless a programme teaches them, `exclusive_end` (a range ending 14 March is stored as 15 March), and the effective-date rule (an effective date before today is refused; today is accepted) evaluated in the school timezone
- [x] T018 Implement `crates/domain/src/calendar.rs`: `week_order`, `teaching_days_for(programme, weekend_days)`, `exclusive_end`/`inclusive_end`, `check_effective_date(e, today)` returning `effective_date_in_past` (research R6), making T017 pass. Cites data-model.md `Programme.teaching_days` (NULL means every day except the weekend)
- [x] T019 Extend `crates/domain/src/policy.rs` with the 003 actions and their role defaults, with unit tests: calendar, programme, room, exception and timetable management (director and administrator); staff directory read and manage (office), staff record read (own record only for a teacher); group, roster and enrolment management (office) and roster read (assigned teacher, names only); draft read (office only); `contact_visibility` for staff phone numbers; session change and publish (office); schedule read (teacher own, student own, guardian linked child). No action reads a pay field (FR-007). The matrix is the access boundary stated in FR-021
- [x] T020 Add the cross-feature ports to `crates/domain/src/ports.rs` (the one file that holds them, created by 002 T002): declare `RegisterMarksPort::has_marks(session_id) -> bool` (003 stubs it as always false in T096; 004 replaces it) next to 002's `EnrolmentPort` (declared there by 002 T015 and implemented by 003 in T057), and add `teacher_reaches_group(person_id, group_id, on)` and `teacher_reaches_student(person_id, student_id, on)` to 001's `RelationshipProvider` trait (in `crates/domain/src/policy.rs`, 001 T060), wiring all three into the policy context
- [x] T021 Add the 003 problem types to `crates/app/src/http.rs` with Fluent titles and field errors: `effective_date_in_past` (422), `slot_clash` (409, with a `clashes` list; maps SQLSTATE `23P01`), `teacher_not_assigned`, `outside_teaching_days`, `stale_revision` (409), `timetable_stale` (409), `capacity_exceeded` (with `can_override`), `group_in_use`, `session_not_editable`, `session_has_marks`, `term_has_taught_sessions`, and the remaining codes of the `Problem.code` list in `contracts/openapi.yaml`: `teacher_inactive`, `draft_exists`, `not_a_draft`, `timetable_started`, `timetable_overlap`, `enrolment_overlap` and `publication_blocked`
- [x] T022 Add the foundational strings to `locales/ar.ftl` (source), `locales/fr.ftl` and `locales/en.ftl`: the problem titles of T021, the weekday names, the session status words (مجدولة, معدّلة, ملغاة), the empty states of every 003 list, and the shared dialog texts for reasons; re-run `tools/i18n-export` to regenerate `android/app/src/main/res/values-ar/strings.xml` and the `fr`/`en` files

**Checkpoint**: migrations apply cleanly on a database with 001 and 002 applied, the isolation suite is green, and `cargo test -p domain` passes.

---

## Phase 3: User Story 1 - Set up the school year, programmes and rooms (Priority: P1) 🎯 MVP

**Goal**: The administrator defines the academic year, terms, holidays and closures (as drafts), programmes with teaching days, and rooms, on web and Android.

**Independent Test**: quickstart V1 (run on a school without the 003 seed, see T034). Holidays can only be drafted here. Publishing a holiday and its effect on sessions (V2, US1 scenario 2) is checked end to end in US5, after US4 provides sessions and publishing (T091, T093).

### Tests for User Story 1 ⚠️

- [x] T023 [P] [US1] Access tests `tests/access/tests/calendar.rs` (FR-001–FR-003; data-model.md `Term.starts_on`, `Term.ends_on`, `Programme.name`, `Programme.teaching_days`, `Room.name`, `Calendar exception.starts_on`):
  - terms never overlap and lie inside the year;
  - moving a term's `ends_on` earlier with no session outside it is accepted (the `term_has_taught_sessions` refusal needs a group and a taught session, so it is tested in T066 once US3 and US4 exist);
  - programme names are unique among enabled programmes and a disabled programme takes no new groups;
  - the same room name on two campuses is allowed, twice on one campus is refused;
  - a draft exception cannot start before today;
  - every create, change, archive and discard writes one audit event with actor, time and reason where one is required;
  - a teacher reads the calendar, a guardian and a student get 403, an administrator of the other school gets nothing.
- [x] T024 [P] [US1] Playwright `tests/e2e/timetable/calendar.spec.ts` (V1, V23): on Sidr seeded without the 003 `scheduling` steps (T034), create the year, three terms, a holiday draft (the form asks for the last day), two programmes and four rooms as the Sidr administrator; the Friday slot offer is absent for full-time classes and Saturday is offered for Arabic; Sidr week starts on Sunday, Nour on Monday; RTL screenshots of the calendar tabs on the `desktop` and `phone` projects in both schools **Built as:** no `toHaveScreenshot` (009 research R8: app pages show live dates); RTL is asserted by direction, language and no horizontal scroll. The Friday and Saturday slot offers need the slot editor (US4), so US1 checks the programme days that drive them.
- [x] T025 [P] [US1] Android unit tests `android/app/src/test/java/com/manbitna/app/calendar/CalendarViewModelTest.kt`: years and terms, the exception draft, programme teaching days, rooms, and server problems shown from the localised title

### Implementation for User Story 1

- [x] T026 [P] [US1] Years and terms repository in `crates/db/src/calendar/years.rs` and `crates/db/src/calendar/terms.rs`: create, change, list; the term-inside-year check on save and the taught-session rule on shortening (its test is in T066) (data-model.md `Term.academic_year_id`, `Term.label`, `Academic year.label`), mapping the exclusion violation to a field error
- [x] T027 [P] [US1] Programmes and rooms repository in `crates/db/src/calendar/programmes.rs` and `crates/db/src/calendar/rooms.rs`: create, rename, set `Programme.teaching_days` (null means the school default), enable and disable (`Programme.enabled`), archive a room (`Room.archived_at`), campus only when the school has campuses (`Room.campus_id`)
- [x] T028 [P] [US1] Calendar exceptions repository in `crates/db/src/calendar/exceptions.rs`: draft, change and discard a holiday or closure for all programmes or one (`Calendar exception.kind`, `Calendar exception.label`, `Calendar exception.programme_id`, `Calendar exception.status`, `Calendar exception.reason`; the `draft → withdrawn` discard path). Publishing and withdrawing a published exception are added in US5
- [x] T029 [US1] Web calendar page `GET /s/{slug}/{role}/office/calendar` and the year, term, exception (draft, change and discard), programme and room forms of `contracts/web-routes.md` "Calendar and structure" in `crates/app/src/web/office/calendar.rs` (withdrawing a published exception is added in T100), with templates `crates/app/templates/office/calendar.html` and fragments in `crates/app/templates/office/calendar/` (components #18, #22, #24, #9 range, #4, #8, #10, #12, #35; last-covered-day entry via `domain::calendar::exclusive_end`)
- [x] T030 [US1] API operations `GET`/`POST /academic-years`, `PATCH /academic-years/{yearId}`, `POST /academic-years/{yearId}/terms`, `PATCH /terms/{termId}`, `GET`/`POST /programmes`, `PATCH /programmes/{programmeId}`, `GET`/`POST /rooms`, `PATCH /rooms/{roomId}`, `POST /rooms/{roomId}/archive`, `GET`/`POST /calendar-exceptions` and `PATCH /calendar-exceptions/{exceptionId}` per `contracts/openapi.yaml` in `crates/app/src/api/calendar.rs` **Built as:** `POST …/calendar-exceptions/{id}/withdraw` is not served until US5 (the web discard of a draft is `POST …/exceptions/{id}/discard`).
- [x] T031 [US1] Audit entries for year, term, programme, room and exception changes through `crates/db/src/audit.rs` in `crates/db/src/calendar/` and the handlers of T029 and T030 (research R16), making the T023 audit assertions pass
- [x] T032 [US1] Android calendar screens (years and terms, holidays and closures with draft, programmes with teaching days, rooms) in `android/app/src/main/java/com/manbitna/app/calendar/`, thin forms and lists over the generated client with no rule re-implemented
- [x] T033 [US1] Strings for the calendar pages and Android screens in `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl`; re-run `tools/i18n-export`
- [x] T034 [US1] Extend `tools/seed` with the calendar fixtures in `tools/seed/src/scheduling/calendar.rs` (registered in `tools/seed/src/main.rs`): Sidr (Fri–Sat weekend, Africa/Algiers) with one academic year, three terms, a five-day holiday as a **draft** exception dated in the future (publishing needs US5, so V2 publishes it), programmes full-time (default days), Arabic (Saturday and Monday) and Qur'an circle (Wednesday and Saturday), rooms غرفة ١–٣ and قاعة القرآن; Nour (Sat–Sun, Europe/Paris) with two terms and one programme. Dates relative to the seed day. All 003 seed files are one step group, `scheduling`, which `seed fixtures --skip scheduling` leaves out, so V1 can build the calendar from nothing

**Checkpoint**: V1 passes on both clients; the calendar is available when creating groups and slots.

---

## Phase 4: User Story 2 - Maintain the staff directory (Priority: P1)

**Goal**: A directory of regular, occasional and external staff with dates, roles, availability and a permission-gated phone number, and no pay data.

**Independent Test**: quickstart V3, V4 (the warning part runs in US4) and V5 (the session parts run in US4 and US6: the sessions after the end date appear as `teacher_ended` once sessions exist).

### Tests for User Story 2 ⚠️

- [x] T035 [P] [US2] Access tests `tests/access/tests/staff.rs` (FR-004–FR-007; data-model.md `Staff member.kind`, `Staff member.ends_on`, `Staff member.ended_reason`, `Staff availability.start_time`, `Staff availability.end_time`): **Built as:** `tests/access/tests/staff.rs`, 12 tests against the real migrations and the staff fixtures: the policy matrix, the phone number (director, administrator without the grant, the person themselves, a colleague), 002's number change with its history, the stint rules, an end that ends assignments and counts sessions, the start correction, availability and the audit trail. The sessions parts of V5 (`teacher_ended`) are T106's.
  - the directory matrix of research R8: office reads and manages, a teacher reads only their own record and gets 403 on a colleague, students and guardians get 403;
  - a phone number appears in no page or API response without `contact_visibility`, appears with it, and always appears on the person's own record (via 002's `app.reveal_contact_number`); list queries and exports never join it;
  - `occasional` and `external` stints require an end date;
  - two stints of one person cannot overlap and a returning person gets a new row;
  - ending a stint from E ends the person's open assignments on E in the same transaction (the `teacher_ended` report of sessions on or after E, and the earlier sessions keeping the name, need sessions and are tested in T106);
  - availability windows of one weekday cannot overlap and replacing the set marks old windows removed;
  - `app.end_staff` rejects an end date before today (`effective_date_in_past`); that a teacher is not offered for new slots after the end date is tested in T065;
  - create, change, end and availability changes each write an audit event.
- [x] T036 [P] [US2] Contract test `tests/access/tests/no_pay_fields.rs` (FR-007, research R8): no 003 response schema in `specs/003-staff-groups-timetable/contracts/openapi.yaml` and no rendered 003 page contains a compensation, salary or pay field, and the staff phone number appears only inside the permission-gated block **Built as:** source-level: the schemas of `openapi.yaml`, the 0015 to 0022 and 0024 migrations, the 003 templates (the number only inside the gate of `staff_detail.html` and `teacher_me.html`) and the repository's queries are scanned; the rendered pages are asserted in `staff.spec.ts` (T038).
- [x] T037 [P] [US2] Unit tests in `crates/domain/src/staff.rs` (`#[cfg(test)]`): active on a date (half-open, `ends_on` exclusive), availability containment, kind and end-date rules
- [x] T038 [P] [US2] Playwright `tests/e2e/timetable/staff.spec.ts` (V3, V5): three teachers with availability and a phone number each, the directory with and without `contact_visibility`, Arabic search with normalisation, the end dialog requiring a reason and showing how many future sessions need a teacher, RTL screenshots in both schools **Built as:** no `toHaveScreenshot` (009 research R8: app pages show live dates); RTL is asserted by direction, language and no horizontal scroll, in both schools. The staff it changes it creates itself, under the `staff` lock. The directory's search is a plain GET form (htmx is not loaded by any page yet), and the htmx fragment of the same route is asserted by request.
- [x] T039 [P] [US2] Android unit tests `android/app/src/test/java/com/manbitna/app/staff/StaffViewModelTest.kt`: the phone block is shown only when the API returns it; the availability editor sends the full weekly set

### Implementation for User Story 2

- [x] T040 [US2] Domain rules in `crates/domain/src/staff.rs`: `active_on`, `within_availability`, stint validation (data-model.md `Staff member.starts_on`, `Staff member.ends_on`, `Staff member.kind`; `Staff availability.weekday`), making T037 pass
- [x] T041 [US2] Staff repository in `crates/db/src/staff/directory.rs` and `crates/db/src/staff/stints.rs`: list with Arabic search through `Person.name_search` (001) and filters for kind and active-on date, create from an existing or new person (`crates/db/src/persons.rs` from 001), change title and kind (data-model.md `Staff member.title`, `Staff member.person_id`), end through `app.end_staff` with `Staff member.ended_reason`; each row carries the person's active 001 roles (from `memberships`) and the current groups (from `teaching_assignments`); the list never selects a phone number **Built as:** the start of a stint in the future can be corrected (contract `StaffUpdate`, research R6), which 0017's column grants did not allow: migration `0024_staff_start_correction.sql` grants `UPDATE (starts_on)` and adds a guard trigger that refuses a start that has begun or a new start in the past. Also `directory::of_person` (the teacher's own stint) and `current_groups`.
- [x] T042 [P] [US2] Availability repository in `crates/db/src/staff/availability.rs`: replace the weekly set in one statement (data-model.md `Staff availability.weekday`, `Staff availability.start_time`, `Staff availability.end_time`, `Staff availability.removed_at`)
- [x] T043 [P] [US2] Staff phone number in `crates/db/src/staff/contact.rs`: set through 002's `db::numbers::change_number` and `domain::phone` (the old number stays in history) for a holder of `contact_visibility`, read only through `app.reveal_contact_number(person_id, on)` (no 003 contact table)
- [x] T044 [US2] Web pages in `crates/app/src/web/office/staff.rs` with templates `crates/app/templates/office/staff.html`, `staff_detail.html` and `staff_new.html`: the directory, the htmx search fragment, new, change, end (reason dialog), availability grid, contact form; and the teacher's own record `GET /s/{slug}/teacher/me` in `crates/app/src/web/teacher/me.rs` (components #31, #7, #24, #4, #8, #9, #30, #22, #35, #33) **Built as:** the teacher's own record is `GET /s/{slug}/{role}/me`, served for `teacher` only (every web route carries `{role}`, which `Auth` reads); a teacher's `…/teacher/office/staff…` is a 403. Templates: `office/staff.html`, `office/staff/_rows.html`, `office/staff_new.html`, `office/staff_detail.html`, `schedule/teacher_me.html`. The end dialog is a dialog with a date field, not the shared `dialog` macro (which has no extra field).
- [x] T045 [US2] API operations (`StaffSummary` and `StaffDetail` carry `roles` and, in the list, `current_groups`) `GET`/`POST /staff`, `GET`/`PATCH /staff/{staffId}`, `POST /staff/{staffId}/end`, `PUT /staff/{staffId}/availability`, `PUT /staff/{staffId}/contact` and `GET /my/staff` in `crates/app/src/api/staff.rs`; the phone block is returned only when the policy allows it **Built as:** `GET /staff/free` is not served here: it reads the schedule (`app.session_teacher_of_record`, `db::timetable::free_teachers`) and is T080 and T086's. A stint overlapping another answers 422 `validation_failed` on `starts_on` (the contract lists 409 without a code).
- [x] T046 [US2] Audit entries for staff create, change, end, availability and contact changes in `crates/db/src/staff/` (research R16), making the T035 audit assertions pass
- [x] T047 [US2] Android staff screens (directory with Arabic search, detail with availability editor and the phone number only when returned, add and end, and the teacher's own record from `GET /my/staff`) in `android/app/src/main/java/com/manbitna/app/staff/`
- [x] T048 [US2] Strings for staff pages and screens in `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl`; re-run `tools/i18n-export`
- [x] T049 [US2] Extend `tools/seed` with the staff fixtures in `tools/seed/src/scheduling/staff.rs`: Amina (regular), a second regular teacher without `contact_visibility`, the morning teacher (available Sunday–Tuesday mornings), the leaving teacher (end date set), an afternoon teacher (13:00–17:00), Yusuf (occasional, with an end date), an external substitute with no account, each with a phone number written through 002's number change; Yusuf as a regular teacher at Nour **Built as:** Sidr: Amina, Hind (regular, no account), Khaled (Sunday to Tuesday 08:00-12:00), Nadia (ends in 35 days), Said (13:00-17:00), Yusuf (occasional, to +60 days) and Rachida (external, no account); Nour: Yusuf (regular). Numbers are rows of `contact_numbers` written as 002's number change writes them. `staff` and `staff_availability` moved from `TIMETABLE_TABLES` to `TENANT_TABLES`, and the isolation helper uses the seeded stint. The fixtures' numbers are registered from 2025-09-01; 002's `students_functions` test that gave Amina a number now updates the fixture's, and uses Salma for "a person with no number".

**Checkpoint**: the directory works with and without `contact_visibility`; ending a stint ends assignments.

---

## Phase 5: User Story 3 - Create groups and place students in them (Priority: P1)

**Goal**: Groups with teachers and effective-dated memberships, capacity warnings, transfer from a date, and teacher reach from assignments.

**Independent Test**: quickstart V6, V7.

### Tests for User Story 3 ⚠️

- [x] T050 [P] [US3] Access tests `tests/access/tests/groups.rs` (FR-008–FR-010, SC-004; data-model.md `Group.capacity`, `Group.programme_id`, `Group.term_id`, `Group.label`, `Group.archived_at`): **Built as:** `tests/access/tests/groups.rs` (15 tests, against the T064 fixtures and groups of its own); the `group_in_use` refusal is proved there with a session inserted by the owner (the table exists), and T066 repeats it with sessions generated by a publish. 002's `end_enrolments_for_student` is tested through the `EnrolmentPort`.
  - a student can hold several memberships and the same student cannot overlap in one group (data-model.md `Group enrolment.starts_on`, `Group enrolment.ends_on`);
  - the 11th add to a group of capacity 10 is refused with `capacity_exceeded`, accepted with a reason that is stored (`Group enrolment.capacity_override_reason`);
  - transfer ends the old row at E and creates the new one from E with `Group enrolment.transferred_from_id`, in one transaction, and past rosters are unchanged;
  - a past enrolment start, end, assignment end or transfer date is refused with `effective_date_in_past` (V7);
  - 002's withdrawal ends every open enrolment at `max(effective_on, today)` and an enrolment not yet started is ended at its own start;
  - `programme_id` and `term_id` cannot change after creation, a disabled programme takes no new groups, a duplicate label in a term and programme is refused;
  - a group with no sessions can be archived (the `group_in_use` refusal needs sessions and is tested in T066, US4);
  - the roster on date D lists only students whose 002 status is `enrolled`;
  - every create, end, transfer and capacity override writes an audit event with its reason.
- [x] T051 [P] [US3] Negative-access tests `tests/access/tests/teacher_reach.rs` (constitution III, FR-021; data-model.md `Teaching assignment.starts_on`, `Teaching assignment.ends_on`): a teacher reads the roster of an assigned group only, names only; a teacher of group A is refused group B's roster; an ended assignment removes reach on the same day; `teacher_reaches_group` and `teacher_reaches_student` are evaluated against the date asked; the stub `app.student_ids_in_reach` of 002 is replaced and now follows assignments; Amina sees her groups as a teacher and her child as a guardian, never mixed **Built as:** `tests/access/tests/teacher_reach.rs` (5 tests) over `db::relationships::Family` (the policy's provider) and `app.student_ids_in_reach`, which migration 0022 had already replaced. The fixtures now give teachers real reach, so 002's suites that reason about exactly the reach they give call `access_tests::reach::clear_fixture_reach` first (one helper, ten tests).
- [x] T052 [P] [US3] Unit tests in `crates/domain/src/groups.rs` (`#[cfg(test)]`): capacity check on the roster at the start date, transfer date rules, roster-as-of-date **Built as:** 9 unit tests in `crates/domain/src/groups.rs`; also the reason and capacity input rules.
- [x] T053 [P] [US3] Playwright `tests/e2e/timetable/groups.spec.ts` (V6, V7): add a student to an Arabic group and a Qur'an circle, transfer next month, over-fill and confirm with a reason, roster date change over htmx, RTL screenshots in both schools **Built as:** `tests/e2e/timetable/groups.spec.ts` (V6, V7 and the teacher's pages, desktop and phone); no `toHaveScreenshot` (009 R8), RTL by structure in both schools; it makes groups of its own, takes the `groups` lock and archives them at the end. `tests/e2e/students/directory.spec.ts` now expects the second teacher's twelve students (she teaches «الثانية ب»).
- [x] T054 [P] [US3] Android unit tests `android/app/src/test/java/com/manbitna/app/groups/GroupsViewModelTest.kt`: capacity warning then override with a reason, transfer, roster by date

### Implementation for User Story 3

- [x] T055 [US3] Domain rules in `crates/domain/src/groups.rs`: capacity, transfer and roster-as-of rules (data-model.md `Group.capacity`, `Group enrolment.starts_on`, `Group enrolment.ends_on`), making T052 pass **Built as:** `crates/domain/src/groups.rs`: `check_capacity`, `override_reason`, `check_transfer`, `withdrawal_end`, `end_for`, `covers`, `roster_size`, `overlaps`, `reason`, `capacity`.
- [x] T056 [US3] Groups and assignments repository in `crates/db/src/groups.rs`: create (`Group.programme_id`, `Group.term_id`, `Group.label`, `Group.capacity`), change label and capacity, archive refused with `group_in_use` while sessions other than `withdrawn` exist on or after today (`Group.archived_at`; the check runs here and returns no sessions until US4, whose test T066 proves the refusal), assign and end teachers (`Teaching assignment.staff_id`, `Teaching assignment.starts_on`, `Teaching assignment.ends_on`, `Teaching assignment.ended_reason`; the stint must be active on `starts_on`) **Built as:** `crates/db/src/groups.rs` (one file for T056, T057 and T061): `create`, `update`, `archive` (the `group_in_use` check reads `sessions`, so it is real now, not a stub), `assign`, `end_assignment`; a staff id or a programme or term that is not the school's is a reference error (the triggers would answer `teacher_inactive` and "disabled").
- [x] T057 [US3] Enrolments repository in `crates/db/src/groups.rs`: add with the capacity check inside one statement (`capacity_exceeded` then override), end, `transfer`, `end_enrolments_for_student(student_id, effective_on, reason)` and `enrolments_for_student`, as the single writer of `group_enrolments` (data-model.md `Group enrolment.student_id`, `Group enrolment.ended_reason`, `Group enrolment.transferred_from_id`, `Group enrolment.capacity_override_reason`); implement 002's `EnrolmentPort` (in `crates/domain/src/ports.rs`) against these in `crates/db/src/groups.rs` and wire it in `crates/app/src/lib.rs` in place of 002's no-op `NoEnrolments` **Built as:** `add` locks the group row, then counts the roster on the start date and inserts in one statement; `transfer` inserts the new membership first (so a refusal leaves the old one open) then ends the old one at `E`; `end_enrolments_for_student` returns the memberships ended and audits each; `db::groups::Enrolments::new(&request)` implements the port over the request's transaction and `crate::Enrolments<'r, 'c>` replaces `NoEnrolments` in `crates/app/src/lib.rs` (the 002 record API reads the groups through it). `NoEnrolments` stays in `domain::ports` as the documented no-op. 002's withdrawal endpoint (its T110) is not in the repository yet: it calls `Enrolments::new(&request).end_enrolments_for_student(..)` when it lands.
- [x] T058 [P] [US3] Teacher reach in `crates/db/src/relationships/teacher.rs`: `teacher_reaches_group` and `teacher_reaches_student` (the teacher side of 001's `RelationshipProvider`), evaluated at read time against the date asked, making T051 pass **Built as:** `crates/db/src/relationships/teacher.rs` (`reaches_group`, `reaches_student`), exposed as the teacher methods of `db::relationships::Family`; a staff stint, an assignment and a membership each count only if they cover the date asked.
- [x] T059 [US3] Web pages in `crates/app/src/web/office/groups.rs` with templates `crates/app/templates/office/groups.html`, `group.html`, `enrolment_transfer.html` and `student_groups.html`: group list with count against capacity, group page (teachers with dates, roster as of a date, history), create, archive, assign and end teacher, add student with the capacity warning banner, end membership, transfer, and `GET .../office/students/{studentId}/groups`; and the teacher's `GET /s/{slug}/teacher/groups` and `…/groups/{id}` roster (names only) in `crates/app/src/web/teacher/groups.rs` **Built as:** `crates/app/src/groups.rs` holds the rules both surfaces share; pages in `web/office/groups.rs` (list with filters and create, group page with the roster-by-date htmx fragment, add with the capacity banner, end and transfer forms, `office/enrolments/transfer`, `office/students/{id}/groups`, a Groups tab on the student record) and `web/teacher/groups.rs`; templates `office/groups.html`, `group.html`, `groups/_roster.html`, `enrolment_transfer.html`, `student_groups.html`, `schedule/teacher_groups.html`, `teacher_group.html`.
- [x] T060 [US3] API operations `GET`/`POST /groups`, `GET`/`PATCH /groups/{groupId}`, `POST /groups/{groupId}/archive`, `GET`/`POST /groups/{groupId}/teachers`, `POST /teaching-assignments/{assignmentId}/end`, `GET`/`POST /groups/{groupId}/enrolments`, `POST /group-enrolments/{enrolmentId}/end`, `POST /group-enrolments/transfer`, `GET /groups/{groupId}/roster` and `GET /students/{studentId}/enrolments` in `crates/app/src/api/groups.rs` **Built as:** `crates/app/src/api/groups.rs`; a teacher lists the groups they teach and reads a roster only while an assignment covers the date asked; the override reason is the office's. `crates/app/tests/groups_us3.rs` (4 tests) runs the API and the pages over HTTP.
- [x] T061 [US3] Audit entries for group, assignment, enrolment, transfer and capacity-override changes in `crates/db/src/groups.rs` (research R16), making the T050 audit assertions pass **Built as:** `group.created`, `group.updated`, `group.archived`, `teaching_assignment.created` and `.ended`, `group_enrolment.created`, `.ended`, `.transferred` and `.capacity_overridden` (`db::groups::actions`); the reason is required for the archive, the end, the transfer and the override (`audit::REASON_REQUIRED`).
- [x] T062 [US3] Android group screens (list, detail with teachers, roster by date and history, add student, end membership, transfer) and the teacher's own group rosters in `android/app/src/main/java/com/manbitna/app/groups/`
- [x] T063 [US3] Strings for group pages and screens in `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl`; re-run `tools/i18n-export` **Built as:** `groups-*` keys and `students-tab-groups` in the three catalogs; `capacity` and `group` joined the i18n catalogue test's standard arguments.
- [x] T064 [US3] Extend `tools/seed` with the group fixtures in `tools/seed/src/scheduling/groups.rs`: the five Sidr groups «الأولى أ» (Amina, 25 students), «الثانية ب» (the second teacher, 12 students including سلمى), «الثالثة أ» (Amina, 10), «العربية للمبتدئين» (8) and «حلقة القرآن» (8), built from 002's 32 active Sidr students (creates no students), with teaching assignments and enrolments from today; two Nour groups with Yusuf as regular teacher **Built as:** `tools/seed/src/scheduling/groups.rs`: the second teacher's staff stint (Hala, 002's `teacher2`), then the five Sidr groups (capacities 30, 15, 10, 12 and 12: «الثالثة أ» is full) and two Nour groups, assignments and memberships from today. The students overlap across groups on purpose (FR-010). `groups`, `teaching_assignments` and `group_enrolments` moved from `TIMETABLE_TABLES` to `TENANT_TABLES`.

**Checkpoint**: rosters change from a date forward only; teacher reach follows assignments.

---

## Phase 6: User Story 4 - Draft, check and publish the weekly timetable (Priority: P1)

**Goal**: Versioned weekly timetables (regular and special), database-enforced clash blocking, warnings, preview, publish with chunked session generation, on web (forms plus one island) and Android (phone editor).

**Independent Test**: quickstart V4, V8–V12, V14, V16, V17, V24, V26.

### Tests for User Story 4 ⚠️

- [x] T065 [P] [US4] SQL and access tests `tests/access/tests/timetable_constraints.rs` (FR-011, FR-012, V8–V10, V26; data-model.md `Timetable slot.start_time`, `Timetable slot.end_time`, `Timetable slot.revision`, `Timetable slot.teacher_id`, `Timetable slot.weekday`):
  - the three slot exclusion constraints refuse a group, room and teacher booked twice, naming the clash, and 09:00 after 09:00 is accepted;
  - the same three constraints on sessions, deferred, accept a swap of two sessions' times in one statement;
  - a teacher whose stint has ended on or before the timetable's `effective_from` is refused with `teacher_inactive` and is not offered for new slots (US2);
  - `teacher_not_assigned`, `outside_teaching_days`, and the warnings `teacher_outside_availability`, `student_overlap` (count) and no-teacher or no-room, which never block;
  - an edit of a non-draft timetable's slot is refused by the trigger; one draft regular version at a time; `special` requires `effective_to`; published versions of one kind never overlap;
  - a stale `revision` answers `stale_revision`, and a slot edit during a publish is refused.
- [x] T066 [P] [US4] SQL tests `tests/access/tests/reconcile.rs` (FR-016, FR-017, R4, V14, V16, V17, V24; data-model.md `Timetable.effective_from`, `Timetable.effective_to`, `Timetable publication.materialised_until`):
  - the same generation message twice and a consumer killed halfway plus the catch-up leave identical rows with no duplicates;
  - regular → special → regular resumes unchanged, sessions of unchanged slots keep their ids;
  - publishing from next week leaves last week and a session locked as `taught` through `app.lock_session` unchanged, still pointing at the original group and teacher;
  - a special timetable across a daylight-saving change in Nour (Europe/Paris) keeps 08:00 local on both sides;
  - `group_in_use`: archiving a group that has sessions on or after today is refused, and succeeds once the group's sessions are `withdrawn` (US3 T056);
  - `term_has_taught_sessions`: moving a term's `ends_on` earlier is refused when a session locked as `taught` through `app.lock_session` would fall outside it, and accepted otherwise (US1 T026, research R12);
  - the daily catch-up reconciles one 14-day window per message and re-sends the remainder, so no message touches more than ~300 rows (R4);
  - publish with `effective_from` before today refuses `effective_date_in_past`; publish of a stale preview answers `timetable_stale`; withdrawing an unstarted regular version reopens its predecessor.
- [x] T067 [P] [US4] Differential test `tests/access/tests/desired_sessions_diff.rs`: `app.desired_sessions` equals the pure Rust reference in `crates/domain/src/timetable.rs` over generated timetables (regular, special, terms, holidays, weekends)
- [x] T068 [P] [US4] Preview test `tests/access/tests/timetable_preview.rs` (FR-013, V12; data-model.md `Timetable publication.summary`): the slot diff by `slot_key`, affected teachers and groups, counts of students and guardians (002 `guardian_links`, half-open), session counts, blocking items and warnings; the preview and the apply share one query path; the stored publication holds ids and counts, not person lists
- [x] T069 [P] [US4] Negative-access suite start in `tests/access/tests/timetable.rs` (constitution III, V11, V21 draft part): a teacher, student and guardian get 403 on every draft URL and API path and see the currently published timetable; the same against the other school
- [x] T070 [P] [US4] Job tests `tests/access/tests/timetable_jobs.rs` (R4, R17): the `timetable.materialise` handler enters through `app.begin_job(school_id)` for one school per message, a retried message is harmless, a publish sends at most 8 messages per 16-week term, `timetable.catch_up` enqueues one message per `app.active_school_ids()` in one batch and does no reconcile work itself, and the consumer of a catch-up message reconciles only its first 14-day window and re-sends the rest of the range as one follow-up message Lives in `tests/access/tests/timetable_jobs.rs` as written: `tests/access` takes `app` as a dev-dependency for it.
- [x] T071 [P] [US4] Playwright `tests/e2e/timetable/editor.spec.ts` (V8–V12, V26): the day-by-day editor without JavaScript and on the `phone` project (day tabs, slot sheet, clash message naming what is booked, "assign this teacher and continue"), the preview, publish and the generation progress banner polled every 5 seconds; RTL screenshots of the editor, day list and preview in both schools (done; as a structure, text and role spec: by the lead's rule, 009 research R8, no `toHaveScreenshot` on app pages, since they show live dates; RTL is asserted by direction, language and no horizontal scroll)
- [x] T072 [P] [US4] Playwright `tests/e2e/timetable/grid-island.spec.ts` (R10): drag and resize snap to 5 minutes, Arrow and Shift+Arrow with the `aria-live` announcement, a clash shows a toast and the slot returns, the island loads only on the editor page, `timetable-grid.js` is at most 4 KB compressed and the page at most 30 KB compressed JavaScript (done; measured by the spec and by `tokens budget`: `timetable-grid.js` 2.3 KB and the editor page 24.2 KB compressed, htmx included; no pixel comparison, see T071)
- [x] T073 [P] [US4] Android tests `android/app/src/test/java/com/manbitna/app/timetable/TimetableEditorViewModelTest.kt` and `android/app/src/androidTest/java/com/manbitna/app/timetable/TimetableEditorScreenTest.kt`: day tabs from the school's first teaching day, the slot sheet, inline server problems from the localised `title` and `errors`, clone as special, preview and publish with progress (also mirrored on JVM in `TimetableEditorScreenRobolectricTest.kt`)

### Implementation for User Story 4

- [x] T074 [US4] Domain rules and the pure reference in `crates/domain/src/timetable.rs`: slot validation, clash and warning types, student-overlap detection, governing version for a date, and the reference of the desired-session rule (special covering the date, else regular; term and exception handling), making T067 comparable
- [x] T075 [US4] Create `migrations/NNNN_desired_sessions.sql` with `app.desired_sessions(from date, to date)` (`STABLE`, security invoker; research R4): governing version per date, slots on that weekday for groups whose term contains the date, desired status `cancelled` with reason `holiday` or `closure` when a published exception covers the date and programme (data-model.md `Session.status`, `Session.cancel_reason`, `Calendar exception.status`)
- [x] T076 [US4] Slot repository in `crates/db/src/timetable/slots.rs`: create, update (with `revision`) and remove in one statement with validation, write and warnings together; `FOR SHARE` on the timetable row; `23P01` mapped to `slot_clash` with the clashing rows fetched only on failure (data-model.md `Timetable slot.group_id`, `Timetable slot.slot_key`, `Timetable slot.weekday`, `Timetable slot.start_time`, `Timetable slot.end_time`, `Timetable slot.teacher_id`, `Timetable slot.room_id`, `Timetable slot.revision`, `Timetable slot.removed_at`)
- [x] T077 [US4] Versions repository in `crates/db/src/timetable/versions.rs` and `crates/db/src/timetable/clone.rs`: list, create blank or `clone_timetable` in one `INSERT … SELECT` keeping `slot_key`, change label and dates, discard, withdraw an unstarted version with a reason and reopen its predecessor (data-model.md `Timetable.kind`, `Timetable.label`, `Timetable.status`, `Timetable.effective_from`, `Timetable.effective_to`, `Timetable.based_on_id`, `Timetable.replaces_id`, `Timetable.closed_reason`; `effective_from` is never before today)
- [x] T078 [US4] Check and preview in `crates/db/src/timetable/check.rs` and `crates/db/src/timetable/preview.rs`: the full warning list (availability, student overlaps, no teacher, a teacher whose employment ends inside the period, a group whose term ends inside the period (`group_term_ends`), `outside_teaching_days` after a weekend change) and the publish preview through `app.desired_sessions` in dry run (research R9)
- [x] T079 [US4] Reconcile and publish in `crates/db/src/timetable/reconcile.rs` and `crates/db/src/timetable/publish.rs`: `reconcile_window` as the two idempotent statements (upsert on `(school_id, slot_key, session_date)` touching only editable sessions and unpinned fields; withdraw no-longer-desired editable rows), `publish` with `FOR UPDATE`, the `timetable_stale` check, the synchronous first 14 days, one queue message per further 14-day window to the end of the affected terms, and the publication row (data-model.md `Timetable publication.kind`, `Timetable publication.timetable_id`, `Timetable publication.affected_from`, `Timetable publication.affected_to`, `Timetable publication.affected_group_ids`, `Timetable publication.affected_staff_ids`, `Timetable publication.summary`, `Timetable publication.materialised_until`, `Timetable publication.materialised_at`, `Timetable.publication_id`; `Session.source`, `Session.slot_key`, `Session.timetable_slot_id`)
- [x] T080 [P] [US4] Audience and free teachers in `crates/db/src/timetable/audience.rs` and `crates/db/src/timetable/free.rs`: `publication_audience` for 005 and `free_teachers` for 004 (`GET /staff/free`, teachers active and free at a time, reading `app.session_teacher_of_record`)
- [x] T081 [US4] Job port and consumers: the `TimetableJobs` port in `crates/app/src/jobs.rs` (publish sends through it), the Workers implementation and the `timetable.materialise` consumer in `crates/worker/src/queue.rs` (enters via `app.begin_job(school_id)`, runs `reconcile_window` for the one 14-day window in the message and, when the message is a catch-up for a longer range, re-sends the remainder as one follow-up message; records the summary counts in the audit), and the same consumer running in-process in `crates/devserver/src/main.rs` so generation completes locally
- [x] T082 [US4] Register the daily job `timetable.catch_up` in the dispatch table of `crates/worker/src/schedule.rs` (the 02:00 UTC tick of the single `*/10 * * * *` trigger; lists schools with `app.active_school_ids()` and sends one batch to `TIMETABLE_QUEUE`; **no cron trigger added**), and the matching dev trigger in `crates/devserver/src/main.rs`
- [x] T083 [US4] Week-grid component and styles: `crates/app/templates/components/week_grid.html` (`ui::week_grid`, a column per teaching day in the school's week order, RTL logical start and end, bidi-isolated times and rooms, clash and warning marks with an icon and a word) and `static/css/components/schedule.css` (bundled into `static/css/components.css` by `tools/tokens build`)
- [x] T084 [US4] The editor island `static/js/timetable-grid.js` (at most 4 KB compressed): pointer drag and bottom-edge resize snapping to 5 minutes, Arrow and Shift+Arrow with an `aria-live` region; each gesture sends the same request as the form with the slot's `revision`; it holds no timetable rules and loads only on the editor page
- [x] T085 [US4] Web pages in `crates/app/src/web/office/timetable.rs` with templates `crates/app/templates/office/timetables.html`, `timetable_editor.html`, `timetable_day.html`, `publish_preview.html` and `publications.html`: versions list, create (blank or cloned, regular or special with its last covered day), editor with the day fragment and warnings banner, add, change, remove slot, discard, publish preview, publish with the progress banner, withdraw, publication history and `GET …/office/publications/{id}` polled every 5 seconds (components #13, #18, #22, #24, #25, #31, #33, #34, #35, #36, #40; slot times use the `time` field of web-routes.md "Conventions", #4 `kind="time"` once 009 adds it)
- [x] T086 [US4] API operations `GET`/`POST /timetables`, `GET`/`PATCH /timetables/{timetableId}`, `POST /timetables/{timetableId}/discard`, `POST /timetables/{timetableId}/withdraw`, `POST /timetables/{timetableId}/slots`, `PATCH /timetable-slots/{slotId}`, `POST /timetable-slots/{slotId}/remove`, `GET /timetables/{timetableId}/check`, `POST /timetables/{timetableId}/publish-preview`, `POST /timetables/{timetableId}/publish`, `GET /staff/free`, `GET /publications` and `GET /publications/{publicationId}` in `crates/app/src/api/timetable.rs`
- [x] T087 [US4] Audit entries for timetable create-from-clone, discard, publish and withdraw, including who published which version and what changed, in `crates/db/src/timetable/` (research R16: slot edits in a draft are not audited one by one), making the audit assertions of T066 pass
- [x] T088 [US4] Android timetable screens in `android/app/src/main/java/com/manbitna/app/timetable/`: versions list, the phone editor (day tabs, time-ordered list with gaps, slot bottom sheet with 5-minute steps), clone and create special timetable, check and warnings, publish preview and publish with the generation progress, the read-only week grid on tablets (≥ 600 dp); no drag or resize on phones
- [x] T089 [US4] Strings for the timetable pages and screens (editor, warnings, preview, publication progress) in `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl`; re-run `tools/i18n-export`
- [x] T090 [US4] Extend `tools/seed` with the timetable fixtures in `tools/seed/src/scheduling/timetable.rs`: Sidr's one published regular timetable and no draft (published through `db::timetable::publish`; Amina's 08:00 and 10:00 slots, the second teacher's 08:00 session, Arabic Saturday and Monday, Qur'an Wednesday and Saturday), Nour's regular timetable (the first group four times a day, Monday–Friday) and its published special timetable across the next daylight-saving change of Europe/Paris after the seed day (late March or late October, so the `effective_from >= today` rule holds on any seed day) **Built as:** `tools/seed/src/scheduling/timetable.rs`, published through `db::timetable::{versions, slots, publish}` as the director (a short-lived session row for `app.begin_request`, `SET LOCAL ROLE manbitna_app` so row-level security scopes it like a request), then every term window by `reconcile_window`. Sidr: Sunday to Thursday for the full-time groups (الأولى أ and الثالثة أ with أمينة at 08:00 and 10:00 in غرفة ١, الثانية ب with هالة at 08:00 in غرفة ٢), Arabic Saturday 10:00 and Monday 16:00, the Qur'an circle Wednesday and Saturday 14:00. Nour: the first group four times a day Monday to Friday and a published special timetable of two a day for the week around the next Europe/Paris daylight-saving change; Nour's first term is stretched to two weeks past that change (`calendar::load`) so the group is in a term that holds it. It is the `seed::Options { timetable: true }` step, which `seed fixtures` and the devserver ask for; `seed::fixtures()` (the access suites' `TestDb`) still loads an empty timetable, so the access suites that build their own timetables are untouched. The e2e suites that read or archive fixture groups were run against it (see the report of this pass).

**Checkpoint**: V8–V12, V14, V16, V17, V24 and V26 pass; the office can draft, check, preview and publish on both clients (MVP complete with US1–US4).

---

## Phase 7: User Story 5 - Handle one-off changes, holidays and cancellations (Priority: P2)

**Goal**: Draft room, time, teacher, cancel, restore and add changes, holidays and closures, and publish any mix on its own; cancelled sessions leave expected attendance; the past is never altered.

**Independent Test**: quickstart V2, V13, V15.

### Tests for User Story 5 ⚠️

- [x] T091 [P] [US5] Access tests `tests/access/tests/session_changes.rs` (FR-014–FR-016, SC-002; data-model.md `Session change.after`, `Session change.reason`, `Session change.status`, `Session.overridden`, `Session.cancel_reason`): **Built as:** `tests/access/tests/session_changes.rs` (8 tests: pin and later regular timetable, cancel/reconcile/restore/reinstate, reasons and `not started`, clash at publish with nothing half applied, taught/locked and the trigger, the port with a fake that says yes, the holiday and its withdrawal, the publication and the audit events); the shared week is `access_tests::timetable::published_sidr_week`.
  - a published room change pins only `room` (`overridden`), the next Wednesday shows the usual room, and a later regular timetable that moves other fields leaves the pin alone;
  - a cancel sets `cancelled` with reason `office`, is excluded from expected attendance and from the missing-register count, and is never resurrected by reconcile; restore and reinstate clear only a cancel of the reason given;
  - a reason of fewer than 3 or more than 500 characters is refused; a time change needs a session dated today or later that has not started; a teacher change needs a staff member active on that date;
  - a clash at publish is caught by the deferred constraints and nothing is half-applied;
  - a taught or locked session is refused with `session_not_editable`, and the trigger rejects a direct SQL update (V15); a cancel of a past session that was never taught is allowed (research R5);
  - the stubbed `RegisterMarksPort` returns false so `session_has_marks` is not raised until 004; a test with a fake port returning true proves the refusal;
  - the end-to-end holiday check of US1 scenario 2 (V2), possible only now that US4 and this story exist: publishing a drafted holiday leaves no `scheduled` or `changed` session on those dates for the covered programmes, and withdrawing a published exception lets reconcile restore the sessions it cancelled (cancelled by reason `holiday` or `closure`, not by the office);
  - each publish writes one `timetable_publications` row (kind `changes`) and an audit event per change with its reason, and `applied_before` keeps the previous values.
- [x] T092 [P] [US5] Negative-access additions in `tests/access/tests/timetable.rs` (V21): a teacher, student or guardian cannot read or create a draft change, an exception draft or a publication; a published change by the other school never appears **Built as:** in `tests/access/tests/schedule.rs` (the HTTP harness lives there) rather than `timetable.rs`: web and API, teacher, student and guardian, 403 on every change, exception, publication and today path, nothing created, and the other school's director gets 404.
- [x] T093 [P] [US5] Playwright `tests/e2e/timetable/changes.spec.ts` (V2, V13): publish the seeded holiday draft through the drafts-to-publish page and check that the covered days show a holiday banner and no sessions (V2); move Wednesday's Arabic session to غرفة ٣, cancel Thursday's Qur'an session and publish both together in under 3 minutes, the drafts-to-publish count badge, the reason dialog, RTL screenshots in both schools **Built as:** `tests/e2e/timetable/changes.spec.ts` on the seeded published timetable. The seeded Arabic group meets Saturday and Monday, so the room change is the first group's Wednesday session to غرفة ٣ and the cancel is the Qur'an circle's Wednesday session, published together under 3 minutes and put back. V2 drafts a holiday of its own in the calendar (the seeded draft is never published: it cannot be undone), publishes it from the drafts page, checks the banner and no rows, and withdraws it. No `toHaveScreenshot` (009 R8): RTL by structure.
- [x] T094 [P] [US5] Android unit tests `android/app/src/test/java/com/manbitna/app/changes/ChangesViewModelTest.kt`: change sheet kinds, reason required, drafts to publish, preview and publish

### Implementation for User Story 5

- [x] T095 [US5] Cancel and reinstate in `crates/db/src/sessions.rs`: `db::sessions::cancel(session_id, reason, note)` and `reinstate(session_id, expected_reason)` as the only code paths that set or clear `status = 'cancelled'` (data-model.md `Session.cancel_reason`, `Session.cancel_note`, `Session.status`); `cancel` refuses a non-editable session (`session_not_editable`) and asks `RegisterMarksPort::has_marks` (`session_has_marks`) **Built as:** `db::sessions::{cancel, reinstate, state}` with the audit events `session.cancelled` and `session.reinstated`; `cancel` takes the port as a parameter.
- [x] T096 [US5] The stub of `RegisterMarksPort` (declared in `crates/domain/src/ports.rs`, T020) in `crates/db/src/sessions.rs`: an always-false implementation that `db::sessions::cancel` uses, which is the single injection point, with a comment naming 004's `db::registers::has_marks` as its replacement (004 T071) **Built as:** the stub `NoRegisterMarks` was already in `crates/db/src/sessions.rs` (always false, with the comment naming 004's `db::registers::has_marks`); `cancel`, the draft check and the publish take the port, so 004 swaps it in one place.
- [x] T097 [US5] Session changes repository in `crates/db/src/changes/drafts.rs`: draft, list and discard room, time, teacher, cancel, restore and add changes with the validation of data-model.md `Session change.kind`, `Session change.session_id`, `Session change.after`, `Session change.reason`, `Session change.status`; `add` creates a `one_off` session (`Session.source`) **Built as:** `crates/db/src/changes/drafts.rs` (`create`, `get`, `list`, `discard`, `draft_counts`, and `check`, the one validation, run at draft and again at publish). A restore needs a session cancelled by the office that has not started.
- [x] T098 [US5] Exceptions publish and withdraw in `crates/db/src/changes/exceptions.rs`: publish through a changes publication and withdraw a published exception with a reason (data-model.md `Calendar exception.status`, `Calendar exception.publication_id`, `Calendar exception.reason`, `Session.cancel_exception_id`), calling `reconcile_window` for the covered dates **Built as:** `crates/db/src/changes/exceptions.rs` (`withdraw`, reason required, `reconcile_window` for the dates not started, a publication of kind `changes`); publishing an exception is part of the changes publication (`publish.rs`).
- [x] T099 [US5] Changes preview and publish in `crates/db/src/changes/publish.rs`: apply the chosen drafts in one transaction, set `Session.overridden` and `changed`, keep `Session change.applied_before`, create one publication of kind `changes` with `Timetable publication.affected_group_ids` and `Timetable publication.affected_staff_ids`, and use the same preview path as T078 **Built as:** `crates/db/src/changes/publish.rs`: `apply` is the one code path; `preview` is the same function in a savepoint that is rolled back, so the counts are what the publish writes. The booking constraints are settled (`SET CONSTRAINTS ... IMMEDIATE`, then deferred again) after the publication row is written.
- [x] T100 [US5] Web pages in `crates/app/src/web/office/sessions.rs` and `crates/app/src/web/office/changes.rs` with templates `crates/app/templates/office/sessions.html`, `session_change_dialog.html`, `changes.html` and `changes_preview.html`: session day or week list with filters and status chips, change dialogs, extra one-off session, drafts to publish (session changes and calendar exceptions) with checkboxes and the nav count badge, discard, preview and publish together, and the withdraw action for a published exception `POST …/office/calendar/exceptions/{id}/withdraw` with its reason dialog, added to `crates/app/src/web/office/calendar.rs` (components #13, #22, #24, #7, #35, #8, #9, #5, #10, #25, #31) **Built as:** `web/office/sessions.rs` (list, change dialog and extra session), `changes.rs`, `today.rs`, with the withdraw action in `calendar.rs`. The change dialog is a page (`session_change_dialog.html`), so it works without JavaScript; the exception withdrawal is a real dialog (#35). The drafts count is on the sessions page link (the shell has no persistent navigation to carry a nav badge).
- [x] T101 [US5] API operations `GET`/`POST /session-changes`, `POST /session-changes/{changeId}/discard`, `POST /changes/publish-preview`, `POST /changes/publish`, `POST /calendar-exceptions/{exceptionId}/withdraw`, `GET /sessions` and `GET /sessions/{sessionId}` in `crates/app/src/api/changes.rs` **Built as:** `api/changes.rs` (session changes, publish-preview, publish, the exception withdraw, which also discards a draft). `GET /sessions` and `GET /sessions/{id}` are in `api/schedule.rs` with the other reads.
- [x] T102 [US5] Audit entries for every published session change with its reason, exception publish and withdraw, cancel and reinstate in `crates/db/src/changes/` and `crates/db/src/sessions.rs` (research R16), making the T091 audit assertions pass **Built as:** the actions `session_change.published`, `calendar_exception.published`, `calendar_exception.withdrawn` (`db::changes::actions`, a reason required for the last), `session.cancelled` and `session.reinstated`.
- [x] T103 [US5] Android changes screens (session list for a day or week, change sheet for room, time, teacher, cancel, restore and add, drafts to publish, preview and publish) in `android/app/src/main/java/com/manbitna/app/changes/`
- [x] T104 [US5] Strings for the changes pages and screens in `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl`; re-run `tools/i18n-export` **Built as:** `locales/{ar,fr,en}.ftl` block "One-off changes, holidays and personal timetables"; `tools/i18n-export` re-run.

**Checkpoint**: V2, V13 and V15 pass; the past is untouched by later edits.

---

## Phase 8: User Story 6 - Everyone sees their own timetable (Priority: P2)

**Goal**: The teacher's next session first, the family's child schedule with changes marked, and the director's today, on web and Android.

**Independent Test**: quickstart V18, V19, V20, V21.

### Tests for User Story 6 ⚠️

- [x] T105 [P] [US6] Negative-access suite completion in `tests/access/tests/timetable.rs` (constitution III, FR-021, V21): an unrelated child's schedule, an ended guardian link, a sibling under another guardian, an ended teaching assignment, an unassigned group's roster, another group's roster, a colleague's staff record or contact number, an administrator without `contact_visibility` reading a staff phone number; Amina sees her groups as a teacher and her child as a guardian, never mixed; the same set against the second school; the links re-checked on every request **Built as:** `tests/access/tests/schedule.rs` (an unrelated child, a child of an ended link, the other school's student, the link ended between two requests, a roster of another group and of an ended assignment, never mixed roles). Finding fixed on the way: `GET /calendar-exceptions` and the calendar page returned a draft holiday to a teacher; a non-office reader now gets published exceptions only.
- [x] T106 [P] [US6] Access tests `tests/access/tests/schedule.rs` (FR-018–FR-020): **Built as:** `tests/access/tests/schedule.rs` (teacher of record, family marks and no holiday row, no phone number, the office today with `unassigned` and `teacher_ended`, the home sections). The four-round-trip bound is by construction (each read in `reads.rs` is one `query_typed` after `begin_request`); it is not counted by a test.
  - teachers see their own sessions through `app.session_teacher_of_record`, so cover appears with no change once 004 replaces it;
  - students and guardians see published sessions only, no drafts, no holiday-cancelled rows (a holiday banner instead) and no teacher phone number;
  - the changed word and the usual value are present for a changed or cancelled session;
  - the office today lists groups meeting today in time order and sessions with no teacher (`unassigned`) or a teacher who has left (`teacher_ended`): ending a staff stint from E reports its sessions on or after E as `teacher_ended` while earlier sessions keep the name (moved here from T035, US2);
  - the changed-or-cancelled marking assertions need US5's changes and run once US5 is done;
  - the hot reads stay at 4 round trips including `BEGIN`, `begin_request` and `COMMIT`.
- [x] T107 [P] [US6] Playwright `tests/e2e/timetable/schedule.spec.ts` (V18, V20): teacher, student and guardian views for today and the week including a published room change (needs US5) with the usual value ("الغرفة ٣ بدل ٢"), the director's today with one session lacking a teacher, RTL screenshots on both projects in both schools **Built as:** `tests/e2e/timetable/schedule.spec.ts` (teacher, guardian and the director's today with one session lacking a teacher; the student's week is covered by the access suite, the fixtures hold no student account). No `toHaveScreenshot` (009 R8).
- [x] T108 [P] [US6] Playwright `tests/e2e/timetable/next-session.spec.ts` (V19, SC-005): add the throttled "slow 4G, low-end Android" project to `playwright.config.ts` and assert the teacher home shows the next session (group, time, room) within 5 seconds of opening **Built as:** `tests/e2e/timetable/next-session.spec.ts` and the `slow-4g` project of `playwright.config.ts` (Pixel 7, 150 ms, 1.6 Mbit/s, CPU x4 by the DevTools protocol); the desktop and phone projects ignore this spec.
- [x] T109 [P] [US6] Android tests `android/app/src/test/java/com/manbitna/app/schedule/ScheduleViewModelTest.kt` and `android/app/src/androidTest/java/com/manbitna/app/schedule/TeacherHomeScreenTest.kt`: next session first, week list with changes marked, guardian child week, office today (also mirrored on JVM in `TeacherHomeScreenRobolectricTest.kt`)

### Implementation for User Story 6

- [x] T110 [US6] Read queries in `crates/db/src/timetable/reads.rs` (the file 004 T073 extends): `teacher_sessions` (through `app.session_teacher_of_record`), the family week for a student (reach re-checked through 002's `guardian_can_view_child` and `student_owns_record`), `office_today` and `needs_teacher` (`unassigned`, `teacher_ended`; 004 adds `absent_uncovered`), each one query after `begin_request` (research R14; data-model.md `Session.status`, `Session.teacher_id`, `Session.room_id`, `Session.start_time`, `Session.end_time`) **Built as:** `crates/db/src/timetable/reads.rs`: `office_sessions`, `office_session`, `office_today`, `teacher_sessions`, `teacher_upcoming`, `family_week` (the reach folded into the one query: office, guardian link current today, or the student's own record), `needs_teacher`, `needs_teacher_count`.
- [x] T111 [P] [US6] Marking-changes presentation in `crates/app/templates/schedule/_session_row.html`: the neutral status chip "معدّلة" or "ملغاة" with the usual value on a second line and the cancel reason text for an office cancel, the word always present (a holiday as a banner, not rows); bidi-isolated times and rooms **Built as:** the macros `row` and `days` in `crates/app/templates/schedule/_session_row.html` (a macro file, not an include: Askama includes do not see loop variables).
- [x] T112 [US6] Web teacher pages in `crates/app/src/web/teacher/schedule.rs` with `crates/app/templates/schedule/teacher_home.html` and `teacher_week.html`: `GET /s/{slug}/teacher/` (next session first, then the rest of today) and `GET /s/{slug}/teacher/schedule?week=` **Built as:** `web/teacher/schedule.rs` with one `schedule/week.html` for the three weeks (`GET /s/{slug}/{role}/schedule` serves the teacher's and, through `web/family/schedule.rs`, the student's); the teacher's next session is the `next_session` home section.
- [x] T113 [P] [US6] Web family pages in `crates/app/src/web/family/schedule.rs` with `crates/app/templates/schedule/student_home.html`, `student_week.html` and `guardian_week.html`: `GET /s/{slug}/student/`, `…/student/schedule?week=` and `…/guardian/child/{studentId}/schedule?week=` (403 without an active link, re-checked on every request) **Built as:** `web/family/schedule.rs` and the shared `schedule/week.html`; the guardian's child page links to it.
- [x] T114 [P] [US6] Web office today `GET /s/{slug}/{role}/office/today` in `crates/app/src/web/office/today.rs` with `crates/app/templates/office/today.html`: groups meeting today, the holiday or closure banner, and the needs-a-teacher list linking to the change dialog **Built as:** `web/office/today.rs` with `office/today.html`.
- [x] T115 [US6] Fill the 001 `HomeSection` ids in `crates/app/src/web/office/today.rs`, `crates/app/src/web/teacher/schedule.rs` and `crates/app/src/api/context.rs`: `todays_groups` (director), `timetable` (administrator), `next_session` (teacher) and `todays_classes` (student); all four ids already exist in 001's `HomeSection.id` enum, so no 001 change is needed **Built as:** `web::home::fill_schedule` fills `next_session`, `todays_groups`, `timetable` and `todays_classes` on the web (`schedule::home_data`), and `api/family.rs::home_json` fills the same items for the API.
- [x] T116 [US6] API operations `GET /my/sessions`, `GET /students/{studentId}/sessions` and `GET /today` in `crates/app/src/api/schedule.rs` **Built as:** `api/schedule.rs` (`/my/sessions`, `/students/{id}/sessions`, `/today`, `/sessions`, `/sessions/{id}`).
- [x] T117 [US6] Android schedule screens (office today and needs-a-teacher, teacher home with the next session first and the week, the teacher's own group rosters, student week, guardian child week, read-only week grid on tablets) in `android/app/src/main/java/com/manbitna/app/schedule/`
- [x] T118 [US6] Strings for the schedule pages and screens (next session, changed and cancelled words, holiday banner, needs a teacher) in `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl`; re-run `tools/i18n-export` **Built as:** the same block of the three locale files; `tools/i18n-export` re-run.

**Checkpoint**: V18–V21 pass; every role sees only its own sessions.

---

## Phase 9: Polish & Cross-Cutting Concerns

- [x] T119 [P] Budget test `tests/access/tests/budget.rs` (research R14, R15, quickstart V25): a 14-day reconcile on a 200-slot fixture fails above 300 rows or 5 round trips, each hot read (teacher home and week, family week, office today, editor load) fails above the counts of research R14, and the editor page fails above 30 KB compressed JavaScript **Built as:** `tests/access/tests/budget.rs` (with `TestDb::app_config` wire-level PostgreSQL v3 round-trip counter and workspace `tokens::budget::measure`): 200-slot Sidr fixture reconciles 14 days in 300 rows / 4 round trips; all R14 hot reads verified at 4 round trips and within row caps; editor JS verified at 24.3 KB gzip (≤ 30 KB) and `timetable-grid.js` at 2.3 KB (≤ 4 KB).
- [ ] T120 Run the budget measurement (research R14, quickstart V25) on staging with Worker CPU ≤ 5 ms on the hot reads, using 001's spike results, and record the numbers in `specs/003-staff-groups-timetable/checklists/performance.md` (pending staging run)
- [ ] T121 Arabic-speaking staff review of the editor, day list, preview, teacher home, guardian schedule and today page on web and Android in both fixture schools (V28), with findings fixed and recorded in `specs/003-staff-groups-timetable/checklists/arabic-review.md` (pending human review)
- [ ] T122 Walk the Android parity scenario V27 on a device or emulator as administrator, teacher and guardian and record the result, including the stated phone editor limits (no drag or resize), in `specs/003-staff-groups-timetable/checklists/validation.md` (pending connected Android device or emulator; unit + Robolectric Compose UI tests + release APK 1.2 MB green)
- [x] T123 [P] Run `tools/i18n-export` with its lint over `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl` and confirm `android/app/src/main/res/values-ar/strings.xml` is current and no 003 page or screen hard-codes a user-facing string **Verified:** `cargo run -p i18n-export -- --check` and `cargo test -p i18n -p i18n-export` (21/21) pass; audit of all 003 web templates/handlers/`timetable-grid.js` AND all 003 Android Compose screens confirmed zero hard-coded user-facing strings.
- [ ] T124 Run the quickstart V1–V28 in `specs/003-staff-groups-timetable/quickstart.md` against a fresh `migrate up` and `seed fixtures`, and record the results and the re-confirmed Constitution Check items in `specs/003-staff-groups-timetable/checklists/validation.md` (V1–V26 + Android JVM/Robolectric tests green and recorded in `checklists/validation.md`; V27 live device/emulator walk & V28 Arabic staff review pending)
- [ ] T125 Update `specs/README.md` to show 003 as implemented once T124 is green (waiting on V27/V28 to close T124)
- [x] T126 [US2] Diagnose web staff save failures (FR-004): log scoped phase timings, handle unconfirmed commits without replay, and exercise refusal, terminated connections and commit failure against fictional PostgreSQL fixtures.

---

## Staff onboarding amendment (US2)

- [x] T127 [US2] Update the shared mail dispatch lease handoff in `crates/app/src/people.rs` and its web/API callers in `crates/app/src/{web,api}/admin/people.rs`, preserving the existing invitation and resend routes (FR-022).
- [x] T128 [US2] Add replay serialization in `crates/db/src/staff/stints.rs` (`data-model.md`: `Staff.id`, `Staff.school_id`, `Staff.created_by`) and implement the combined transaction and post-commit feedback in `crates/app/src/web/office/staff.rs`, with cause logging in `crates/worker/src/lib.rs` (FR-022, FR-023; after T127).
- [x] T129 [US2] Render localized access choices and recovery in `crates/app/templates/office/staff_new.html`, `crates/app/templates/office/staff_detail.html`, and `locales/{ar,fr,en}.ftl` using existing RTL components (FR-022, FR-023; after T128).
- [x] T130 [US2] Verify single-connection handoff, transactional refusal, retry and tenant isolation with fictional data in `crates/app/tests/us4_us5.rs`, and exercise Arabic onboarding in `tests/e2e/auth/staff-invite.spec.ts` (V29; after T127–T129).

## Academic-year groups amendment (US3)

- [x] T131 [US3] Add the school-scoped year and immutable activity dates, backfill from each term, and exercise a year-wide demo group in `migrations/` and `tools/seed/src/demo/groups.rs` (`data-model.md` Group.academic_year_id, Group.active_from, Group.active_until; FR-008, FR-008b).
- [x] T132 [US3] Use group activity dates in timetable, one-off change and office-home queries in `crates/db/src` (FR-008a, after T131).
- [x] T133 [US3] Update group creation, filtering and display in `crates/app`, `locales/`, the scheduling contract and both phone apps (FR-008, after T131).
- [ ] T134 [US3] Verify year-wide creation, period limits, another school's references and preserved legacy groups using fictional fixtures in `crates/app/tests/groups_us3.rs` and the access suite (FR-021, SC-007, after T132–T133).

## Dependencies & Execution Order

### Dependencies on other features

Build order is 001, 002, 003, 004 (plan "Interfaces with other features").

**On 001 (school workspace and access)**:
- Phase 2 of 001 complete: `migrations/0001_roles_and_helpers.sql` (roles, schema `app`, `btree_gist`), `schools` with `timezone`, `weekend_days`, `digit_system` and `month_names`, `campuses`, `persons` with `Person.name_search`, `memberships`, `permission_grants`, `audit_events`, and the entry functions `app.begin_request`, `app.begin_job(school_id)` and `app.active_school_ids()`.
- The sign-in table is `auth_sessions`, so `sessions` is free for class meetings.
- `crates/domain/src/policy.rs` and `roles.rs` (extended by T019), `crates/db/src/context.rs`, `crates/db/src/audit.rs`, `crates/db/src/persons.rs`, `crates/app/src/http.rs` and `auth.rs`, and the test harness `tests/access/src/lib.rs` with its isolation suites.
- The `contact_visibility` permission (reveals any phone number, guardian or staff).
- The `RelationshipProvider` trait (001 T060, in `crates/domain/src/policy.rs`), whose teacher side 003 implements in `crates/db/src/relationships/teacher.rs` (T020 adds `teacher_reaches_group` and `teacher_reaches_student` to the trait if T060 has not).
- `HomeSection.id` values `next_session`, `todays_classes`, `todays_groups` and `timetable`, already in 001's contract (`contracts/openapi.yaml`); T115 fills them.
- The scheduled-handler dispatch table `crates/worker/src/schedule.rs` and the queue consumer scaffold in `crates/worker/src/queue.rs` (001 T030), the Cloudflare module and `tools/deploy/render-wrangler.sh` (001 T004, T008), `tools/migrate`, `tools/seed` (with Sidr, Nour, Amina and Yusuf; Nour's weekend is Sat–Sun) and `tools/i18n-export` (001 T013–T015).
- 001's runtime spike (T009) for the CPU numbers re-measured by T120.

**On 002 (student and family records)**:
- `students (school_id, id)` with `person_id` and `status`, referenced by `group_enrolments` (T011); 32 active Sidr students in the fixtures (003 creates none).
- `guardian_links (school_id, student_id, guardian_id, starts_on, ends_on)`, read only to count guardians in the publish preview (T078).
- Person-keyed `contact_numbers`, `db::numbers::change_number`, `domain::phone` and `app.reveal_contact_number(person_id, on)` for staff phone numbers (T043); a staff phone number cannot be entered before 002's numbers migration exists.
- The `EnrolmentPort` trait (002 T015, in `crates/domain/src/ports.rs` with the `NoEnrolments` no-op), implemented here and wired in place of the no-op (T057): 002's withdrawal calls `db::groups::end_enrolments_for_student` and its transfer button calls `db::groups::transfer`; 002 never writes `group_enrolments`.
- `RelationshipProvider` implementations for student and guardian reach (`guardian_can_view_child`, `student_owns_record`), used by T110.
- The stub `app.student_ids_in_reach(membership_id, on)`, replaced by T015.

**Provided to later features**: `app.lock_session`, the view `app.session_teacher_of_record` (004 replaces it), the `RegisterMarksPort` trait in `crates/domain/src/ports.rs` and its stub in `crates/db/src/sessions.rs` (004 replaces the stub), `db::sessions::{cancel, reinstate}`, `app.next_teaching_day`, `GET /staff/free`, `timetable_publications` (005), `staff` and `sessions` keys (007), and group and timetable cloning (008).

### Phase Dependencies

- **Phase 1** depends on 009 Phase 1 for the workspace and on 001's infrastructure modules. T004 → T005 → T006.
- **Phase 2** depends on Phase 1. The migrations apply in the order listed; T016 follows them; T017 precedes T018. 009's base layout and components must exist before any screen task.
- **US1 (Phase 3)** depends on Phase 2. It is the first increment.
- **US2 (Phase 4)** depends on Phase 2 and on 002's phone numbers. It is independent of US1 except that the seed needs the 001 people.
- **US3 (Phase 5)** depends on US1 (terms, programmes) and US2 (staff for assignments).
- **US4 (Phase 6)** depends on US1, US2 and US3.
- **US5 (Phase 7)** depends on US4 (sessions, reconcile). Publishing exceptions needs `app.desired_sessions`.
- **US6 (Phase 8)** depends on US4; the marked-change rows need US5 to be fully exercised.
- **Polish** depends on all stories.

### Within Each User Story

Tests first (they must fail), then domain rules, then repositories, then web and API handlers, then Android screens, then audit wiring, strings and seed.

### Parallel Opportunities

- **Setup**: T001, T002, T003 and T007 together; the queue tasks run in sequence.
- **Foundational**: the migrations are sequential; T017, T021 and T020 run alongside them.
- **Within each story**: the test tasks (all `[P]`); repositories in different files; the Android tasks alongside the web ones once the API exists.
- **After US4**: US5 and US6 are independent of each other.

## Parallel Example: User Story 4

```text
Tests:    T065, T066, T067, T068, T069, T070 together; then T071, T072, T073
Domain:   T074 → T075
Server:   T076, T077 → T078 → T079 → T080, T081, T082
Web:      T083, T084 → T085 (after T079)
API:      T086 (after T079)
Android:  T088 (after T086)
```

## Implementation Strategy

### MVP First

1. Setup and Foundational (the migrations, shared rules, isolation suite green).
2. US1, US2 and US3 in order: calendar, staff, groups. Validate V1, V3, V5, V6, V7.
3. US4: draft, check, preview and publish a regular timetable and a special one. Validate V4, V8–V12, V14, V16, V17, V24, V26. (V2, the holiday leaving no sessions, needs publishing exceptions and is validated in US5.) **MVP = US1–US4**: the office can build and publish the school's week on web and Android (SC-001). The four P1 stories form one chain, because a timetable needs terms, programmes, staff and groups.
4. Demo to the founder, then US6 (the teacher and family views, SC-005) and US5 (one-off changes, SC-002, and V2, V13, V15). The marked-change assertions of V18 run once US5 is done.

### Incremental Delivery

US1 → US2 → US3 → US4 (MVP) → US6 (visibility, the first moment teachers and families benefit) → US5 (day-to-day changes and holidays) → Polish.

## Notes

- Every task touching school data keeps the isolation suites green.
- Commit after each task with the feature and requirement, e.g. `feat(003): block double-booking of a teacher (FR-012)`. Push to `main` (AGENTS.md).
- The migration numbers `NNNN` are assigned when each migration is written, after the last 001 and 002 migration.

## Follow-up — late teaching assignment entry

- [x] T200 [US3] Allow a new assignment to start during a still-active staff stint (FR-008c).
  Preserve the session and register history, complete rollback before redisplaying a refused web
  form, and show the inactive-date error beside the preserved date. Update V7 and the existing
  API, HTML and access checks for a successful past start and invalid dates.


## Amendment · One-step office creation

- [x] T241 [US2] Update creation and search contracts and implement permission-checked, transactional invitation and replay handling (FR-022–FR-023).
- [x] T243 [US2] Connect desktop and responsive web directory actions, inline search, and invitation controls (FR-022–FR-023).
- [x] T245 [US2] Connect matching Android and iPhone directory actions and forms to the contract (FR-022–FR-023).
- [x] T247 [US2] Verify tenant, privilege, retry and delivery behavior, then run native parity and web/mobile form checks (FR-022–FR-023).

## Amendment 2026-12-29 (issue 169)

- [x] T248 [US5] Apply every changed value, refuse a change that changes nothing (FR-024)
- [x] T249 [US4] Keep an archived room or a departed teacher that was not touched (FR-024)
- [x] T250 [US5] Tell teachers and, unless unticked, families about a published change or holiday (FR-025)
- [x] T251 [US2] Teachers first in every picker; assign a group from the teacher's page (FR-026)
- [x] T252 [US2] Ended employment and archived rooms link to the sessions they leave (FR-027)
- [x] T253 [US4] Warnings name their sessions; overview cells name groups and teachers (FR-028, 027 FR-006)
- [ ] T254 [P] Android and iPhone: the same (FR-024 to FR-028)
## Amendment · Several pupils in one action (2026-12-29)

- [x] T250 [US3] `db::groups::add_many`, `POST /students/groups` with `student_ids`, checkbox results in the group's add sheet, places left in every group choice (FR-010a)
- [x] T251 [US3] The same on Android and iPhone (FR-010a)
## Amendment 2026-12-29: staff who already work here (FR-008d)

- [x] T249 [US2] Accept a past start for a new stint in `crates/app/src/staff.rs` and `crates/db/src/staff/stints.rs`; keep the rules of changes and ends; access and page tests
- [x] T254 [P] Android and iPhone: the same (FR-024 to FR-028)
- [ ] T251 [US3] The same on Android and iPhone (FR-010a)
## Amendment 2026-12-29: staff who already work here (FR-008d)

- [x] T249 [US2] Accept a past start for a new stint in `crates/app/src/staff.rs` and `crates/db/src/staff/stints.rs`; keep the rules of changes and ends; access and page tests
