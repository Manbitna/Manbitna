# Feature 029: Student progress and Qur’an learning

Production specification · first drafted 15 December 2026, amended 16, 19 and 29 December 2026 ·
[Design walkthrough](../../design/mockups/029-student-progress/index.html)

Teachers choose a learning unit for each pupil. Families can follow the same
passage across memorization and repetition, even after the pupil moves from
short surahs to longer portions. The walkthrough is the design reference for the
screens. This specification governs the product, and where the two differ this
document wins.

The first release is on the web, on phone and desktop widths. The Android and
iPhone apps show the same report, absences and maps (19 December 2026), and an assigned teacher records there too
(29 December 2026, issue #175). Notes, goals, learning units and homework stay on the web.

## Clarifications

### Session 2026-12-16

- Q: Is Qur’an progress tracking still deferred by the constitution? → A: No. Amended in 1.9.0.
- Q: What goes in the first release? → A: Everything in the walkthrough, homework included.
- Q: Which apps? → A: Web first. Android and iPhone later, with the reason recorded in the plan.
- Q: Build the grading rules before school review? → A: Yes. Each school sets its own deduction. School review happens before rollout.
- Q: When does a family see a new mark or repetition? → A: Immediately on save.
- Q: Who records and who configures? → A: Only teachers assigned to the pupil’s group record. Directors and administrators set the deduction and learning units and read reports.
- Q: What is one day of unexcused absence with per-session registers? → A: A day on which the pupil missed every recorded session.
- Q: What is homework here? → A: A teacher creates an exercise for a group and ticks who handed it in. No file uploads.

### Session 2026-12-19

- Q: Do the Android and iPhone apps show progress? → A: Yes, read only, for every reader the web allows: the four
  destinations, the period switch, the month navigator and the printable report. Recording, correcting, practice,
  learning units, goals, notes and homework stay on the web.

### Session 2026-12-29 (issue #175)

- Q: Do teachers record on the phones? → A: Yes: lessons, corrections, voids and practice, one pupil at a time or on
  a class sheet. This replaces the read-only answer of 19 December for assigned teachers only.
- Q: What happens without a connection? → A: Online only. The typed values stay on screen and can be sent again; a
  client id makes the second send safe. No offline queue.
- Q: Which passage does the class sheet propose? → A: The next learning unit after the pupil’s latest new passage, in
  the direction of their last two new passages; forward when there is one, nothing when there is none.
- Q: What does the absence tile show? → A: The number of absent days, with the deduction under it when there is one.
  The breakdown is on الغياب.

## User scenarios and testing

| Story | Priority | Acceptance scenario |
|---|---|---|
| US5 · Daily recitation | P1 | An assigned teacher assesses a passage or records repetitions alone. The guardian sees the result at once. |
| US9 · Class recitation sheet | P1 | An assigned teacher opens the sheet of a group, marks 16 pupils one after the other and never leaves it. An absent pupil is skipped and a wrong mark is refused at its field. |
| US8 · Individual learning units | P1 | A teacher assigns a few verses to one pupil and an eighth of a hizb to another. Each family sees the correct default and can preview another grouping. |
| US7 · Paired maps | P1 | A family switches maps on the same passage. A teacher records outstanding repetitions against the original assignment. |
| US1 · Family report | P1 | A guardian selects a linked child and a month, term or year, then opens the absences and sees what to practise at home. |
| US3 · Office follow-up | P2 | Staff filter a group for incomplete practice, open a pupil and print that pupil’s report. |
| US6 · Absence policy | P2 | The director or an administrator changes the deduction for unexcused days. Only the absence deduction changes. |
| US2 · Homework | P2 | A teacher creates an exercise and later records one late hand-in. The family sees one fewer missing item and unchanged grades. |
| US4 · Personal progress | P3 | A family compares periods, finds a passage due for revision, follows the pupil’s goals and prints an earned certificate. |

Stories are listed in build order. Each is demonstrable on its own with the demo school.

## Functional requirements

### Access, reports and navigation

- **FR-001** Show Arabic RTL school and role context. Support monthly, academic-term and annual
  reports, each compared with the previous period of the same kind. Months follow the school’s
  calendar settings; terms and years are the school’s own.
  In the phone apps the period’s title is also the switch: it opens a menu of month, term and year,
  so no second row of tabs sits under the destinations.
  In the phone apps the title and its arrows sit in the top bar, since they change the whole page, with
  printing as an icon beside them. Under it, one school-coloured header holds the pupil, the unit and the
  three results; the four destinations follow. The name appears once.
- **FR-002** Show dated absences, outstanding exercises, homework counts per subject, teacher
  feedback and a suggested activity at home.
- **FR-003** A teacher’s entry appears in every period that contains its date, for every role
  allowed to see it, as soon as it is saved.
- **FR-004** Provide a filterable group roster and a printable single-pupil report.
- **FR-005** Limit access as set out in [Access](#access). Generic optional progress push notifications are
  specified by [037 FR-001, FR-004–006 and FR-012](../037-mobile-push-notifications/spec.md), including its explicit teacher-authored event and correction list; no progress email is added.
- **FR-009** Show personal goals, milestones and printable recognition. Do not rank pupils.
- **FR-014** Keep four main destinations: الحصيلة، الغياب، الحفظ، التكرار (short names, so the four fit on one line of a phone). Keep
  achievements and schoolwork under الحصيلة and the recitation plan under الحفظ.

### Apps

- **FR-031** The Android and iPhone apps show a pupil’s progress as the web does, and an assigned teacher records
  there too (FR-032 to FR-036). Correcting, voiding and practice follow the web rules. Notes, goals, learning units
  and homework stay on the web. The pages have the same four destinations
  (FR-014), the month, term and year switch with previous and next period (FR-001), the three results and their
  comparison (FR-010), the dated absences, both maps with the juz ring, the hizb list and its states (FR-006,
  FR-015), the unit in use (FR-018), the licence notice (FR-019) and the printable report (FR-004, SC-003). The
  server computes and words every value, so web and apps agree (SC-006). The apps follow the web page’s layout
  and draw the maps’ night-sky medallion from the very markup and stylesheets of the web map (`artHtml`), so the
  artwork is identical everywhere. Entry points: the pupil record for teachers and the office, the child profile
  and the family home (for the chosen child) for a guardian, the own profile and the learner’s Home for a student.
  The learner’s tile appears once the app knows their own pupil record; when that read fails the tile is left out
  and the profile still leads there. Access is the web’s, checked by the server on every read and write (FR-020 to
  FR-023).

### Recording for a class

- **FR-032** An assigned teacher opens a class recitation sheet from a group on web, Android and iPhone. It lists the
  group’s pupils enrolled today, each with the proposed passage, what was already recorded on the chosen date, and
  fields for a mark (0 to 20), errors, prompts and repetitions. The date is today unless changed, never in the
  future. The kind is new memorization unless changed.
- **FR-033** Saving a pupil on the sheet moves to the next pupil. Each pupil is saved on its own; one refusal never
  loses or blocks another. A refused pupil keeps the typed values and shows the message at its field. A pupil
  recorded absent that day, in every submitted register, is shown as absent and cannot be assessed.
- **FR-034** The sheet proposes the next passage in the pupil’s learning unit after their latest new passage. The
  direction is that of their last two different new passages, so a pupil who memorises the short surahs backwards is
  offered the surah before. With one new passage it goes forward; with none, or at the end of the mushaf, nothing is
  proposed. The teacher can step to the previous or next unit or choose any other passage.
- **FR-035** Every write from an app or the sheet carries a client id. Repeating it with the same content returns the
  first result and creates nothing, even if the lesson was corrected or voided since. The same id with other content,
  or for another pupil, is refused (409).
- **FR-036** Without a connection the apps keep the typed values on the sheet, say they are not saved and offer to
  send again. Nothing is queued in the background.
- **FR-037** A teacher reaches a pupil’s progress from a group and returns to that group.

### Access

- **FR-020** A guardian sees the progress of each linked child, and only those. A payer who is not
  a guardian, or a shared surname, phone or household, gives no access. A student account sees its
  own progress, read only.
- **FR-021** A teacher sees and records progress only for pupils of groups they are assigned to on
  the date of the action. A cover teacher or substitute cannot record. Access ends when the
  assignment ends, checked at every read and write.
- **FR-022** Directors and administrators read reports and rosters in their school, set learning
  units and goals, and set the deduction. They do not record marks, repetitions or hand-ins unless
  they are also assigned as the pupil’s teacher.
- **FR-023** Nothing in this feature is readable or writable from another school.

### Three independent results

- **FR-010** Show only the following three grading criteria on the report, roster and printout.
  Never combine them into one grade. Homework, study skills, behaviour and awards do not contribute.
  At the head of a report the absence figure is the number of absent days, with the deduction on a second line when
  it is above zero. Lists, the comparison and the printout keep the full sentence.
- **FR-011 · الغياب** Count excused and unexcused days from submitted registers, after corrections
  and only once visible to families under the school’s attendance setting (004 FR-022). With a
  daily register, the day’s mark decides. With per-session registers, a day counts only when the
  pupil was absent or excused in every recorded session, and it is excused if any of those sessions
  was excused. Late counts as attendance. Cancelled sessions and unsubmitted registers never count.
  Only unexcused days incur the deduction, set per school in whole points from 0 to 20 per day,
  default 1. Absence never produces a zero for memorization or repetition.
- **FR-012 · الحفظ** A teacher may enter one whole mark from 0 to 20 per assessed passage, or leave
  it unassessed. The result is the average of the entered marks in the period, including real
  zeroes. Show no mark when none were entered. Errors and prompts are context only.
- **FR-013 · التكرار** Record assigned and completed repetitions per passage, each from 0 to 999.
  Show actual counts. Credit the lesser of completed and assigned for each assignment before
  summing. A zero target means unassigned. Extra repetitions on one assignment cannot cover another.
  An assignment belongs to the period of the date it was assigned, including practice added later.

### Maps and passage selection

- **FR-006** Let users select any of the 30 juz and 60 hizb and inspect the surahs and verse ranges.
  Distinguish untouched, learning, needs revision, memorized and mastered. A recorded passage is
  *needs revision* when its latest mark is under 14 or its latest entry has more than one error,
  *mastered* when the mark is 18 or more, and otherwise *memorized*. A larger interval with some
  untouched and some assessed parts is *learning*. Recommend revision from errors, prompts and time
  since the last recitation.
- **FR-015** Keep the same juz, hizb and passage when switching maps. Memorization shows current
  mastery over the whole history. Repetition uses the selected period and distinguishes unassigned,
  pending, partial and complete. Show the hizb subtotal and the period total separately.
- **FR-016** Offer the next incomplete passage. Only an assigned teacher may credit more practice
  against an existing assignment, preserving its target and mark, and never beyond its target.

### Learning units per pupil

- **FR-017** An assigned teacher, director or administrator may set وحدة التعلّم from either map for
  a pupil. Show a worked example before applying. Age never sets the default; a pupil with no
  setting uses صفحة. A guardian may change وحدة العرض for their own view and return to the
  teacher’s setting. That preview changes no assignment and no one else’s view, and is not stored.

| Choice | Passage boundaries |
|---|---|
| سورة كاملة | One complete surah. Offer a shortcut to the short surahs of hizb 60. |
| مقطع من سورة | A chosen number of consecutive verses within one surah, the last group ending at the surah boundary. A lesson may name a surah and exact inclusive first and last verses. |
| صفحة | One page of the 604-page Warsh reference. |
| ثُمن حزب | One of the eight portions of a hizb. |
| رُبع حزب | Two consecutive eighths from a quarter boundary. |
| نصف حزب | Four consecutive eighths from a half boundary. |
| حزب كامل | All eight eighths of one hizb. |

- **FR-018** Apply the unit to both maps, the passage list, the teacher plan and new assessments and
  assignments. Name the unit in the report. Keep the original passage references in history.
- **FR-019** Keep location, marks, targets and counts when regrouping. Group an assignment where its
  original passage begins. Count it once in totals, even when reachable from two hizb. A mark covers
  only the assessed interval, and a larger unit needs its whole range covered for full mastery.
  Label partial-verse boundaries and the division scheme, using the
  [Warsh reference tables](research.md). Show the attribution their licences require.

### History and corrections

- **FR-024** Recitations, repetition assignments, practice additions, homework hand-ins and unit,
  goal and deduction changes are recorded with who and when, and are never edited or deleted in
  place. A correction is a new record linked to the old one with a reason. The newest correction
  is what reports use. Only an assigned teacher corrects a teaching record.
- **FR-025** Corrections, unit changes and deduction changes appear in the school’s audit trail.

### Homework

- **FR-026** An assigned teacher creates an exercise for a group with a title, a subject label and a
  due date, and may withdraw it with a reason. It applies to pupils enrolled in the group on the due
  date. The teacher records each hand-in, which may be late.
- **FR-027** An exercise is outstanding for a pupil when its due date has passed and no hand-in is
  recorded. Hand-ins change completion only and never a grade.

### Feedback, goals and recognition

- **FR-028** An assigned teacher may write one short feedback note and one suggested home activity
  per pupil and term, each up to 280 characters, with the same hint as other free text not to write
  health details. A newer note replaces the shown one and the earlier one stays in history.
- **FR-029** An assigned teacher, director or administrator may set, per pupil and period kind,
  target numbers of new passages and revision passages. Each recitation is marked as new
  memorization, recent review or distant review, and progress is counted from these. A goal reached or passed says so.
- **FR-030** Recognition is earned per pupil and period, and recomputed from the records: نجم
  المواظبة (attended at least 90% of recorded days), حافظ الجزء (every passage of a juz memorized or
  mastered), بطل المراجعة (revision target reached), إتقان بلا أخطاء (a mark of 18 or more with no
  errors or prompts), تقدّم ملحوظ (more new passages than the previous period). An earned one prints
  a certificate carrying the school’s identity and naming only that pupil.

### Edge cases

- Show explicit empty states for no registers, full attendance, no homework, no recitations and no
  goals. A new school has no invented history.
- Allow a single verse. Reject reversed ranges, out-of-range verses and groups that would continue
  into another surah. Shorten the final generated group as needed.
- Allow repetition without a memorization mark. Changing a unit, recording homework or changing the
  deduction never creates an assessment.
- A recitation cannot be dated in the future, or on a day the pupil is recorded absent.
- A pupil who changes group keeps their history. The new teacher reads it; the former one loses access.

## Key entities

- **Learning preference**: a pupil’s learning unit and verse-group size, effective from a date.
- **Recitation**: pupil, passage interval, date, kind, optional mark, errors, prompts, teacher.
- **Repetition assignment**: pupil, original passage interval, target, and its practice additions.
- **Exercise and hand-in**: a group’s exercise and each pupil’s completion of it.
- **Teacher note**: feedback and home activity for a pupil and term.
- **Goal**: a pupil’s targets per period kind.
- **Progress settings**: the school’s deduction per unexcused day.

No new personal-data fields are collected beyond these learning records about pupils. They are
needed to produce the report each story describes.

## Success criteria

- **SC-001** Every role and period combination works at phone and desktop widths without horizontal
  scrolling.
- **SC-002** A late hand-in removes one missing item in every report that contains the exercise.
- **SC-003** Each printout contains one pupil and no navigation or controls, on A4.
- **SC-005** All 60 hizb open, and a certificate identifies only the selected pupil.
- **SC-006** Teacher, family and office results agree after recording a passage. Homework affects
  none of the three results. Only the deduction changes with the absence policy.
- **SC-007** All 30 juz are selectable by phone, desktop and keyboard. Completing an assignment
  updates the map, report and roster without changing another pupil or the mark.
- **SC-008** Assign الملك 4–7, record five of ten repetitions, switch to quarters and complete the
  original assignment. Totals rise by ten assigned and ten credited, and the average mark is
  unchanged. A guardian preview changes nothing for anyone else. All seven choices cover verses 1 to
  6214 without gaps, including short final groups.
- **SC-009** An unrelated guardian, a payer who is not a guardian, an unassigned or formerly assigned
  teacher, a substitute and any user of another school can neither read nor write a pupil’s progress.
- **SC-010** The same journeys pass in a second school with different weekend days, terms, attendance
  mode, deduction and branding.

- **SC-011** A teacher records a mark for 16 pupils without leaving the sheet, in at most three actions per pupil
  when the proposed passage is right.

## Assumptions and scope

Out of scope for this release: an offline queue for recitations, notes, goals, learning units and homework in the
apps (FR-031), file uploads, importing
past Qur’an history, MCP tools (026), readings other than Warsh, and whole-school statistics. Season
means academic term.

The grading rules remain proposals until the school reviews them, and an Arabic speaker from a
school reviews the copy before rollout. Real pupil data is not entered until the constitution’s
Law 18-07 gate is settled.

FR-007, FR-008 and SC-004 are retired; FR-010–013 and SC-006 replace them. See the
[data model](data-model.md) and [validation walkthrough](quickstart.md).

## Amendment (2026-12-23): server PDFs

Since [feature 045](../045-printable-documents/spec.md) the progress report and certificate are printed from a PDF the server builds, not from
a web page. Where this spec describes a printable web page or HTML document, 045 applies.

## Amendment (2026-12-29): teachers on paper

Takes effect when [061](../061-paper-teachers/spec.md) is built.

- **FR-017**: a pupil with no setting no longer uses صفحة. The unit is shown as not set and no passage is
  suggested until someone chooses one (061 FR-031 to FR-034).
- **FR-022**: directors and administrators may also record and correct teaching records in the name of a teacher
  assigned on that date, from a paper sheet or otherwise (061 FR-022, FR-036). On the phone apps this
  recording is for the office only.
- **FR-028**: the term note may be made of ready-made choices (061 FR-028, FR-029).
- **FR-012** is unchanged in the app. A word crossed on paper is saved as a mark (061 FR-024).
