# Quickstart & validation: 003 Staff, groups and weekly timetable

How to run feature 003 locally and prove it works. Data shapes are in [data-model.md](data-model.md);
interfaces are in [contracts/](contracts/). Setup, tooling and the run commands are the ones in
[001 quickstart](../001-school-workspace-access/quickstart.md); only what is new is listed here.

## Prerequisites

- Everything in the 001 quickstart, with 001 and 002 built (003 needs their tables, fixture students and the
  person-keyed phone numbers). Build order: 001, 002, 003, 004.
- PostgreSQL 17 with the `btree_gist` extension (created by 001's first migration; Neon provides it).
- **Fictional data only.** Never point any of this at real school data.

## Setup

```bash
# 1. Schema: 003 migrations come after 001 and 002
cargo run -p migrate -- up

# 2. Fixtures: 003's own seed step group, `scheduling` (in tools/seed), adds the 003 data on top of 002's people
#    (dates are relative to the day you seed). V1 starts from nothing, so it runs on a school seeded with
#    `cargo run -p seed -- fixtures --skip scheduling`; every other scenario runs on the full seed.
cargo run -p seed -- fixtures

# 3. The queue consumer and the scheduled dispatcher (one `*/10 * * * *` tick, `crates/worker/src/schedule.rs`) run in the
#    devserver too, so generation windows complete locally
cargo run -p devserver
```

The 003 fixtures, added to `tools/seed` by 003's tasks (on top of 001's schools and 002's people; the cast is shared
with the 002 and 004 quickstarts):

- **مدرسة السدر** (Fri–Sat weekend, Africa/Algiers):
  - one academic year with three terms and a five-day holiday (a **draft** exception: publishing is V2, in US5);
  - programmes: full-time classes (default days, Sunday–Thursday), Arabic (Saturday and Monday), Qur'an circle
    (Wednesday and Saturday);
  - rooms: غرفة ١، غرفة ٢، غرفة ٣، قاعة القرآن;
  - staff: Amina (regular); a second regular teacher (no `contact_visibility`, a session at 08:00); the **morning
    teacher** (available Sunday–Tuesday mornings only); the **leaving teacher** (employment ends on a set date); an
    **afternoon teacher** (13:00–17:00); Yusuf (occasional, with an end date); an **external substitute** with no
    account;
  - five groups: «الأولى أ» (full-time, Amina, 08:00–09:00, 25 students), «الثانية ب» (full-time, the second
    teacher, 12 students including سلمى, Amina's daughter), «الثالثة أ» (full-time, Amina, 10:00–11:00, 10 students),
    «العربية للمبتدئين» (Arabic, 8) and «حلقة القرآن» (Qur'an, 8), built from 002's 32 active Sidr students (003
    creates no students);
  - one published regular timetable and no draft.
- **مدرسة النور** (Sat–Sun weekend, Europe/Paris): two terms, one programme, two groups (the first meets four times a
  day, Monday–Friday), Yusuf as a regular teacher, and a special timetable that crosses the next Europe/Paris daylight-saving
  change.

## Run

```bash
cargo test --workspace                          # domain, SQL constraints, reconcile, access matrix, isolation
cargo test -p access-tests --test access -- timetable::      # the 003 negative-access suite (research R15)
npx playwright test tests/e2e/timetable          # editor, preview, publish, family and teacher views, RTL screenshots
(cd android && ./gradlew test connectedCheck)    # view-models and Compose tests for the 003 screens
```

## Validation scenarios

Scenarios are validated in story order (US1 to US6), and some only pass in full once a later story exists. Each such
scenario says where it completes: **V2** needs publishing and withdrawing holidays (US5); **V4** and **V5** have
session parts that need US4 and US6; **V18** has marked-change parts that need US5. Dates written in scenarios are
examples: use dates relative to the day you seed (V7).

| # | Scenario | Steps | Expected outcome | Spec |
|---|---|---|---|---|
| V1 | Set up the year | On Sidr seeded with `--skip scheduling`, as the administrator, create the year, three terms, a holiday draft from 10 to 14 March (stored as `[10 March, 15 March)`; the form asks for the last day), two programmes and four rooms. Then try to add a full-time slot on a Friday, and an Arabic slot on a Saturday | The Friday slot is refused (`outside_teaching_days`); the Saturday Arabic slot is accepted; all items are offered when creating groups and slots | US1, FR-001–FR-003 |
| V2 | Holiday leaves no sessions (end to end in US5; US1 only drafts it, US4 supplies sessions and US5 publishing) | On the full seed, open the seeded holiday draft (or draft a new one), preview it, publish it | The preview counts affected teachers, students and guardians; afterwards no session on 10–14 March has status `scheduled` or `changed` (they are `cancelled`, reason `holiday`), and families see a holiday banner, not cancelled rows. Withdrawing the exception restores the sessions it cancelled | US1-2, FR-014, FR-015 |
| V3 | Staff directory | Add three teachers with different availability and a phone number each. Open the directory as the administrator without `contact_visibility`, then with it. Sign in as a teacher and open a colleague's record | Without `contact_visibility` no phone number appears in any page or API response; with it the number (002's `contact_numbers` row of the staff person, written through 002's number change) does. The teacher gets 403 on the colleague. No page, response or export contains a pay field | US2, FR-004, FR-005, FR-007 |
| V4 | Availability warning | Assign the Sunday–Tuesday teacher a Wednesday slot | The slot saves with the warning `teacher_outside_availability`; nothing is blocked | US2-2 |
| V5 | Staff end date | End a teacher from a date a few weeks ahead (the spec's 31 January is an example); plan the following month. The ending and the assignments part run in US2; the session parts run once US4 and US6 exist | The teacher is not offered for slots after that date; sessions before it still show the name; sessions after it appear on the office "needs a teacher" list as `teacher_ended`; the teacher's assignments ended the same day | US2-1, FR-004 |
| V6 | Groups and memberships | Add the same student to an Arabic group (Saturday) and a Qur'an circle (Wednesday). Next month, transfer them to a later Arabic group. Over-fill a group of capacity 10 | Both rosters list the student today; from the transfer date only the Saturday roster changes; the Wednesday group, past sessions and the old group's history are unchanged. The 11th add is refused with `capacity_exceeded`, then accepted with a reason, which is recorded | US3, FR-008–FR-010, SC-004 |
| V7 | Effective dates | Try to add a student or publish a timetable with a start date before today. Record a teacher assignment from yesterday within the active stint, then try a date before that stint. | The student and timetable requests return `effective_date_in_past`. The valid assignment is saved from yesterday. The invalid assignment shows a localised date error and retains the form. | R6, FR-008a, FR-009 |
| V8 | Block double-booking | In a draft, add Amina to group B at 08:30 while she teaches group A 08:00–09:00 on the same day. Then book one room twice, then one group twice | Each is refused with `slot_clash` naming what is booked and when. 09:00 after 09:00 is accepted (half-open ranges) | US4-1, FR-012 |
| V9 | Student overlap is flagged | Put one student in two groups whose slots overlap | The slot saves with `student_overlap` and a count; the check and the preview list it; nothing is blocked | FR-012, edge cases |
| V10 | Teacher not assigned | Put a teacher on a slot of a group they are not assigned to | Refused with `teacher_not_assigned`; the web form offers "assign and continue" | R3 |
| V11 | Drafts stay private | With a draft open, sign in as a teacher and a guardian and open the schedule | They see the currently published timetable; draft URLs are 403 | US4-3 |
| V12 | Preview and publish | Publish a regular draft that moves two slots, from next Sunday | The preview lists teachers, groups and counts of students and guardians; the first 14 days exist right after publishing; a banner shows generation progress and ends when the last window is done; each teacher and student sees only their own sessions. Archiving a group that now has sessions is refused with `group_in_use` | US4-2, FR-013 |
| V13 | One-off room change and cancel | Move Wednesday's Arabic session to غرفة ٣, cancel Thursday's Qur'an session, publish both on their own (time it) | Published in under 3 minutes without help; only that Wednesday shows غرفة ٣ and the next Wednesday shows the usual room; the cancelled session is not in expected attendance or the "missing register" count; the teacher's and students' views mark both changes | US5, FR-014, FR-015, SC-002 |
| V14 | Edit from next week, past intact | Publish a new regular version from next week. Lock one session of last week as `taught` through `app.lock_session` (standing in for 004) | Last week's sessions, including the taught one, are unchanged and still point at their original group and teacher; next week follows the new version | US5-3, FR-016 |
| V15 | Taught sessions are immutable | Try to update a taught or locked session's room or time directly in SQL, and to cancel it through the API | The trigger rejects the update; the API answers `session_not_editable`. With 004's port wired, cancelling a session that has register marks answers `session_has_marks` | R7, FR-016 |
| V16 | Special timetable | Clone the regular timetable as "رمضان" for three weeks, change some times, publish it. Check sessions inside and after the period | Sessions inside the period follow the special timetable; slots that did not change keep the same session ids; after the last day the regular timetable governs again and its sessions match what they were before | FR-014 |
| V17 | Special across daylight saving | In مدرسة النور, publish the special timetable that crosses the next daylight-saving change (late March or late October) | Every session keeps its local start time (08:00 stays 08:00 on both sides) | edge cases, FR-017 |
| V18 | Everyone sees their own timetable | As a teacher, a student and a guardian, view today and this week, including a published room change | Each sees only their own sessions; the change is visibly marked with the usual value; the teacher's home shows the next session (group, time, room) first | US6, FR-018, FR-019 |
| V19 | Next session within 5 seconds | Playwright on the throttled "slow 4G, low-end Android" profile: open the teacher home | The next session is visible within 5 seconds of opening | SC-005 |
| V20 | Director today | As the director, open today with one session lacking a teacher | Groups meeting today are listed; the session without a teacher is on the needs-a-teacher list | US6, FR-020 |
| V21 | Access matrix, negative cases | `cargo test -p access-tests --test access -- timetable::` | Unrelated child's schedule, ended guardian link, sibling under another guardian, ended teaching assignment, an unassigned group's roster, another group's roster, a colleague's staff record, draft access by a family member: all refused; Amina sees her groups as a teacher and her child as a guardian, never mixed | Constitution III |
| V22 | Tenant isolation | Run the isolation suite with Yusuf's two schools | No group, staff row, session, timetable or count of one school appears in the other; a composite foreign key from a Nour slot to a Sidr group is rejected by the database | Constitution II |
| V23 | Second school | Compare the Sidr and Nour editors | Nour's week starts on Monday and shows Arabic-Indic digits, Mashreq month names and its own palette and typeface; Sidr's week starts on Sunday; no code change between them | Constitution VI |
| V24 | Reconcile is idempotent | Run the same generation message twice; kill the consumer halfway through a publish and let the daily catch-up run | The session rows are identical after each; no duplicates (`UNIQUE (school_id, slot_key, session_date)`) | R4 |
| V25 | Budgets | Run the budget test: a 14-day reconcile on a 200-slot fixture, and the hot reads | At most 300 rows and 5 round trips for the window job; each hot read at or under the counts in research R14; the editor page ships at most 30 KB compressed JavaScript | Constitution v1.5.1 limits |
| V26 | Concurrent editors | Two office users edit the same draft; one publishes while the other adds a slot | The second slot edit is refused (stale revision, or the draft is no longer a draft); the exclusion constraints keep the draft consistent | R13 |
| V27 | Android parity | In the Android app as the Sidr administrator: add a staff member and availability; create a group and add and transfer a student; draft a timetable on a phone (day tabs and slot sheet), clone it as a special timetable, preview and publish; draft and publish a room change and a cancellation; open today. As a teacher: next session and week. As a guardian: the child's schedule | Same outcomes as V3–V20 with the server's Arabic messages; the web shows the result immediately. The phone editor has no drag or resize, and tablets also show the read-only week grid | Constitution v1.3.0 parity, R11 |
| V28 | Arabic review and RTL | Show the editor, day list, preview, teacher home, guardian schedule and today page (web and Android) in both fixture schools to an Arabic-speaking staff member | No direction, truncation, digit or wording defects; times and rooms read correctly inside RTL text | Constitution I, SC-006 of 001 |

## Done when

**V29 (FR-022, FR-023):** In two fictional schools, exercise Add employee in Arabic on
desktop and mobile. Submit a new and an existing person with a role using the demo/local
mailbox, check acceptance and the resulting role, and add another employee without login.
Reject a combined submission with missing email, without invitation permission, or
with the other school's person ID. Simulate a failed and an ambiguous enqueue; replay the
same form and verify no duplicate records or enqueue, no claim of delivery, and a usable
route to resend the existing invitation. Check combined, standalone and resend handoff
with a Worker-style single database connection, not just the devserver pool.

All scenarios V1–V28 pass. The access-matrix, isolation and timetable negative suites are green in CI, the
JavaScript budget check passes on the editor page, and the Constitution Check items are re-confirmed in
`checklists/validation.md` (the project pushes to `main` without pull requests).
