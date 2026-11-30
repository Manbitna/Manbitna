# Quickstart & validation: 004 Teacher absence, cover and student attendance

How to run feature 004 locally and prove it works. Data shapes are in [data-model.md](data-model.md);
interfaces are in [contracts/](contracts/); decisions are in [research.md](research.md). Setup, run and
infrastructure commands are those of
[001 quickstart](../001-school-workspace-access/quickstart.md) and are not repeated.

## Prerequisites

- Everything 001 requires, plus the 002 and 003 fixtures loaded (the 32 active Sidr pupils, the five Sidr groups,
  the staff and the published timetable) because registers and cover depend on them. Build order: 001, 002, 003,
  004; 004 adds no pupils, groups or staff of its own.
- **Fictional data only**: never point any of this at real school data.
- Playwright with a Chromium and a WebKit browser (the offline checks use `context.setOffline`).
- An Android device or emulator for the offline test (airplane mode).

## Setup

```bash
# Migrations for 004 are applied with the others
cargo run -p migrate -- up
# Fixtures: 001 + 002 + 003 + the 004 additions below (added to tools/seed by 004's own tasks)
cargo run -p seed -- fixtures --with-attendance
cargo run -p devserver                    # http://localhost:8787, dev mailer prints codes
```

### Fixture additions (`tools/seed`, added by 004's own tasks)

The cast is the one shared with the 002 and 003 quickstarts. Dates are relative to the test clock (`Clock` port), so
scenarios are repeatable. Sidr teaches Sunday–Thursday (Friday–Saturday weekend) and the test day is a Sunday; Nour
(Saturday–Sunday weekend) teaches Monday–Friday and its test day is a Monday.

| School | Addition |
|---|---|
| مدرسة السدر (`daily`, release on submission, window 1 teaching day, cutoff 10:00) | Uses 003's groups: «الأولى أ» (25 pupils; Amina teaches it at 08:00) and «الثالثة أ» (Amina at 10:00 on the test day); Amina's own child **سلمى** is in «الثانية ب», taught by 003's second teacher. 004 adds: a **cover coordinator** (the timetable manager, a teacher-role membership); 003's **morning teacher** (available Sunday–Tuesday mornings, so free at 08:00 on the test Sunday) as the "free teacher", the second teacher as "a teacher with a session at 08:00", 003's **afternoon teacher** as "available only in the afternoon"; 003's **external substitute** with no account; **Yusuf** as the occasional substitute; an administrator holding `contact_visibility` (002's desk administrator) and one without it; guardians flagged to receive attendance updates, one not flagged, one whose link has ended (002's Benali and Amina links) |
| مدرسة النور (`per_session`, office release, window 0, Europe/Paris, cutoff n/a, grace 15) | 003's first Nour group, which meets four sessions a day (Monday–Friday), so daily and per-session counts can be compared with Sidr; **Yusuf as a regular teacher** (003); a day that crosses a daylight-saving change; its own director and administrator |

## Run

```bash
cargo test -p domain -- attendance_ absence_ cover_    # pure rules: expected registers, window, merge, eligibility
cargo test -p access-tests -- attendance_ cover_ absence_   # access matrix, isolation, immutability, outbox
npx playwright test tests/e2e/attendance-*.spec.ts    # register online and offline, cover desk, family view, RTL
npx playwright test tests/e2e/budget.spec.ts          # JS budget including the register island and the worker
(cd android && ./gradlew test connectedCheck -Pandroid.testInstrumentationRunnerArguments.class=com.manbitna.app.attendance)
```

## Validation scenarios

| # | Scenario | Steps | Expected outcome | Spec |
|---|---|---|---|---|
| V1 | Report and confirm an absence | As Amina on a phone, report an absence from 07:30 to 11:00; as the cover coordinator (a teacher membership, from `/teacher/cover/absences`), open the absence and confirm | Before confirmation the office and the director see the two sessions (08:00, 10:00) as pending confirmation; after it both are listed as `pending` with group, time, room. The director home counts them as uncovered. The `absence.reported` outbox row carries ids only; `db::absences::report_audience` returns the coordinator and the directors (the administrators when no coordinator is designated) | US1, FR-001, FR-002, FR-004 |
| V2 | Office enters on behalf, late | As the administrator, enter an absence for Amina that started an hour ago | The late reason is required and refused when empty; the record shows who entered it and for whom, with `entered_after_start` | US1-2, FR-011 |
| V3 | Overlap | Report a second absence overlapping the first | `absence_overlaps` with the existing id; nothing created | data model |
| V4 | Cover options | Open the options for the 08:00 session | Free teacher suggested; the teacher with a session at 08:00 and the afternoon-only teacher appear under "others" behind an override; Amina herself is blocked; an external substitute is listed with "no account" | US2-1, FR-006 |
| V5 | Assign, publish, substitute view | Assign the free teacher (003's morning teacher); sign in as that teacher | Cover session appears on their phone with group, room, roster and attendance action (read through `app.session_teacher_of_record`; `sessions.teacher_id` is unchanged); Amina's usual sessions next week are unchanged; the cover is documented on the session; `cover.decided` event written | US2-2, US2-4, FR-008 |
| V6 | Override needs a reason | Assign the busy teacher without and with an override reason | Refused with `override_reason_required`, then accepted with `override_flags = [busy]` stored | FR-006, R9 |
| V7 | Uncovered stays listed | Leave the 10:00 session undecided; reload the desk and the director home | It stays `pending` and counted. After "uncovered, decided" with a note it moves to that state and still shows on the desk | US2-3, FR-005, SC-003 |
| V8 | Cancel excludes the register | Cancel the 10:00 session through the desk (and try a session that already has marks, and, in Sidr, the anchor session of a register that already exists) | Session status becomes cancelled through 003's `db::sessions::cancel` with reason `teacher_absence` (the one with marks, and a daily register's existing anchor, are refused with `session_has_marks`; Amina's own sessions are not rewritten), it is absent from expected and outstanding registers, no pupil is counted absent | US2-5, FR-015, FR-021, SC-005 |
| V9 | Two users, one session | Two office users open the options for the same session; both assign different substitutes | One succeeds; the other receives `cover_conflict` and sees the current assignment and who made it | edge case, R9 |
| V10 | Change needs a reason | Replace an assignment; then remove the substitute after the session has started, once as a new decision "uncovered" and (on another session) as "cancelled" | Reason required each time; removal is a new decision, not a separate operation; the old assignment ends with cause `replaced`; history shows every decision with actor and time; the earlier substitute loses access at once; the "uncovered" session is back on the desk and can be assigned again | FR-011, R7 |
| V11 | External substitute | Assign the external substitute with an invitation email | Invitation sent for the cover window only; after acceptance the person sees only the covered session; the membership has `ends_on` = the day after the window closes (half-open), so it covers the closing day and no later one | FR-007, FR-009, R11 |
| V12 | Announcement rights | Assign with "allow announcements" | A `cover_announcements` grant scoped to the group exists until the window closes and is revoked when the assignment ends; by default none exists | FR-010 |
| V13 | Take attendance (SC-002) | On a phone viewport, open «الأولى أ»'s 25-pupil roster, mark two absent and one late, use "mark remaining present", submit; time it | Only unmarked pupils became present, the absent marks are kept; status submitted and the session (Sidr is `daily`: the anchor session) becomes `taught` (`app.lock_session(…, true)`; the register's first sync called `(…, false)`); under 2 minutes without help | US3, FR-014, SC-002 |
| V14 | Untouched versus in progress | Open a roster and leave; mark three pupils and leave | No pupil counts as absent in either case; the first is untouched, the second in progress; both appear in outstanding after the due time | US3-1, FR-015, FR-021 |
| V15 | Offline submit | Load the register, set the browser offline, mark all pupils, submit; go back online | The indicator shows `saved_local` and "submitted on this phone, not yet received"; after reconnecting it shows `sending` then `sent` with the server time; the school sees the register. On Safari for iPhone (no Background Sync) the indicator stays `saved_local` until the page or installed app is opened again | FR-016, US3-4, R3, R5 |
| V16 | Lost response | Drop the response of a sync request after the server processed it; the client retries | The retry returns the stored response with `replayed: true`; no mark is duplicated or changed; one `register.submitted` audit event | R3 |
| V17 | Second submission | Submit from the office while the teacher's offline batch is queued; the teacher reconnects | The teacher's batch gets `register_submitted`; nothing is overwritten; the differing marks are offered as corrections with a reason | R3 |
| V18 | Roster grew offline | A pupil enrolled effective today after the roster was cached; the teacher submits offline | `roster_incomplete` with the missing pupil and the new roster; the register stays in progress; marking that pupil and resubmitting succeeds | R3, R2 |
| V19 | Future enrolment | A pupil enrolled from tomorrow | Not on today's roster; on tomorrow's | edge case, FR-012 |
| V20 | Correction window | As the teacher correct a mark with a reason the next teaching day; try again two teaching days later; then as the administrator | Accepted with reason (original kept, actor, time); after the window refused with `correction_window_closed`; the administrator may at any time. Sidr and Nour differ (1 day versus the same day) | US3-3, FR-017, R6 |
| V21 | Excuse conversion | As the teacher, change absent to excused after a family call; then as the administrator | Refused for the teacher (not in `excuse_conversion_roles`); accepted for the administrator; the history shows both marks | FR-025, US4-2 |
| V22 | Outstanding registers | Leave one of five registers unsubmitted; open outstanding as the administrator; remind | Exactly that register is listed with its teacher; reminder writes `register.reminder`; a second reminder in the same clock hour gets `rate_limited` (the `dedupe_key` of data-model "Attendance outbox"). The totals line over the last 10 teaching days gives the submitted-on-time rate (SC-001) | US4-1, FR-018, SC-001 |
| V23 | Attendance modes | Compare the same timetable shape in Sidr and Nour; change Sidr's mode and look at yesterday | Daily: one register per group per day; per session: one per session. A cancelled session expects no register. The mode change applies from the next day; past dates keep their old expectation | US7, FR-019, R14 |
| V24 | Release policies | Submit with one absence in Sidr (release on submission) and in Nour (office review) | Sidr: the flagged guardian sees the absence at once and an `attendance.visible` event exists; Nour: nothing visible until the office releases; then visible. The unflagged guardian sees the mark but gets no event; the guardian whose link ended sees nothing | US5, FR-022, FR-023, R12 |
| V25 | Two sessions, two marks | A pupil present in session one and absent in session two (Nour) | The guardian sees both, per session; in daily mode (Sidr) one entry for the day | US5-2, FR-020 |
| V26 | Call a guardian | From the absent-pupils list as the administrator with `contact_visibility`, tap the pupil, then call; record "no answer"; then acknowledge a notice for the same child as a guardian | Two taps to the call; name and relationship shown above the call button; the attempt is stored with a number **reference**, not the digits; the contact event and the acknowledgement appear as two distinct events. Without `contact_visibility` the operation is refused and no number is returned | US6, FR-024 |
| V27 | Access: negative cases | `cargo test -p access-tests -- attendance_ cover_ absence_` | Every case of research R17 passes: expired and removed substitutes, the absent teacher after cover is published, an unlinked child and sibling, unreleased and cancelled data, teacher-who-is-a-parent (Amina), no number without the grant, other school | Constitution II, III; SC-006, SC-005 |
| V28 | Immutability | Run the immutability tests as `manbitna_app` | UPDATE or DELETE of a submitted mark, a correction, a decision's identity fields, a submitted register's status, a contact outcome already set: all fail | Constitution IV |
| V29 | Audit trail | After V1–V26 review the audit page | Every absence report, edit, confirmation, withdrawal, amendment, cover decision and change, submission, release, correction (with reason), settings change and contact attempt is listed with actor, time and reason | Constitution IV |
| V30 | Evidence only | Read `absence_evidence_v` and `cover_given_v` as the 007 test role; inspect 004 migrations | The views list absences and cover given; no 004 object references pay or tuition tables and no operation changes any amount | FR-003, R15 |
| V31 | Budgets | Run the register fetch, a 25-pupil submit and a cover decision against the devserver and the staging Worker | At most 5 ms CPU and 5 round trips each (hard limit 10 ms, 50 subrequests); the 30 KB JS budget passes with the island and the worker counted | Constitution (Technology Constraints), R16 |
| V32 | Android offline | Airplane mode on a device: open the prefetched register, mark, submit, kill the app, restore the network | The app opens to the register in under 2 s from the local store; the queued batch sends with WorkManager; the indicator ends at `sent`; nothing is lost across process death | FR-016, R4 |
| V33 | Purge | Sign out; wait past 72 hours (test clock) with a stale cached roster; try with an unsent batch | Caches, rosters and the IndexedDB stores are cleared on sign-out and after 72 hours; an unsent batch is never purged silently and the screen asks the person to send or discard it | R4, R5 |
| V34 | Arabic review | Show the register, the cover desk, the absence screens, the call sheet and the family attendance (web and Android, both fixture schools) to an Arabic-speaking school user | No direction, wording, digit or truncation defects; mark labels read naturally; notification texts reviewed with 005 | Constitution I |

## Done when

All scenarios V1–V34 pass. The access-matrix, isolation and immutability suites are green in CI. The
JS-budget and the CPU/round-trip checks pass. Constitution Check items are re-confirmed in
`checklists/validation.md` (the project pushes to `main` without pull requests).
