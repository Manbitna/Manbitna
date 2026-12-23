# Implementation Plan: Spotlight search and actions

**Branch**: `spotlight-search-actions` | **Date**: 2026-12-22 | **Spec**: [spec.md](spec.md)

## Summary

One school-scoped field that finds permitted records and pages and starts tasks in their existing
workflows. The server matches and ranks in `crates/domain`; web, Android, iPhone and the director
MCP present the same answer. The founder approved the design with all four recommendations
(2026-12-22) and asked for delivery in stages.

| Stage | Scope | Requirements |
|---|---|---|
| 1 | Entry points and interaction, people, pages and records, task entries with their target, synonyms and either-order matching, spelling suggestion, ranking by text, intent, context and urgency, access rules | FR-001–008, 010 (without Use), 011 (without pins), 018–022 |
| 2 | Typed dates, amounts and audiences, editable parts, review inside the owning workflow | FR-009, 013–017 |
| 3 | Pins, usage ranking and its controls | FR-012, Use signal of FR-010 |

The first design sections describe stage 1 as built; [Stage 2](#stage-2-typed-dates-amounts-and-audiences) follows. Stage 3 gets its own plan update and tasks before it starts.

## Technical Context

- **Language**: Rust on Cloudflare Workers, Askama + htmx, Kotlin/Compose, Swift/SwiftUI.
- **Storage**: none new in stage 1 (reads only, no migration). Stage 3 adds preference tables.
- **Testing**: `cargo test` (domain, app, access suite), Gradle and XCTest.
- **Constraints**: 10 ms CPU, at most 50 subrequests (target 5 database round trips), 30 KB of
  compressed JavaScript in total, apps under 15 MB, no new dependency.
- **Performance** (SC-003): the field opens without a request; records refresh 300 ms after the last
  key from two characters; tasks and pages answer from the first character.

## Constitution Check

| Principle | How |
|---|---|
| I Arabic first | Titles and synonyms are Fluent messages; matching uses `arabic::normalise`. |
| II One school | Candidates come only from queries in the request context. |
| III Access | Every candidate comes from an existing permission-checked query; an action is offered only when `domain::can` allows it for that target. Destinations re-check on open. |
| IV History | Nothing is written. |
| VI Per school | Digits, language and labels from the school and the person. |
| VII Phone first | All three clients in the same stage. Notifications: none (FR-022). |
| VIII Simplicity | No new dependency, table or layer. |

No violations.

## Design

```text
crates/domain/src/spotlight.rs   task registry, tokens, scoring, spelling, ranking (pure)
crates/app/src/spotlight.rs      gathers permitted candidates, calls domain, builds targets
crates/app/src/web/search.rs     /s/{slug}/{role}/search: page fallback and palette partial
crates/app/src/api/home.rs       GET /api/v1/m/{membershipId}/spotlight
static/js/spotlight.js           dialog, ⌘/Ctrl K, arrows, Tab, Escape
android .../home/SearchScreen.kt, ios .../Pages/Search   present the server answer
```

- One endpoint answers all states: empty query (shortcuts), query, "choose a target for task X",
  and "tasks for record Y". See [contracts/openapi.yaml](contracts/openapi.yaml).
- `GET /search` stays unchanged: released app builds call it.
- Targets reuse the 012 `Target` (`screen`, `id`, `query`, `webPath`), with new `screen` values.
- The web dialog loads its content from the server; without JavaScript the rail form still opens the
  search page (025 FR-006).
- Context (FR-010): the client sends the open pupil as `student=`; the server derives the teacher's
  current lesson itself.

## Task destinations in stage 1

A task is listed only when its page exists for that role.

| Target | Tasks |
|---|---|
| Pupil | profile, today's register or attendance history, behaviour note, presence request, guardians (call or message), memorisation progress, timetable, payer account for payment and receipts |
| Guardian | record, call, children |
| Staff | record with timetable, report absence |
| Group | roster, today's register, extra session, presence request, progress |
| Today's lesson | register, cover and changes |
| Payment or receipt | view and reprint |
| Announcement or conversation | open |
| School | enrol, invite, create group, publish notice, timetable, today's absences, messages, notifications, settings, finance, inventory, suggestions |

**Not covered**: a room schedule and availability page does not exist, so rooms are not listed until
one does. Opening a payment correction stays on the payer account.

## Stage 2: typed dates, amounts and audiences

Founder decisions (2026-12-22) are in the spec's Clarifications. No new table, column, dependency or
JavaScript library. One pull request, on top of stage 1.

### Flow

The server reads the typed values; clients only show what it returns.

```text
q ─▶ domain::spotlight_values  takes out date, amount, recipient words ─▶ remaining words
  ─▶ domain::spotlight::rank   matches the remaining words as in stage 1
  ─▶ app::spotlight            attaches values to eligible tasks, expands lessons, payers, groups
  ─▶ answer                    rows + parts (the editable recognised values)
```

- A **part** is one recognised value: its label (absolute date with weekday, amount with currency,
  recipient type), a problem when it cannot be used, the query without it, and replacement queries
  when a choice is needed. A client edits a part by putting one of those strings in the field, so no
  client parses anything.
- A value no task can take stays a part with a problem and the task rows are withheld. It is never
  dropped (FR-009).
- `validUntil` is the next school midnight. A client past it asks again instead of opening a row
  (FR-013).

### Values

| Value | Read as | Asks when |
|---|---|---|
| Date | أمس، اليوم، غدا (and en, fr words), d/m, d/m/y, y-m-d, day and school month name; either digit set; school timezone | invalid day, two dates, or d/m closer in the neighbouring year |
| Amount | only beside a payment word; `domain::money::parse` with the school's minor units; school currency words ignored | zero, negative, too precise, two numbers, another currency, a separator that could be grouping, or a number that is also a visible record number |
| Recipients | «أولياء», «تلاميذ» beside a message word; otherwise the person chooses | missing |

### Destinations

| Task (with its value) | Who | Destination and prefill |
|---|---|---|
| Attendance of a pupil on a date | staff | one row per eligible lesson (group, subject, time, open or submitted); register with `student`, `mark=absent` |
| Timetable of a pupil, child or teacher on a date | as stage 1, office for a teacher | the week holding the date, that day selected |
| Cancel or move a lesson on a date (today or later) | office | the lesson's change form (web `office/sessions/{id}/change`, apps the change sheet in Changes) |
| Cover a lesson on a date | cover desk | the cover options of that lesson; only lessons the desk lists (a reported absence), else the teacher absence row |
| Report a teacher's absence on a date | office, cover coordinator | the absence form with teacher and date |
| Payment with an amount | finance | payment form with `amount`; several payers give one row per payer, none gives the payer list |
| Notice to a group or year | those who may compose | unsaved composer with groups and recipient type; «all of them» first, then each group |
| Message about a pupil | those who may compose | announcement to the pupil's guardians, or the existing guardians tab for a private call or conversation |

A destination that no longer permits the action (a locked register, an ended cover window) keeps its
own behaviour: view, correct or refuse. Without a typed value every stage 1 row is unchanged.

### Client work

- **Register highlight**: scroll to the pupil, mark the row, emphasise the suggested mark and announce
  it. No write on open: web `register.js` and both apps save only on a tap.
- **Unsaved composer**: the apps already compose without a draft (`routeId` none); prefill that state
  without marking it dirty. The web gets `GET inbox/compose` rendering the composer without a draft;
  the first save creates it.
- **Payment form**: the web already fills `?amount=`; the apps' forms take an initial amount.

### Constitution check

Reads only, so II, III and IV hold as in stage 1; every new target uses a permission the destination
already checks. VII: all clients in one pull request; no notification (FR-022). VIII: no new
dependency or table. Round trips: dated and payer expansion add at most two; the budget stays 7 of 50
subrequests. Query strings are never logged (route templates only) and pages with an amount are sent
`no-store` (FR-020).

### Not covered

- Group timetable: no dated group page is wired as a task.
- Hijri dates typed by hand, weekday names, "next week".
- Reach count in the field: the composer's existing review shows labels, school and unique count.

## Structure decision

No new crate. Domain module, one app module, existing client folders.

## Complexity Tracking

None.

## Amendment 2026-12-23: phone surface and combined roles

Story 6, FR-002, FR-003, FR-011, FR-023, SC-008; constitution 1.12.0.
[Mockup](../../design/mockups/045-spotlight-surface/index.html) (layout A).

### Combining roles without new SQL

A membership is one role, and `app.begin_request(token, membership)` already sets the context for any
of the account's memberships. So the server runs the existing `spotlight::run` once per active
membership of the same school, each in its own transaction under its own context, and merges the
answers in a pure function. No query, policy or function changes, so no role's grant can widen
another's.

```text
my_memberships(token) ─ keep the school of the request
  ─▶ for each: begin(membership) ─▶ spotlight::run ─▶ commit
  ─▶ domain::spotlight::merge(active first) ─▶ rows with membershipId + roleLabel
```

- The school comes from the request's own membership, never from the client.
- A membership that fails `begin_request` contributes nothing. A database error fails the whole answer.
- Merge: tier first, then the active role, then the existing order. FR-011 limits apply after the
  merge. `total` is the sum. Parts and suggestion come from the active role; another role adds them
  only when the active one has no rows.
- Idle shortcuts: the active role's, then the others'. Identical page rows keep the active one.

### Contract

See [contracts/amendment-2026-12-23.md](contracts/amendment-2026-12-23.md). Combining is opt-in
(`roles=all`), so installed app builds, which cannot switch before opening, keep one role. The
director MCP never sends it.

### Clients

| Client | Work |
|---|---|
| Web | Send `roles=all` from the dialog and the search page. A row's `webPath` already carries its role, so following it switches. Narrow sheet: field under the list, close button, no header. Desktop keeps its dialog. |
| iPhone | Field and close button outside the `ScrollView`, at the bottom; focus once on open. This fixes the keyboard reopening. Hide navigation and tab bars on Search. Tiles, best-hit actions, chip. Before opening another role's row, `switchContext`, then open only if it succeeded. |
| Android | Field moves below the list with `imePadding`; dragging hides the keyboard. Hide the shell bars on Search. Same tiles, actions, chip and `switchContext`. |

A chip task or a browsed record from another role sends `as={membershipId}`; the server accepts only a
membership of the same account and school.

### Constitution check (1.12.0)

| Principle | How |
|---|---|
| II One school | Memberships are filtered to the request's school before any read. |
| III Access | One context per run; merge sees only permitted rows. The exception is used by the signed-in search alone. |
| IV History | Nothing is written. |
| VII Phone first | Web, Android and iPhone in one change (017 FR-003). |
| VIII Simplicity | No migration, table or dependency. |

No violations.

### Limits to prove first

- **CPU (10 ms) and subrequests (50)**: cost grows with the number of roles. A run is about 7
  subrequests, so six roles stay under 50. CPU is not known: measure a three-role director before
  building the clients. If it does not fit, the fallback is one request per role from the client.
- **Database leases**: the runs are sequential on one connection.

### Delivery

1. iPhone keyboard fix (bug under FR-003), with a test. Can ship alone.
2. Server: merge, `roles=all`, `subject`, `as`, access tests. Measure.
3. Web, iPhone, Android surface and role switching.
