# Research: 013 UI ergonomics

Each item was researched against the code by the agent that drew its mockup; their notes follow
as sections 01 to 06, unchanged except where the cross-cutting decisions below override them. File
references are to the tree at commit `5bfce78`.

## Cross-cutting decisions

### X1. Panels for add forms are pre-rendered sheets opened by a link

**Decision**: Page-level add forms (add a pupil to a group, add a person, invite, create a group,
add a room/programme/year, add a campus/grant/support access, prepare a timetable) move from the
bottom of the page into a `<dialog class="sheet action-sheet" id="…">` rendered in the same page,
opened by a labelled header action `<a href="#…" data-sheet-open>`. Without JavaScript the link
targets the dialog and the existing `dialog.sheet:target` rule shows it (as the student status
sheets do today); with JavaScript `ui.js` opens it with `showModal()`. When the server re-renders
the page after a refused submission or a picker search for that form, it renders the dialog
`open` with the entered values and errors. No new routes, no form modes, no fetch.
**Rationale**: These forms are already rendered on the page today, just at the bottom; moving them
costs nothing per request and reuses an existing no-JS pattern. It supersedes item 05's R05.2
(typed `?form=` modes, a modal host fetched by htmx) and R05.4 (search intents on POST), which add
routes and lifecycle code for no user-visible gain.
**Alternatives considered**: Form modes plus a fetched modal host (item 05 note): more code paths,
more tests, same result. A page of its own for every form: loses the list context.

### X2. Per-row editors are fetched, with a page fallback

**Decision**: Editors that belong to one row and would otherwise be rendered once per row (edit a
person) are links to their own GET page; with JavaScript `hx-get` loads the same form into one
shared `<dialog>` on the list page and `ui.js` opens it after the swap. Register corrections keep
their per-pupil pre-rendered sheets (item 02 R-02): rosters are small and the forms already exist.
**Rationale**: Thirty pre-rendered person editors would bloat the page; one GET per explicit click
is not an N+1.

### X3. Sign-in addresses are not school data

**Decision**: The people dialog edits `persons.email` (the school's contact address). For a person
with a linked account it states that sign-in stays on the account's address. No change to
`accounts`. Spec FR-035 was amended accordingly (Clarifications, 2026-12-04).
**Rationale**: `accounts` is a cross-school identity reached only through SECURITY DEFINER entry
functions (`migrations/0003_people_memberships.sql:26–38`, `0007_entry_functions.sql:170`); a
school changing it would break tenant isolation (constitution II).

### X4. Display days are not teaching days

**Decision**: Week tables always render seven days from `domain::calendar::week_start`; whether a
slot may be created on a day stays `teaching_days_for` (003). Shading reasons come from one
role-scoped calendar read per request.

### X5. One header action contract

**Decision**: Header actions reuse `.band-actions` inside `.band` (`justify-content:
space-between`, `.band-titles { flex: 1 1 12rem }` in `static/css/components/navigation.css`),
which already places them at the inline end. Primary actions gain an optional label (icon + word);
icon-only actions stay for secondary tools.

### X6. Generated CSS and budgets

**Decision**: Component CSS changes go to `static/css/components/*.css` (and `demo.css` for the
rail); `static/css/components.css` is regenerated with the tokens tool, never hand-edited. Budgets
(`cargo run -p tokens -- budget`, `tests/e2e/budget.spec.ts`, `tests/e2e/students/js-budget.spec.ts`)
must keep passing.

### X7. Delivery streams

**Decision**: Four streams over mostly disjoint files: A timetables (items 01 then 03, one owner,
because both touch `office/timetable.rs`, `week_grid` and `schedule.css`), B records (02), C actions
and people (05 then 06, one owner, because both touch `admin/people.rs`, `admin/people.html` and
`ui.js`), D rail (04). Shared files: `locales/{ar,fr,en}.ftl` (each stream adds its own keys in its
own section) and the generated `components.css` (regenerated last). Android parity (FR-043) is a
later milestone.

---

## 01: Week tables research

> **Resolved**: FR-001 (teacher's group shows own sessions), FR-003 (partial closures), FR-006
> (short sessions), FR-007 (recurring tables undated) and FR-009 (Amina's group, linked child) were
> amended.

Scope: 013 FR-001–009, FR-040–043. Repository read-only; implementation not started.

### 1. R-decisions

R1. **Decision:** Extend `week_grid`, `WeekGrid/GridDay/GridSlot`; use semantic table headers and existing `.wg-*` placement classes. **Rationale:** One accessible renderer for recurring slots, dated sessions and preview. **Alternatives considered:** Calendar dependency; separate personal grid; ARIA grid requiring custom keyboard navigation.

R2. **Decision:** Generate seven display days from `domain::calendar::week_start`; leave eligibility `week_order/teaching_days_for` unchanged. **Rationale:** Displaying Saturday must not permit Saturday bookings. **Alternatives considered:** Globally removing `week_order`’s filtering; new first-day setting. No migration needed: start is already derived.

R3. **Decision:** Server selects `day=1..7`, defaulting to school-today’s weekday; CSS hides other columns below 600px. Highlight today only by exact date. Full-name/date GET links wrap within the phone switcher. **Rationale:** All choices remain discoverable without JavaScript. **Alternatives considered:** Abbreviations, a miniature grid, new JS state. Existing htmx may replace the grid panel, never required.

R4. **Decision:** Keep external CSS, generated position classes, native `<details>` overflow and existing GET slot forms. Remove island-dependent grid hiding; retain optional desktop dragging. Any touched script tag carries `layout.nonce`. **Rationale:** Strict CSP, keyboard/no-JS editing, no dependencies. **Alternatives considered:** Inline custom properties, event handlers, weaker CSP.

R5. **Decision:** Reuse authorized session reads; add one bounded, role-scoped calendar metadata read in the same transaction. Retain already-fetched preview slots in `Plan`. **Rationale:** Holidays must exist even without cancelled session rows; avoid seven/per-row queries and duplicate preview loads. **Alternatives considered:** School-wide calendar exposure; deriving every closure from session presence. No schema/SQL-function migration.

R6. **Decision:** Reuse 2–4 lane classes; larger/too-short clusters show total count plus native disclosure of remaining selectable sessions, not occupied-lane reuse. Scale rows with text; bound hours to actual sessions, retaining empty-grid defaults. **Rationale:** No occlusion, clipping or lost early/late classes. **Alternatives considered:** Dynamic inline widths; silently capped lanes.

R7. **Decision:** Build typed icon+word marks from `SessionView::marks()` and `cover`, retaining simultaneous changes. Preserve cancelled blocks; holiday cancellations become day reasons. **Rationale:** Current single-chip priority loses combined state; attendance rules stay untouched. **Alternatives considered:** Colour-only badges; modifying operational `Row` consumers.

R8. **Decision:** Own grid/editor/preview adapters only; coordinate the grid contract with item 03, which owns `build_list/create` and the index. Leave home/office queues and availability record forms unchanged; retain publication diff beside the full grid. **Rationale:** FR-001 exclusions and non-overlapping ownership. **Alternatives considered:** Converting every session-mentioned record to a timetable.

R9. **Decision:** Use `SchoolFormat`, `Translator`, logical CSS and existing `--mb-*`/sprite tokens. **Rationale:** FR-040/041 require localized bidi-safe dates, Waha identity and AA states. **Alternatives considered:** Mockup literals, browser-local dates, new style.

### 2. Files to change

- `crates/app/src/ui.rs`: grid DTOs, `grid_hours`, `assign_day_lanes`.
- `crates/app/src/schedule.rs`: new dated-grid adapter; preserve `days/row` for queues.
- `crates/app/templates/components/week_grid.html`: `week_grid`, day-navigation macro.
- `static/css/components/schedule.css`: `.wg`, `.wg-wrap`, `.wg-head`, `.wg-col`, `.wg-slot`, lane/overflow/phone selectors; regenerate `static/css/components.css`.
- `static/js/timetable-grid.js`: `init/target` progressive enhancement.
- `crates/app/src/web/teacher/schedule.rs`: `Window/WeekPage/window/teacher_week`; `crates/app/src/web/family/schedule.rs`: `read_and_render`; `crates/app/src/web/teacher/groups.rs`: `OnePage/one`.
- `crates/app/templates/schedule/week.html`, `crates/app/templates/schedule/teacher_group.html`.
- `crates/app/src/web/office/timetable.rs`: `grid_of/build_editor/day_response/grid_response/build_preview`, fragment DTOs.
- `crates/app/templates/office/timetable_editor.html`, `crates/app/templates/office/timetable_day.html`, `crates/app/templates/office/_grid.html`, `crates/app/templates/office/publish_preview.html`.
- `crates/db/src/timetable/reads.rs`: calendar DTO/query; `crates/db/src/timetable/preview.rs`: retained `Plan.slots`.
- `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl`. No new production files.

### 3. Data and budget

`crates/db/src/timetable/reads.rs:25–60` already supplies date, group, time, room, usual values, cancellation and cover. `teacher_sessions:214–229` uses teacher-of-record; `family_week:265–325` rechecks guardianship/ownership and effective enrolment. Never substitute unrestricted `office_sessions`.

Calendar metadata needs relevant programme teaching days and published exception scope: join `teaching_assignments`/cover or active child enrolments to programmes, then published `calendar_exceptions`, returning seven dated states. Preserve reach checks for empty weeks; no draft/unrelated-programme labels. Existing exception DTO: `crates/db/src/calendar/exceptions.rs:20–33`.

Recurring data: `crates/db/src/timetable/slots.rs:31–44,94–100`; editor already loads it (`crates/app/src/timetable.rs:350–367`). Preview already reads complete slots (`crates/db/src/timetable/preview.rs:208`), but `Plan:63–78` drops them. Reuse that snapshot; never rebuild from the diff alone. Measure ≤10ms CPU/50 subrequests and existing wire-count budgets, not just SQL count.

### 4. Routes

No new paths. Add validated `?week=&day=` to GET `/s/{slug}/teacher/schedule`, `/s/{slug}/student/schedule`, `/s/{slug}/guardian/child/{student_id}/schedule`, `/s/{slug}/teacher/groups/{id}`. Teacher group first passes `groups::load`, then filters own-session read by group.

Existing GET `/s/{slug}/{role}/office/timetables/{id}`, its `/day/{weekday}` and `/publish` render the shared table; keep ViewDraftTimetable/PublishTimetable gates and POST contracts. Ordinary links return complete pages; HX requests return only the target panel. Overflow disclosure needs no request.

### 5. Tests

Extend `tests/e2e/timetable/{schedule,editor,changes,grid-island,calendar,groups}.spec.ts`; retain queue assertions. Add `tests/e2e/timetable/week-tables.spec.ts`: all roles, preview, full day names, no-JS, empty/holiday/weekend, partial-period weeks, 2/4/5+ overlap, early/late times, 320/390/1280px, 200% text, keyboard.

Add `crates/app/tests/week_tables_013.rs`; extend `ui.rs::tests`, `tests/access/tests/{schedule,timetable_constraints,timetable_isolation,budget}.rs`. Keep `tests/e2e/design/{a11y,csp}.spec.ts`, `tests/e2e/redesign/rtl.spec.ts`, `tests/e2e/{attendance-rtl,budget}.spec.ts`, `tests/e2e/students/js-budget.spec.ts` passing. Tests planned, not run.

### 6. Demo

Change `tools/seed/src/demo/{school,people,timetable}.rs`: Saturday Arabic beginners with Amina, enabled programme day/availability and an already-linked child enrolled. Extend `attendance.rs::group_days` beyond its hard-coded five days (`:201–215`), preserving existing register fixtures. Extend `tests/access/tests/demo_template.rs` for weekend visibility; keep programme/group counts and Wednesday-only outstanding-register assertions (`:190–197`).

### 7. Android

Later milestone: reuse `android/app/src/main/java/com/manbitna/app/ui/components/WeekGrid.kt`, adapt `schedule/ScheduleScreens.kt` and `timetable/TimetableScreens.kt`; same seven-day order, time positions, marks and full-name selector. Existing grid is not duration-positioned. Plan metadata contract additions separately.

### 8. Risks/spec corrections

- FR-001 “teacher’s group”: currently roster only; adding other teachers’ sessions would exceed 003. Default own sessions only.
- FR-007 “full day name and date”: recurring tables are undated; label selector dates as a reference week, not actual occurrences.
- FR-003 “day without teaching”: programme-specific closures cannot hide unaffected sessions; shade/label partial scope distinctly.
- FR-009 alone does not guarantee the US1 teacher/guardian demonstration; use Amina’s Arabic group, not only Rachid’s Qur’an circle.
- FR-006/041: short adjacent sessions also need overflow handling to preserve 44px targets.
- Current CSP permits same-origin external scripts without nonce (`crates/app/src/http.rs:846–849`); nonce-only global hardening, if intended, belongs to the coordinator, not this UI slice.

---

## 02: Readable records research

Scope: 013 FR-010–015, plus FR-040–043. Research only; no repository edits.

### 1. Decisions

- **R-01 Decision:** Reuse `.table`, `.table-responsive`, `.table-responsive-wrap` and `content::status`; add a scoped `[data-record-layout="state"]` modifier to existing `content.css`. **Rationale:** One semantic table, identity/state paired below 600px, no duplicated controls. **Alternatives considered:** Generic `content::table` duplicates desktop/phone markup and cannot represent correction forms; per-pupil cards waste height; restoring flex alone leaves unaligned columns.
- **R-02 Decision:** Replace correction disclosures with existing `.sheet` dialogs, anchor triggers and `data-sheet-open`; retain ordinary POST forms. **Rationale:** `ui.js:44–59` enhances them; `students.css:188–204` already supplies no-JS `dialog.sheet:target` and a return-to-row close link. **Alternatives considered:** New GET/form routes or DOM-moving JavaScript are unnecessary. Existing per-pupil forms remain initially; measure large-roster HTML.
- **R-03 Decision:** Server-render counts, effective mark kinds, latest correction notes and history. **Rationale:** Fold existing roster/history once, keyed by student UUID, O(n+h); no requests per row. Unsubmitted counts are explicitly provisional; unmarked is never absent. **Alternatives considered:** Browser aggregation, SQL aggregates plus extra reads, surname/name matching.
- **R-04 Decision:** Extend `SessionContext`/`RegisterView` with submitter identity, using school-scoped LEFT JOINs from `registers.submitted_by` through memberships/persons in `load_context`. **Rationale:** Stable historical membership differs from teacher-of-record; do not filter ended memberships away. **Alternatives considered:** Inferring the submitter from the teacher or correction actor is incorrect. No migration, new SQL function, dependency or public API change is needed for web rendering.
- **R-05 Decision:** External generated CSS, logical properties, existing semantic tokens, `<bdi>`, Fluent and `SchoolFormat::{digits,time,datetime}`. **Rationale:** Strict CSP without inline styles/handlers or new scripts; any future script must carry `layout.nonce`. Regenerate `components.css` through `tools/tokens`, never edit it manually. **Alternatives considered:** Copying mockup inline CSS/JS, colour literals, raw timestamp formatting.
- **R-06 Decision:** Convert audited collections; keep single-record summaries as labelled facts and already-tabular lists intact, replacing orphan chips only. **Rationale:** Smallest change, no teacher-entry/offline redesign. Add optional neutral-workflow icon support to `content::status`; attendance shapes stay fixed. **Alternatives considered:** Global `.att-row` compatibility styling or replacing every description list.

### 2. Exact files

Shared:
- `static/css/components/content.css`: paired-state table modifier, history layout.
- `static/css/components/register.css`: remove stale `.att-list,.att-row-main` selectors, preserve `.att-reg-row`.
- `crates/app/templates/components/content.html`: `status`.

Collection templates, preserving test IDs/forms:
- `crates/app/templates/attendance/office/register_office.html`: roster, banner/counts, history, correction sheets.
- `crates/app/templates/attendance/office/_affected_sessions.html`: affected-session table.
- `crates/app/templates/attendance/office/pupil_attendance.html`: marks/history and separate contact-attempt table.
- `crates/app/templates/attendance/office/call_sheet.html`: guardians/attempts.
- `crates/app/templates/attendance/office/cover_history.html`: decision history.
- `crates/app/templates/attendance/family/attendance.html`: released records.
- `crates/app/templates/attendance/teacher/register.html`: read-only branch only.

Remaining audited markup/chips:
- `crates/app/templates/attendance/office/absence_detail.html`
- `crates/app/templates/attendance/teacher/absence_detail.html`
- `crates/app/templates/attendance/office/cover_options.html`
- `crates/app/templates/attendance/office/absent.html`
- `crates/app/templates/attendance/office/outstanding.html`
- `crates/app/templates/attendance/office/cover_desk.html`
- `crates/app/templates/attendance/office/absences.html`
- `crates/app/templates/attendance/teacher/my_registers.html`
- `crates/app/templates/attendance/teacher/absences.html`
- `crates/app/templates/inbox/status.html`
- `crates/app/templates/inbox/list.html`

Data/translation:
- `crates/db/src/registers.rs`: `SessionContext`, `load_context`, `RegisterView`, `get_register`.
- `crates/app/src/web/office/attendance/registers.rs`: `OfficePupilRow`, `HistRow`, `OfficeRegisterPage`, `show_register`, `PupilEntryRow`, `show_pupil`.
- `crates/app/src/web/family/attendance/mod.rs`: `FamilyRow`, `render_family`.
- `crates/app/src/web/teacher/attendance/registers.rs`: `show`, read-only DTO mapping.
- `crates/app/src/web/office/attendance/absences.rs`: `AffectedRow`, `affected_rows`.
- `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl`: recorded-time, banner, unknown-duration, counts/captions.

No new production files. Generated `static/css/components.css` changes via regeneration.

### 3. Data provenance

Office: `crates/db/src/registers.rs:135–194` already holds session/room, teacher, status, timestamp and effective marks. `load_context:300–391` is one query; `load_roster:418–465` is another. The web mapping drops fields. Add submitter joins to the former, not another round trip. `history:1657–1701` already provides student UUID, original/before/after marks, actor/time/reason: derive latest note from that result.

Family: `registers.rs:1992–2054` returns released marks only; `family/attendance/mod.rs:77–89` discards mark kind. Preserve daily scope's intentionally absent session times.

Affected sessions: `crates/db/src/absences.rs:233–315` supplies group/date/time/room/decision/substitute; `absences.rs:157–202` maps them. Guardian names/relationships/verified numbers come through `guardians_of`, consumed by `crates/app/src/web/office/attendance/contact.rs:185–218` after contact permission checking; attempts from `crates/db/src/contact.rs:205–216`; pupil evidence from `registers.rs:1724–1819`; cover history from `crates/db/src/cover.rs:201`. Never expose contact numbers/reasons to families.

### 4. Routes

None added or retargeted. Existing:
- GET `/s/{slug}/{role}/sessions/{sessionId}/register`: office or authorised teacher; complete SSR/no-JS table.
- POST same path plus `/corrections`: existing `corrections`, teacher/window or office policy; ordinary form redirects, original retained.
- POST same path plus `/remind`: existing `RemindTeacher` permission/rate limit; ordinary form redirects.
- GET `/s/{slug}/{role}/child/{studentId}/attendance` or `/attendance`: verified guardian link or own student, released data only.
- GET `/s/{slug}/{role}/students/{studentId}/attendance`: office pupil evidence, SSR. Sibling GET `/contact`, POST `/contact-attempts` and POST `/s/{slug}/{role}/contact-attempts/{attemptId}/outcome`: existing contact permission; no-JS `tel:` links/forms.

Cover/contact GETs and POSTs remain unchanged. No office takeover action.

### 5. Tests

Extend `crates/app/tests/design_components.rs` for chip/semantic contracts; add `crates/app/tests/attendance_records.rs` for real-router three states, counts, submitter≠teacher, empty/withdrawn pupils and denied access. Extend `tests/access/tests/attendance_register.rs`, `attendance_office_corrections.rs`, `attendance_family_access.rs`, `attendance_teacher_of_record.rs`, `attendance_budget.rs`.

Extend `tests/e2e/attendance-office.spec.ts`, `attendance-family.spec.ts`, `attendance-register.spec.ts`, `attendance-contact.spec.ts`; add `tests/e2e/readable-records.spec.ts` covering every audited screen, paired geometry, no-JS sheets/forms, keyboard, RTL/LTR, 200% text and dark/catalog contrast. Keep `attendance-rtl.spec.ts`, `redesign/rtl.spec.ts`, `design/{a11y,csp,text-scale,style}.spec.ts`, `budget.spec.ts` and `tools/tokens/tests/budget.rs` passing.

### 6. Demo

No additional seed changes: existing `tools/seed/src/demo/attendance.rs` supplies submissions by office, corrections and calls. Construct in-progress cases through existing sync operations in isolated test/demo copies. No new tables or allowlist entries; `tests/access/tests/demo_template.rs` remains required.

### 7. Android

Deferred milestone: adapt existing attendance/followup/family Compose lists, preserving offline storage, correction windows and release checks. `crates/app/src/api/registers.rs:105–133` currently omits submitter identity: extend that JSON contract explicitly later; web DTO changes must not silently alter wire contracts.

### 8. Risks

FR-011's “one-line state banner” must mean one component, allowing text wrapping at 390px/200%. FR-012's “late minutes not recorded MUST say so” is feasible as unknown: no duration field exists; adding capture would require separate scope/schema approval. FR-013 is feasible through existing submitter FK. Local `attendance_budget.rs` counts trips, not actual Worker CPU: profile large rosters/history against 10ms CPU/50-subrequest limits.

---

## 03: Weekly timetable index

> **Resolved**: FR-024 now reads "in force today" with per-date preview; FR-025 has a no-current
> state; FR-028 keeps preparation primary and explains an open regular draft.

Scope: 013 FR-024..FR-030; cross-cutting FR-040..FR-042. Research only.

### Decisions

#### R-03-01: Classify on the server
**Decision:** Use the school-local date and half-open effective ranges. Match `migrations/0026_desired_sessions.sql:44–55`: published/superseded candidates, special precedence, then latest start and ID. A superseded predecessor can still govern today until its future replacement starts. Drafts remain preparation; expired/withdrawn versions are past; discarded drafts stay excluded.
**Rationale:** Status alone currently misclassifies versions (`crates/app/src/web/office/timetable.rs:274–279`). Choose today's governing card; evaluate each preview date separately when the week crosses periods.
**Alternatives considered:** Browser clock, status-only categorisation, rewriting stored statuses: reject all.

#### R-03-02: Reuse presentation and grid
**Decision:** Reuse `content` cards/chips, actions/date macros, and item 01's shared read-only `WeekGrid` builder/template. Seven columns on desktop; phone time-axis day with full seven-day switcher, not the approved mockup's now-superseded count strip. No editing island on this index.
**Rationale:** One rendering contract avoids another calendar implementation. Compactness must not hide hours or truncate selectable concurrent classes.
**Alternatives considered:** New miniature grid, SVG/calendar dependency, loading the full editor: reject.

#### R-03-03: Native disclosure and chronological timeline
**Decision:** Two distinctly labelled native `<details>` disclosures for previous versions/publication log. Special periods use a date-labelled ordered list, grouped by academic year, with logical-property CSS connectors and status words. Compact empty rows retain permitted actions.
**Rationale:** Works without JS; no proportional positioning, inline style attributes, or fabricated year dates.
**Alternatives considered:** JS tabs, percentage-positioned timeline, oversized empty illustration: reject. A proportional timeline is unnecessary.

#### R-03-04: Creation remains the primary action
**Decision:** Put one labelled preparation action at the header's end edge, using item 05's shared sheet/form-page pattern. Default `clone_from_id` to today's governing version, visibly labelled; preserve explicit blank and submitted values on refusal. With an existing regular draft, offer special creation and secondary “continue”; keep the database's one-regular-draft guard.
**Rationale:** FR-028 is more specific than the mockup's busy-state primary “continue”. Source IDs already carry clone/audit semantics; no implicit mutation of published versions.
**Alternatives considered:** Always start blank, automatic POST cloning, second regular draft: reject. No governing version means an explicitly explained blank initial form.

#### R-03-05: Bounded reads; existing security
**Decision:** Build DTOs inside the existing request transaction; batch preview slots with `ANY(uuid[])`. No per-version `load_editor`, conflict check, audience preview, or publication-log detail reads. Use existing external CSS and nonce/CSP plumbing; do not copy mockup scripts/styles. Reuse existing sheet enhancement; no new dependency, SQL function, migration, or permission.
**Rationale:** `load_editor` performs unrelated directory/check reads (`crates/app/src/timetable.rs:351–367`); full preview simulates publication.
**Alternatives considered:** Per-row requests, client-side classification, schema materialisation: reject.

### Files to change

- `crates/app/src/web/office/timetable.rs`: `VersionView`, `ListPage`, `version_view`, `build_list`, `list`, creation-refusal rendering; planned pure classifier.
- `crates/app/templates/office/timetables.html`: replace `versions`/current/draft/special sections; create/form-only branch; native history disclosures.
- `crates/db/src/timetable/slots.rs`: planned `list_many` preview projection, reusing `SLOT_COLUMNS`, `SLOT_FROM`, `slot_of`.
- `static/css/components/schedule.css`: scoped `.tt-index`, `.tt-index-current`, `.tt-periods`, `.tt-index-empty`; regenerate `static/css/components.css`, never hand-edit.
- `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl`: lifecycle/source/empty/year copy.
- Shared item 01/05 dependencies: `crates/app/src/ui.rs`, `crates/app/templates/components/week_grid.html`, `crates/app/templates/components/navigation.html`. No separate production file needed.

### Data

- Version dates/state/count/source ID: `crates/db/src/timetable/versions.rs:24–74`; source labels from the same returned rows, including a later-discarded source.
- Clock: `crates/db/src/calendar/mod.rs:118–120`; years: `crates/db/src/calendar/years.rs:16–42`.
- Slots/group IDs/names/times/rooms: `crates/db/src/timetable/slots.rs:31–101`. Missing distinct-group count comes from batched active slots. Extend preview projection with group programme and term dates for item 01's dated-day filtering.
- Holiday names/ranges/scope: `crates/db/src/calendar/exceptions.rs:20–31,69–84`; weekday configuration is already on `actor.school`.
- Five bounded feature reads: date, versions, years, batched slots, published exceptions. Existing auth/chrome adds overhead; measure the whole request, not just these reads. Target 10 ms Worker CPU, ≤50 subrequests; query count must not grow with versions. Counts describe recurring slots, not attendance or materialisation.

#### Routes

Base: `/s/{slug}/{role}/office`.
- GET `/timetables`: overview; `ViewDraftTimetable`. Validated `?day=1..7` selects the phone day server-side; without JS it reloads the same page.
- GET `/timetables?new=1`: same handler, standalone creation form without JS; additionally `ManageTimetable`. Sheet enhancement uses the same form.
- POST `/timetables`: unchanged `ManageTimetable`; errors preserve fields/open presentation; success redirects to editor (`timetable.rs:371–399`).
- GET `/timetables/{id}`: existing `ViewDraftTimetable`; GET `/publications`: existing `ViewSchedule`. GET/POST `/timetables/{id}/publish`: existing `PublishTimetable`; index only links to GET preview when permitted. No direct publish control, JSON route, or new path.

### Tests

Extend `tests/access/tests/timetable.rs`: HTTP category boundaries, superseded predecessor, active special/return, default-copy/blank/refusal, counts, no-JS form and negative roles/tenant access. Extend `tests/access/tests/budget.rs`: 200-slot/many-version fixture, fixed query count/index JS budget. Preserve `timetable_constraints.rs`, `timetable_isolation.rs`, `timetable_preview.rs`.

Extend `tests/e2e/timetable/editor.spec.ts` and `support.ts` for new creation entry/default source; add focused `tests/e2e/timetable/index.spec.ts` for both states, history, full-week/preview links, keyboard/error handling, phone layout, axe and CSP events. Keep `tests/e2e/redesign/rtl.spec.ts`, `tests/e2e/design/{a11y,csp,text-scale}.spec.ts`, `tests/e2e/students/no-hardcoded-strings.spec.ts`, `tests/e2e/budget.spec.ts`, and token/CSS budget checks passing.

### Demo, Android, risks

No default index seed change: preserve current-only demo. Busy-test fixtures add a regular cloned draft and special draft through existing guards, without publication. `tools/seed/src/demo/timetable.rs:32–40` currently yields 33 slots, not 28; compute figures. Item 01 owns weekend seed changes. `tests/access/tests/demo_template.rs` needs no table/allowlist change.

Android: defer implementation. Existing timetable administration can later reuse date/source semantics and chronological sections; no API contract change is necessary for this web slice. Coordinate the shared seven-day rendering milestone separately.

Risks: FR-024 “in force this week” is ambiguous across a midweek boundary: recommend today's card plus per-date preview. FR-028 “single primary action” conflicts with busy mockup: recommend preparation primary. The assumption “special-period timetable that [is] not published” cannot exercise FR-024 “scheduled (published, not started)”: retain unpublished demo fixtures, add an isolated published-future test fixture with cleanup. FR-025 needs an explicit no-current state. No migration is needed.

---

## 04: Rail plan research

Scope: 013 FR-037..FR-039, SC-008. Research only; no repository edits.

### 1. R-entries

#### R-04-01: Reuse the shell
- **Decision**: Preserve `layouts/app.html`, `_app_nav.html`, and navigation macros/DOM order.
- **Rationale**: School/search/nav/person already occupy separate flex children. `static/css/components/navigation.css:71–74` already gives only `.side-nav` `flex:1`, `min-block-size:0`, and vertical overflow.
- **Alternatives considered**: A fixed person overlay can cover links; a viewport-grid rewrite changes document scrolling and task-footer behaviour unnecessarily.

#### R-04-02: Correct the demo height contract
- **Decision**: In external `demo.css`, under `@media screen and (min-width:600px)`, make `.demo-strip:has(+ .app-shell)` sticky at zero, 48px tall, with `--mb-z-header`. Set adjacent shell/main minimum heights to `calc(100dvh - 48px)`; set its rail height likewise and sticky start to 48px.
- **Rationale**: Rail `navigation.css:54`, shell `navigation.css:9`, and main `pages.css:28` ignore the preceding strip (`demo.css:219–229`). Keeping the strip sticky preserves bottom alignment during document scrolling. Screen-only scope preserves print.
- **Alternatives considered**: Subtracting 48px without retaining the strip leaves a bottom gap after scrolling; global height changes violate FR-039; JS height measurement is unnecessary for this fixed strip.

#### R-04-03: Use the caption line token
- **Decision**: Scope `.demo-strip + .app-shell .side-h { line-height:var(--mb-caption-line) }` to desktop screens.
- **Rationale**: `navigation.css:421–425` sets caption size but inherits 28px body line-height. The 19px token saves 27px over three headings; the approved 900px mockup then fits.
- **Alternatives considered**: Hiding scrollbars, removing entries, shrinking reading text, or changing captions globally either hides content or changes non-demo pages.

#### R-04-04: CSS-only delivery and fallback
- **Decision**: Change only the already-linked stylesheet; add no dependency, JS, inline style block/attribute, script, template wrapper, or translation.
- **Rationale**: `layouts/base.html:22` loads demo CSS conditionally; unlayered demo rules override the component layer. Geometry works without JS. Retain existing GET search, navigation links, switcher and nonce handling (`crates/app/src/http.rs:846–851`).
- **Alternatives considered**: The mockup's inline styles are comparison-only; do not ship them. A ResizeObserver or server-generated inline CSS adds CSP and lifecycle work.

#### R-04-05: Preserve request/data contracts
- **Decision**: No new query, DTO field, API, route, migration, or seed record.
- **Rationale**: Existing shell and banner data suffice; the fix changes geometry, not permissions.
- **Alternatives considered**: Persisting banner height or fetching user/nav data again has no justification.

#### R-04-06: Test geometry on real routes
- **Decision**: Extend existing Rust/Playwright harnesses; assert bounds and scroll ownership, including JS-disabled contexts.
- **Rationale**: CSS behaviour needs a browser; live clocks/rows make whole-page pixels unstable. Rust checks preserve server markup/security contracts.
- **Alternatives considered**: Mockup-only checks miss integration; screenshots alone cannot prove which element scrolls.

### 2. Files to change

- `static/css/demo.css`: selectors in R-04-02/03, following `.demo-strip`.
- `tests/e2e/demo/entrance.spec.ts`: reuse `enter`; add focused rail geometry, scroll, CSP and no-JS tests.
- `tests/e2e/auth/navigation.spec.ts`: extend director desktop/phone checks for FR-039.
- `crates/app/tests/demo.rs`: extend `entering_as_each_persona_lands_on_that_personas_home_with_the_demo_bar` with banner-before-shell, single rail/person, external stylesheet and no-inline-style assertions.

No new implementation/test files. Leave `components/navigation.css`, `components/pages.css`, templates and generated `components.css` unchanged; no component-bundle regeneration needed (`tools/tokens/src/gen_components_css.rs`).

### 3. Data

- School identity/logo, person names, role, appearance and grants: `Actor`/`SchoolContext`, `crates/db/src/context.rs:20–70`; hydrated from `app.begin_request` at line 167.
- Rail/switcher/search DTO: `Shell::new`, `crates/app/src/page.rs:163–220`. Existing `app.my_memberships` query is `crates/db/src/context.rs:233–243`; nav entries come from `nav::items`/`nav::view` and current-page marking.
- Banner: `layout_for_actor`, `crates/app/src/page.rs:33–46`, calls `crates/app/src/demo/bar.rs:54–86`; persona/translated labels use the current actor without another query. `layouts/app.html:11–17` supplies adjacency.

Nothing missing. Same request, zero additional database calls/subrequests; no per-row queries. Keep Worker limits of 10ms CPU and 50 subrequests.

### 4. Routes

None added/changed. Existing `GET /s/{slug}/{role}/search` remains permission-filtered (`crates/app/src/web/search.rs:34–47`) and submits normally without JS. Existing navigation/switcher destinations and access checks remain unchanged.

### 5. Tests

Extend the files above, using real demo/product servers separately (`playwright.config.ts`).

- At 1440×900: rail bottom inside viewport; rail/nav `scrollHeight == clientHeight`; person fully visible.
- At 1440×760/640/400: nav genuinely overflows; scrolling it leaves school/search/person boxes unchanged. Document scrolling retains strip/rail alignment.
- Isolate phantom document overflow with shortened main content in the test; long directories legitimately scroll.
- Cover RTL/LTR, light/dark, 599/600px boundary, 390px phone, long names, 200% text, task shell, keyboard access, no-JS and CSP events. Run axe on the actual demo shell.
- Keep passing: `tests/e2e/redesign/rtl.spec.ts`, `design/{a11y,text-scale,csp,print}.spec.ts`, `security/headers.spec.ts`, `budget.spec.ts`, `students/js-budget.spec.ts`; Rust `navigation_us1.rs`, `demo_absent.rs`, `http.rs`, and `tools/tokens/tests/budget.rs`. Measure demo CSS gzip separately: `PRODUCT_CSS` excludes it.

### 6. Demo seed

None. Existing fictional personas/navigation suffice. `tests/access/tests/demo_template.rs` coverage and allowlists remain unchanged.

### 7. Android

No web CSS/API change reaches Compose. `android/app/src/main/java/com/manbitna/app/MainActivity.kt:232–257` places `DemoBar` before school content; `ui/components/Navigation.kt:384–432` already weights only the rail's scrolling navigation. Later milestone: verify native short-height/tablet chrome, footer/context access and font scaling rather than porting `100dvh` arithmetic. Android implementation is deferred; this item adds no native data contract.

### 8. Risks/spec limits

- FR-037, “below any banner”: the approved solution covers the only current banner, the fixed 48px demo strip. Future variable-height banners need an explicit height contract or a separately reviewed viewport-grid solution.
- FR-038, “only the navigation scrolls”: impossible below the combined school/search/person chrome height; never hide controls to force it.
- Demo `layouts/task.html` shares selectors. Check sticky task actions and table headers against the newly retained strip.
- Evidence already obtained on mockups: 900px nav 612/612; 640px 603/352, person bottom 628px; non-demo geometry unchanged and phone/task screenshots pixel-identical. Production tests remain to be implemented/run.

---

## 05: Reachable add actions

> **Superseded in part by X1**: no `?form=` modes, fetched modal host or POST search intents;
> page-level forms become pre-rendered sheets opened by a link. The new GET
> `/office/enrolments/{id}/end` page stays only if the end-membership form cannot be a per-row sheet.

Scope: 013 FR-016–FR-023; cross-cutting FR-040–042. Research only; tests not run.

### 1. R-entries

#### R05.1 Components and geometry
**Decision:** Reuse `page_header`/`header_band`, `.band-actions`, growing `.band-titles`, and `feedback::sheet`; add optional labelled-action and action-sheet modifiers. Keep `HeaderAction` fields unchanged.
**Rationale:** Existing flex positions actions logically; native sheets already support phones. Only action sheets become desktop panels.
**Alternatives considered:** Beside-title positioning, icon-only actions, another dialog library: rejected.

#### R05.2 Rendering and fallback
**Decision:** Share named form blocks in existing templates between standalone pages and fragments, using pinned Askama 0.16 block rendering. Typed `form` query modes select standalone forms, before existing HX roster/list branches. One user-triggered htmx GET loads a shared modal host; never preload forms per row.
**Rationale:** FR-019 requires a page, not an anchor. Bounded fetching avoids per-row dialogs.
**Alternatives considered:** CSS `:target`, per-row dialogs, new template files: rejected.

#### R05.3 Validation and completion
**Decision:** Retain server validation/transactions. Scoped 422/409 responses replace the open sheet's form body; `ui.js` focuses its first error. Success uses 204 plus `HX-Redirect`; ordinary submissions retain 303 redirects.
**Rationale:** Retaining the native dialog preserves focus containment; success reloads authoritative data.
**Alternatives considered:** Client validation alone; swapping whole pages into dialogs; manually trapping focus: rejected.

#### R05.4 Search and retained state
**Decision:** A read-only `intent=search` on existing POST endpoints preserves fields in the body; htmx updates picker results only. Carry allowlisted list context (`q`, filters, cursor, roster date, tab).
**Rationale:** Separate GET loses values; whole-form GET exposes reasons.
**Alternatives considered:** Server-stored drafts, hidden-field synchronization JS, arbitrary return URLs: rejected.

#### R05.5 Access and invitations
**Decision:** Match each trigger/form GET to its existing POST's `Action`; retain tenant/resource checks and archived-group restrictions. Initial grants are empty; validation retries preserve explicit selections.
**Rationale:** Presentation cannot broaden authority: add POST uses `ManageEnrolments`, not the page's `ManageGroups`.
**Alternatives considered:** Role-name checks; default grants; changing permission policy: rejected.

#### R05.6 CSP and persistence
**Decision:** CSS goes into existing component sources; no inline style attributes, event handlers, evaluation or new dependencies. Reuse external helpers; changed script tags carry `layout.nonce`. Preserve current CSP and htmx restrictions.
**Rationale:** `http.rs:846` and `layouts/base.html:11` already enforce the policy/configuration. No new stored entities.
**Alternatives considered:** Copying mockup scripts/styles, relaxing CSP, migrations: rejected. No migration is needed.

### 2. Files to change

Paths below are repository-relative; new files: none.

- `crates/app/templates/components/navigation.html`: `page_header`, `header_band`, labelled action links/POST controls.
- `crates/app/templates/components/feedback.html`: `sheet` optional action variant.
- `static/css/components/navigation.css`: labelled button modifier; preserve `.band`/`.band-titles` positioning.
- `static/css/components/feedback.css`: `.sheet.action-sheet`, scrolling body, persistent actions.
- `static/css/components.css`: regenerate with `tools/tokens/src/gen_components_css.rs::generate`.
- `static/js/ui.js`: scoped htmx lifecycle, native opening, error focus, opener restoration.
- `crates/app/templates/layouts/base.html`, `crates/app/templates/layouts/app.html`: nonce-bearing helper tags and modal host.
- `crates/app/src/web/office/groups.rs`: `routes`, `list/build_list/create`, `detail/build_group`, `refuse/add/assign`, `end_enrolment`, `transfer_form/transfer`; new `end_enrolment_form`.
- `crates/app/src/web/admin/people.rs`: `list`, `build`, `page_response`, `add_person`, `add_invitation`, `State_`.
- `crates/app/templates/office/group.html`, `crates/app/templates/office/enrolment_transfer.html`, `crates/app/templates/admin/people.html`: shared form blocks.
- `crates/app/templates/office/groups/_roster.html`: panel links, no inline end form.
- `crates/app/src/web/office/calendar.rs` (`show/build/respond`), `crates/app/src/web/office/timetable.rs` (`list/build_list/create`), `crates/app/src/web/admin/campuses.rs` (`list/respond/add`), `crates/app/src/web/admin/grants.rs` and `crates/app/src/web/admin/support.rs` (`list/build/add`): presentation modes.
- Under `crates/app/templates/`: `office/groups.html`, `office/timetables.html`, `office/calendar.html`, `office/calendar/_rooms.html`, `office/calendar/_programmes.html`, `office/calendar/_years.html`, `admin/campuses.html`, `admin/grants.html`, `admin/support.html`: form blocks/header actions.
- Header entry points under `crates/app/templates/`: `students/index.html`, `students/_tab_guardians.html`, `office/staff.html`, `inbox/list.html`; retain long pages and POST draft creation.
- `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl`: new labels/errors.

### 3. Data

- Group context/roster/history: `crates/app/src/groups.rs:317,346` (`Detail/load`); dates, staff choices, 31-result student search and selected-student fallback: `crates/app/src/web/office/groups.rs:485–583`. Form-only responses omit unrelated roster/history. Same file: transfer choices `build_transfer:870` (maximum 500 groups); tenant-scoped parent lookup `group_of:776`.
- People: `crates/app/src/web/admin/people.rs:273–298,514–580`: state, 30-result limits, selected-person fallback, roles, grants, dates. `crates/db/src/persons.rs:343,399` batches memberships; retain guardian-email visibility rules.
- Existing choice builders under `crates/app/src/web/`: `office/calendar.rs:280`, `admin/grants.rs:199`, `admin/support.rs:180`, `admin/campuses.rs:91`, `office/timetable.rs:265`. Missing only presentation mode, return context and fragment selection.
- No list-time N+1. Each form request loads only its required choices; retain bounds, measure CPU against 10 ms and subrequests against 50.

### 4. Routes

Prefix `B=/s/{slug}/{role}`. Changed GET modes:

- `B/office/groups?form=create`: `ManageGroups`.
- `B/office/groups/{id}?form=add|assign`: `ManageEnrolments|ManageGroups`.
- `B/admin/people?form=add|invite`: `ManagePeople|ManageInvitations`.
- `B/office/calendar?tab=…&form=…&parent=…`: `ManageCalendar`.
- `B/admin/campuses|grants|support?form=add`: `ManageCampuses|ManageGrants|ManageSupportGrants`.
- `B/office/timetables?form=create`: `ManageTimetable`; copy defaults belong to item 03.
- Existing `GET B/office/enrolments/transfer?student=…&from=…`: `ManageEnrolments`.
- Add `GET B/office/enrolments/{id}/end`: `ManageEnrolments`.

All return standalone forms without JS, fragments only on explicit enhancement requests. Existing POST paths remain; search intents write nothing.

### 5. Tests

Extend files under `crates/app/tests/`: `groups_us3.rs`, `us1.rs`, `us2.rs`, `us6_us7.rs`, `http.rs`: modes, retained values, grants, forbidden/cross-school/archived access, unchanged writes. Keep files under `tests/access/tests/`: `groups.rs`, `invitations.rs`, `request_context.rs`, `budget.rs` passing.

Extend files under `tests/e2e/`: `timetable/groups.spec.ts`, `admin/people-picker.spec.ts`, `admin/grants.spec.ts`, `admin/support.spec.ts`, `timetable/calendar.spec.ts`; new cases: logical-end headers, no-JS round trips, error/input/focus retention, Escape/return, capacity retries, wrapped siblings at 390 px/200%. Keep `design/components-feedback.spec.ts`, `design/components-navigation.spec.ts`, `design/a11y.spec.ts`, `design/csp.spec.ts`, `design/text-scale.spec.ts`, `redesign/rtl.spec.ts`, `security/headers.spec.ts`, `budget.spec.ts`, `students/js-budget.spec.ts` passing. Add real-page axe/CSP assertions.

### 6. Demo

No seed/schema changes. Existing fictional people/groups suffice; create 40-member stress fixtures in tests. Keep `tests/access/tests/demo_template.rs` unchanged and passing; retain demo invitation delivery through the existing mailbox port.

### 7. Android

Deferred milestone: reuse `GroupDetailScreen` in `android/app/src/main/java/com/manbitna/app/groups/GroupsScreens.kt` and `CreatePersonDialog`/`InviteDialog` in `android/app/src/main/java/com/manbitna/app/admin/people/PeopleScreen.kt`. Move entry points, preserve validation/date/grant state; no API/schema changes. Item 06 owns person editing.

### 8. Risks

- FR-019, “same form on its own page”: supersedes the approved mockup's `:target` fallback.
- FR-023, “Every page listed in the audit”: distinguish primary-action inventory from explicitly excluded contextual composers/corrections.
- FR-042, “no added per-row server requests”: interpret as no automatic N+1; user-invoked form GETs are necessary.
- SC-005, “at most 4 interactions”: define counting and default-date assumptions for searchable directories.
- Coordinate shared people templates with item 06; retain generic centred sheets and existing reason-clear behaviour outside action sheets.

---

## 06: People directory research

> **Resolved by the coordinator**: the FR-035 risk by X3 (spec amended); FR-032, FR-033 and FR-036
> risks by the spec amendments of 2026-12-04; the form-of-address fallback is masculine (spec
> Assumptions).

Scope: 013 FR-031–036; shared FR-040–042. Research only; no repository edits or tests executed.

### 1. Technical decisions

#### R-06.1 Components
**Decision:** Reuse `content::table`, `Cell::link`, chips, fields and native `.sheet`; one visible directory and one shared editor outside the desktop/phone representations.
**Rationale:** Removes `_people_rows.html:12–35`’s duplicated cards without redesigning Waha.
**Alternatives considered:** Inline forms recreate duplication; generic person profiles do not exist.

#### R-06.2 Rendering
**Decision:** Server-render filters, counts and editor. GET links/ordinary POST forms work without JS; htmx enhances the same routes. Fetch only on explicit edit, never background per-row requests.
**Rationale:** Rust owns permissions and validation; no client-side person database.
**Alternatives considered:** CSS-only dialogs cannot fetch/validate; thirty pre-rendered editors inflate HTML.

#### R-06.3 Enhancement/CSP
**Decision:** Extend existing `ui.js` for modal opening after swap, 422 swapping, error focus and save focus/scroll restoration. CSS handles phone docking. No dependencies, inline styles, handlers or `hx-on`; changed script tags use `layout.nonce`.
**Rationale:** htmx defaults do not swap 422; `allowEval:false` already applies.
**Alternatives considered:** New island/library, inline scripts, relaxing CSP.

#### R-06.4 Data
**Decision:** SQL facets over the unpaged audience/search population, then pagination; aggregate distinct people. Add account-link, pending-invitation, staff/student relationship flags using tenant-scoped EXISTS.
**Rationale:** Presence of email proves neither an account nor a school relationship.
**Alternatives considered:** Counting thirty rows, joining global accounts, N+1 reads.

#### R-06.5 Writes/access
**Decision:** Add a shared combined-update helper; validate both fields first, require `ManagePeople`, check guardian `ContactVisibility` for email changes, commit once. Any failure drops the uncommitted Request; render submitted values without querying an aborted transaction.
**Rationale:** `context.rs:132–142` provides rollback-on-drop. Preserve existing audit events.
**Alternatives considered:** Two HTTP saves or commits; UI-only permission checks. An omitted email means unchanged, not cleared.

#### R-06.6 Context/compatibility
**Decision:** Preserve allowlisted `q/show/filter/cursor` fields and stable row anchors; use htmx success fragments, ordinary 303 redirects otherwise. Keep legacy single-field endpoints, applying the same authorization.
**Rationale:** Avoid open redirects and breaking existing callers; coordinate the shared people-panel host with item 05.
**Alternatives considered:** Arbitrary `return_to`, full-page enhanced reloads, removing old routes.

#### R-06.7 Migration boundary
**Decision:** No migration for directory/dialog/person-field atomicity. Treat actual sign-in-address correction as blocked auth design, not a cosmetic write.
**Rationale:** See FR-035 risk below.
**Alternatives considered:** Global account UPDATE under school authority is unsafe.

### 2. Files to change

- `crates/app/src/web/admin/people.rs`: `routes`, `State_`, `PersonView`, `PeoplePage/PeopleRows`, `people_table`, `person_view`, `build/page_response`; editor GET/combined POST, contextual redirects.
- `crates/app/src/people.rs`: combined helper; `set_email` contact guard.
- `crates/db/src/persons.rs`: `PeopleQuery/PersonEntry/PersonMembership`, `PERSON_COLUMNS`, `list_people/with_memberships`.
- `crates/app/src/ui.rs`, `crates/app/templates/components/content.html`: bidi-isolated secondary names.
- `crates/app/templates/admin/people.html`, `crates/app/templates/admin/_people_rows.html`: directory/panel integration; reuse existing template for full-page editor.
- New: `crates/app/templates/admin/_person_edit.html`, one form shared by full-page/fragment responses.
- `static/css/components/pages.css`: replace `.people-cards/.person-title-form`; add `.people-directory/.people-editor`. Regenerate `static/css/components.css` using tokens generator.
- `static/js/ui.js`; shared `crates/app/templates/layouts/app.html`, `crates/app/templates/layouts/base.html`: enhancement hooks/nonces, coordinated once with item 05.
- `locales/ar.ftl`, `locales/fr.ftl`, `locales/en.ftl`: labels, hidden-contact state, warning/errors.

### 3. Data and request budget

`db/persons.rs:237–247` supplies names/email/address/guardian flag; `:399–498` bulk-loads memberships, latest invitations and grants. Extend that bulk SELECT with `m.account_id IS NOT NULL`; never reveal account IDs. Add staff/student EXISTS to the person SELECT (`:330–383`).

Use one counts+page CTE with a LEFT JOIN sentinel for empty pages, retaining bulk membership/grant reads. Replace misleading summary inputs (`db/summaries.rs:64–75`). Avoid invitation-picker queries on list/fragment requests: `web/admin/people.rs:535` currently performs them unnecessarily; item 05 owns lazy invitation forms. Measure constant round trips, ≤50 subrequests and 10 ms Worker CPU; do not infer CPU from native timing.

### 4. Routes

- GET `/s/{slug}/{role}/admin/people`: add `filter`; `ViewPeople`; ordinary GET search/paging.
- GET `/s/{slug}/{role}/admin/people/{person_id}/edit`: `ManagePeople`, tenant lookup; full-page form without JS, editor fragment with htmx.
- POST `/s/{slug}/{role}/admin/people/{person_id}`: combined save; same-origin, `ManagePeople`, email disclosure guard; 422 retained form or 303 contextual return.

### 5. Tests

Extend `crates/app/tests/us1.rs`, `students_us2.rs`, `us4_us5.rs`: atomic failure, audits, no dispatch/account creation, hidden-contact writes/markup, tenant negatives, preserved membership actions.

Extend `tests/access/tests/students_people_email.rs`, `form_of_address.rs`, `budget.rs`: safe facets, truthful links, multi-role deduplication, rollback and constant-query growth.

Update `tests/e2e/admin/people-picker.spec.ts`, `auth/staff-invite.spec.ts`, `admin/revocation.spec.ts`’s card selectors; new `tests/e2e/admin/people-edit.spec.ts`: combined save, 422 values/focus, no-JS, filters/pagination, 200% text, keyboard/Escape, 390/1440 RTL and French LTR, axe.

Keep `redesign/rtl.spec.ts`, `design/a11y.spec.ts`, `design/csp.spec.ts`, `security/headers.spec.ts`, `tests/e2e/budget.spec.ts` and `tools/tokens/tests/{budget,check}.rs` passing.

### 6. Demo

No seed change needed: `tools/seed/src/demo/personas.rs:55–96` already provides linked accounts/pending invitation; people without accounts exist. Create unset-address scenarios in test fixtures: `demo/mod.rs:579` intentionally gives every adult an address. No new tenant table; `tests/access/tests/demo_template.rs` coverage/allowlist stays unchanged.

### 7. Android

Defer UI implementation, not parity: 001 FR-025 still applies despite 013 FR-043 naming only timetable/attendance. Later milestone needs the same safe DTO/facets and combined-update JSON contract; preserve existing email API meanwhile.

### 8. Spec risks requiring coordinator resolution

- FR-035: “sign in with the new address.” Existing `db/persons.rs:161–201` changes only `persons.email`; OTP reads global `accounts.email` (`0007_entry_functions.sql:170,208`). Accounts are inaccessible to the app (`0003_people_memberships.sql:26–38`) and shared across schools. Keeping this promise needs a separately authorized recovery design and an unavoidable scoped-function migration, revoked from PUBLIC and allowlisted in `tests/access/src/lib.rs`; do not silently modify global identity.
- FR-033: “counts MUST include only people whose email the viewer may see” makes “all” differ from visible name rows. Clarify contact-dependent facets versus every count.
- FR-032: “invited (pending)” omits queued/expired/revoked invitations. Recommend account-link precedence, pending-only invited facets, and truthful terminal reasons in contextual details.
- FR-036: “edited row in view” conflicts with preserving a missing-email/address filter after completing that field. Recommend retaining filter and a saved-person confirmation/link.
- “Existing neutral fallback” is incorrect: `crates/app/src/page.rs:111` uses masculine wording when unset.

---

