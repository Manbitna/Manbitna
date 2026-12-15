# Feature Specification — Student progress walkthrough

Draft · 15 December 2026 · Design exercise only

## User Scenarios & Testing

### User Story 1 — Understand my child’s report (P1)
A guardian needs concrete examples to help at home. Given a linked child, when I
choose a completed period, I see attendance, submitted homework, learning evidence,
a teacher observation and a next step. Opening a count explains the missed items.

### User Story 2 — Record a hand-in (P2)
An assigned teacher needs to recognise late work. Given a missing exercise,
when I record receipt, the report and class totals reflect it once.

### User Story 3 — Plan follow-up (P3)
Office staff need to prioritise support. Given a group, when I filter for missing
work and select a pupil, I can review that pupil’s evidence and print one report.

### Edge Cases
Full attendance and complete homework have explicit empty states. Late arrival
counts as attendance. Changing roles clears pupil selection outside the new scope.

## Requirements

- FR-001 Show Arabic RTL school and role context, a month, term and year, with coherent counts and trends.
- FR-002 Show dated absences and outstanding exercises, subject progress, feedback and a home activity.
- FR-003 Simulate teacher receipt in memory across periods and roles. Reload restores fixtures.
- FR-004 Provide a filterable staff roster and single-pupil print view.
- FR-005 Use fictional examples only. Guardian sees linked child only, teacher assigned group only and office its school only. No live access or messages.

### Key Entities
Pupil, dated register mark, exercise receipt and period report are fictional examples.

## Success Criteria
- SC-001 All nine role and period combinations work at phone and desktop widths without horizontal scrolling.
- SC-002 One hand-in removes one missing item in every containing report.
- SC-003 Printed pages contain one pupil and no walkthrough controls.

## Assumptions
Season means academic term. Show a completed school year with its last term and month.
All marks shown are released. No production policy, grading scale or new data collection is approved.

## Amendment — Qur’an learning walkthrough, 15 December 2026

US4 (P1) A family explores mastery, retention and the next revision passage.
US5 (P1) A teacher records daily recitations and habits and checks the family report.
US6 (P2) The office explores a school scoring policy and pupils needing revision.

- FR-006 Show 30 juz with drill-down by hizb to pages, surahs and verse ranges. Distinguish mastered, memorized, review, learning and untouched. Suggest revisions using past performance and elapsed time.
- FR-007 Cover new, recent and older passages with five weighted dimensions, quick levels, prompts and errors. An unassessed session or absence contributes no grade.
- FR-008 Explain commitment points with dated entries for presence, submitted work, extra revision, helping, objectives, lateness, missing work and unexcused absence. Excused absence is neutral. Only office can simulate changes to school values.
- FR-009 Compare periods, show personal goals, milestones and printable recognition. No public ranking. Preserve FR-001–005.

SC-004 A teacher assessment updates the linked report and passage. A habit or points change leaves grades intact.
SC-005 All 60 halves open and the selected pupil alone appears on a certificate.

Assume one example edition and fictional assessments. Use a prior comparable period as a benchmark.
Scores are illustrative. No deployment, religious judgment or production grading decision.

## Amendment — Three grading criteria

This amendment replaces FR-007, FR-008 and SC-004. The remaining reports, map,
personal objectives and recognition are supporting information only.

- FR-010 Grade only الغياب، الحفظ، التكرار. Show three separate results on the report, staff roster and printout. Homework, study skills, behaviour and awards never affect these grades.
- FR-011 Count absences with excused and unexcused detail. Only unexcused days incur the office-configurable deduction (example one point per day). No absence generates a zero for another criterion.
- FR-012 Teachers give one memorization mark out of 20 per assessed passage or leave it unassessed. Report the mean of assessed passages. Errors and prompts are explanatory only.
- FR-013 Teachers record completed and assigned repetitions per passage. Show actual counts and completion, capping credit per passage at its target. A zero target means no assignment. Never calculate a combined grade.

SC-006 Record a passage and verify the three results for teacher, linked guardian and office. A homework receipt affects none. Changing an absence rule affects only the deduction. An unassessed passage may still have repetitions.

## Amendment — Paired Qur’an maps

US7 (P1) A family can see which pages still need repetitions and compare mastery of those same pages. A teacher can record practice against an existing assignment directly from the map.

- FR-014 Keep four main destinations for report, absence, memorization and repetition. Keep secondary material inside the relevant destination.
- FR-015 Both maps use the same 30-part selector, 60 hizb and Warsh page references. Preserve the selected juz and hizb across maps. Memorization shows current mastery. Repetition uses the report period and distinguishes unassigned, pending, partial and complete pages. Count each assignment once in overall totals.
- FR-016 Show credited versus required repetitions and a path to the next incomplete page. Teachers can record additional repetitions against a specific assignment without changing its target or memorization mark. Other roles are read-only on the maps.

SC-007 All parts can be selected on phone and desktop and via keyboard. Completing one assignment updates the map, the pupil report and the group row. No change to another pupil or the mastery mark.
