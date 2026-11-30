# Quickstart & validation: 002 Student and family records

How to run feature 002 locally and prove it works. Data shapes are in
[data-model.md](data-model.md); interfaces are in [contracts/](contracts/). Setup, tooling and the
local stack are those of [001 quickstart](../001-school-workspace-access/quickstart.md) and are not
repeated.

## Prerequisites

- Feature 001 is running locally: migrations applied (including `schools.phone_region`, 001 T018),
  the two fixture schools seeded, the `devserver` and `wrangler dev` loops working. 002 adds no
  column to `schools`.
- A browser with the Playwright browsers installed; an Android emulator or phone for the call and
  import scenarios.
- **Fictional data only.** Never import a real roster until the transfer-authorisation decision is
  recorded (research R13).

## Setup

```bash
cargo run -p migrate -- up              # adds the 002 migrations after 001's
cargo run -p seed -- fixtures           # 001 fixtures plus the 002 families below
```

### Fixture additions (`tools/seed`, added by 002's own tasks)

All names are invented. These are the people the 003 and 004 fixtures build on (the cast is shared across the three
quickstarts: Amina's daughter is **سلمى** everywhere, and Sidr has **32 active students** in all).

| Where | Fixture | Purpose |
|---|---|---|
| السدر | **The Benali family**: mother فاطمة (guardian, number `0555 11 22 33`), father كريم (guardian), son أمين and half-sister ليلى (her father is not recorded). كريم is linked to أمين only and is his payer; فاطمة is linked to both and is payer for ليلى | Siblings with different payers (US1, V1, V9) |
| السدر | **Amina** (001's teacher and guardian) is mother of سلمى, a Sidr student (003 puts her in «الثانية ب») | Teacher who is also a parent (V8, V9) |
| السدر | The **20-name SC-003 sample**: `مُحَمَّد أَمِين` (Latin spelling `Mohamed`), `إيمان`, and eighteen more with diacritics and `أ/إ/آ`, `ة/ه`, `ى/ي` variants | Search (V2, V6) |
| السدر | An **adult learner** `عمر` (enrolled), and an **applicant** with no guardian | Adult rule and activation (V4) |
| السدر | A **withdrawn** student `هدى` with history | Re-enrolment (V16) |
| السدر | **Roster filler**: `طالب ٠١…٠٦`, so that Sidr has 32 **active** students in all (2 Benali children, سلمى, عمر, the two `نور الدين`, the 20 sample names and these 6; 003 builds groups of up to 25 from them) | Group rosters (003, 004) |
| السدر | Link flags for 004: كريم's link to أمين has `receives_attendance` off; one former guardian whose link ended last month | Attendance notices (004 V24) |
| السدر | Two enrolled students named `نور الدين` with the same date of birth, left **unreviewed**: the pair the duplicate review page lists | Duplicate review (V18) |
| السدر | Two unrelated guardians who share one family number | Shared phone (V3, V10) |
| السدر | 003's **second teacher** (not Amina; has a session at 08:00) **without** `contact_visibility`; the desk administrator **with** it | Contact permission (V8) |
| النور | At least 12 active students and their guardians, with Arabic-Indic digits (003 builds its two groups from them); one guardian number equal to a Sidr guardian's number; the administrator **without** `contact_visibility` | Isolation and second-school differences (V17) |
| `tools/seed/fixtures/roster-sample.csv` | 12 rows: one duplicate student, one guardian shared by two rows, one invalid date, one ambiguous date, a `;`-separated variant and a Windows-1256 copy, and an `.xlsx` copy | Import (V10–V12) |

## Run

```bash
cargo run -p devserver                              # http://localhost:8787
cargo test --workspace                              # includes the 002 access, search, import and arch tests
cargo test -p access-tests students_               # the 002 access matrix and isolation cases
npx playwright test tests/e2e/students              # directory, enrolment, call sheet, import, RTL screenshots
(cd android && ./gradlew test connectedCheck)       # directory, call sheet, import parser tests
```

## Validation scenarios

| # | Scenario | Steps | Expected outcome | Spec |
|---|---|---|---|---|
| V1 | Enrol siblings, different payers | As the Sidr administrator, enrol أمين with his mother فاطمة and father كريم (payer); then enrol ليلى (no father), **linking the existing** فاطمة, with فاطمة as payer | Two students, one فاطمة record linked to both, كريم linked to and payer for أمين only; flags stored exactly as entered; ≤ 5 minutes with no help | US1, FR-005, FR-006, SC-002 |
| V2 | Names as typed | Enrol `مُحَمَّد أَمِين` | Stored and shown with every diacritic; a Latin-only student is also accepted | US1-1, FR-003 |
| V3 | Shared phone | Add a guardian whose number is already on another guardian | 409 banner naming the other guardian; saved only after the confirmation; each guardian keeps separate links | Edge case, constitution III |
| V4 | Activation needs a guardian | Try to activate an applicant with no guardian; then an adult learner | The first is refused (`guardian_required`); the adult learner is accepted and gets a `self` guardian who is also payer | US1-3, FR-001 |
| V5 | Contact priority | Reorder two guardians | The record, the call list and `GET …/guardians` show the new order | US1-4 |
| V6 | Search | Search `ايمان`, `محمد`, `Mohamed` (Latin spelling), a school ID, a guardian's number (last six digits), a guardian's name; run the 20-name sample without diacritics | `إيمان` and `مُحَمَّد` found; each hit says why it matched; the sample finds all 20 on the first page | US2-1, FR-009, SC-003 |
| V7 | Call a guardian | On a phone, open a student, tap the guardian row, tap "اتصال" | The sheet shows "الأم — فاطمة" and the number before dialling; the dialler opens with the number; two taps | US2-2, FR-011, SC-004 |
| V8 | Contact permission and reach | Sign in as the teacher without `contact_visibility` and open a student in their group; search a student outside their groups; sign in as Amina in the **teacher** context and look at her own daughter | Names and relationships appear, no number or email in the HTML or JSON; the outside student is absent (404/403); Amina's daughter سلمى is not visible in the teacher context: she is in «الثانية ب», which another teacher teaches (003 fixture), so Amina has no reach to her there. Until 003 exists, "in their group" is supplied by the access harness's test-only fake reach function (task T026), never by shipped code; the seeded app stub gives teachers no students | US2-3, FR-010, FR-012 |
| V9 | Family isolation | Sign in as Amina in the **guardian** context; open the Benali children by URL; sign in as كريم and open ليلى, then as فاطمة and read the charge visibility of أمين | Amina sees only سلمى and no other family's names or numbers; كريم is refused ليلى (403, no link, even though the siblings share a mother); فاطمة reaches both children but is not a payer for أمين and has `can_see_charges` off, so `RelationshipProvider` denies her أمين's charges | US2-4, SC-005, constitution III |
| V10 | Import preview | Import `roster-sample.csv` (the file picker is a plain file input until 009 adds one): map columns, upload, analyse | Preview flags the duplicate (both rows), proposes linking the shared guardian once, marks the invalid date as an error and the ambiguous date as needing review; nothing is created yet | US3-1, US3-2, FR-013, FR-014 |
| V11 | Cancel | Cancel at the preview | No student or guardian was created; the batch is `cancelled` and its payload is erased | US3-3 |
| V12 | Apply, resume, record | Confirm with decisions; close the tab halfway; reopen and continue; then open the history | Records are created once (re-running a chunk creates nothing twice); counts of created, linked and skipped, actor, date and file name are listed; `input` is NULL after completion | FR-015, research R10 |
| V13 | End a link | End Amina's link to سلمى today with a reason; reload as Amina (guardian) | سلمى is gone from her chooser on the next request; the history shows who, when and why | US4-1, FR-007, FR-018 (001) |
| V14 | Payer change from next term | Change the payer of أمين from كريم to فاطمة from a date next month | Both periods are in the history; `payers_of(أمين, today)` is كريم and `payers_of(أمين, that date)` is فاطمة; a past date is refused | US4-2, FR-007 |
| V15 | Number change and verification | Change فاطمة's number, and correct it again the same day; then verify at the desk with "دفتر العائلة" (as the Sidr administrator, who holds `contact_visibility`; then as the Nour administrator, who does not) | The old numbers are in the masked history (the same-day one as an empty period); the new one is "غير موثّق" until verified; the stamp shows who, when and the document kind, and no field accepts a document number; without the grant the identity and link stamps work and the number cannot be stamped (403) | US4-3, FR-008 |
| V16 | Withdraw and return | Withdraw an enrolled filler student (one on a 003 roster once 003 exists) today with a reason; open the group roster (003) and the directory; then re-enrol the fixture's already withdrawn هدى | The first student's open group memberships are ended by 003's `end_enrolments_for_student` in the same transaction (002 writes no membership; before 003 exists the port is a no-op). They leave current rosters and the default directory, but a guardian still reads their history. هدى's re-enrolment reuses her record, school ID and guardians; her status history lists the enrolment, the seeded withdrawal and the re-enrolment, and a new enrolment period | US5, FR-016–FR-019 |
| V17 | Two schools | In النور, repeat V6 and V7; search the number shared with a Sidr guardian; sign in as the administrator without `contact_visibility` | No result from Sidr; النور numbers render in the school's digit style; no number or call action for that administrator | Constitution II, VI |
| V18 | Duplicates | (1) Enrol a **third** `نور الدين` with the same date of birth as the two seeded ones. (2) Open the duplicate review page and resolve the seeded pair | (1) 409 `possible_duplicate` listing both seeded students; confirming "ليسا الشخص نفسه" saves the record and stores a `distinct` pair per match (reason `confirmed_distinct_at_enrolment`), and none of those pairs is flagged again. (2) The page lists the seeded pair, side by side; "ليسا الشخص نفسه" with a reason stores it as `distinct` and it leaves the list | FR-014, research R7, US5 |
| V19 | Audit | Review `audit_events` after V1–V18 | Every created, changed, ended, verified, imported and resolved record has actor, time and, where required, a reason; no number or email appears in clear text | Constitution IV |
| V20 | Android parity | In the Android app run V1, V6, V7, V13, V15, V16 and V10–V12 (file via the document picker) | Same outcomes as the web; the call opens the dialler with `ACTION_DIAL`; the import parses CSV and XLSX on the phone and yields the same canonical rows as the browser | Constitution v1.3.0 parity |
| V21 | Budgets | Count statements per endpoint and measure CPU in Workers observability, including a 50-row import chunk | Common reads ≤ 5 statements and ≤ 5 ms CPU; every request < 10 ms; no request makes a subrequest other than the database | Constitution (performance) |
| V22 | Arabic and RTL review | Show the directory, the record, the call sheet, the enrolment form and the import preview (both schools) to an Arabic-speaking staff member | No direction, truncation or wording defect | Constitution I |
| V23 | Sex is used only for wording | `cargo test -p arch-tests sex_usage` | Passes only if the `sex` column is read solely for Arabic grammatical gender and the 003 group filter | FR-002 |

## Done when

All scenarios V1–V23 pass. The 002 additions to the access-matrix and isolation suites are green
in CI, including every negative case named in the plan. The JS-budget check passes on the import
pages. Arabic copy is reviewed by a pilot-school user. The legal gate of research R13 is recorded
before any real roster is imported.
