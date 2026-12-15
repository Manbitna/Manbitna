# Feature 029 — Student progress and Qur’an learning

Draft · 15 December 2026 · [Interactive walkthrough](../../design/mockups/029-student-progress/index.html)

Teachers choose a learning unit for each pupil. Families can follow the same
passage across memorization and repetition, even after the pupil moves from
short surahs to longer portions. This specification covers a fictional design
walkthrough. Production access controls, storage and rollout remain out of scope.

## User scenarios and testing

| Story | Priority | Acceptance scenario |
|---|---|---|
| US1 · Family report | P1 | A guardian selects a linked child and a month, term or year, then opens the absences and sees what to practise at home. |
| US2 · Late homework | P2 | An assigned teacher records one late exercise. The family sees one fewer missing item and unchanged grades. |
| US3 · Office follow-up | P2 | Staff filter the group for incomplete practice, open a pupil and print that pupil’s report. |
| US4 · Personal progress | P1 | A family compares periods, finds a passage due for revision and opens an earned certificate. |
| US5 · Daily recitation | P1 | A teacher assesses a passage or records repetitions alone. The family sees the corresponding results. |
| US6 · Absence policy | P2 | Staff change the deduction for unexcused days. Only the absence deduction changes. |
| US7 · Paired maps | P1 | A family switches maps on the same passage. A teacher records outstanding repetitions against the original assignment. |
| US8 · Individual learning units | P1 | A teacher assigns a few verses to one pupil and an eighth of a hizb to another. Each family sees the correct default and can preview another grouping. |

## Functional requirements

### Access, reports and navigation

- **FR-001** Show Arabic RTL school and role context. Support monthly, academic-term and annual reports with comparable prior periods.
- **FR-002** Show dated absences, outstanding exercises, subject progress, teacher feedback and a suggested activity at home.
- **FR-003** Simulate teacher receipts across roles and all containing periods. Reload restores the original fictional data.
- **FR-004** Provide a filterable staff roster and a printable single-pupil report.
- **FR-005** Limit the guardian view to the linked child, the teacher view to the currently assigned group and office staff to their school. Clear out-of-scope selections when switching roles. Use fictional data only, with no live access or outbound messages.
- **FR-009** Show personal goals, milestones and printable recognition. Do not rank pupils publicly.
- **FR-014** Keep four main destinations — الحصيلة، الغياب، خريطة الحفظ، خريطة التكرار. Keep achievements and schoolwork under الحصيلة and the recitation plan under خريطة الحفظ.

### Three independent results

- **FR-010** Show only the following three grading criteria on the report, staff roster and printout. Never combine them into a single grade. Homework, study skills, behaviour and awards do not contribute.
- **FR-011 · الغياب** Count excused and unexcused days separately. Only unexcused days incur the office-configurable deduction. The example starts at one point per day. Absence never generates a zero for memorization or repetition.
- **FR-012 · الحفظ** Teachers may enter one mark out of 20 per assessed passage or leave it unassessed. Average the entered marks, including actual zeroes. Show no mark when none were entered. Errors and prompts provide context only.
- **FR-013 · التكرار** Record completed and assigned repetitions per passage. Show actual counts and credit the lesser of completed and assigned for each assignment before summing. A zero target means unassigned. Extra repetitions on one assignment cannot cover another.

### Maps and passage selection

- **FR-006** Let users select any of the 30 juz and 60 hizb and inspect the relevant surahs and verse ranges. Distinguish untouched, learning, needs revision, memorized and mastered. Recommend revision using past performance and time since recitation.
- **FR-015** Keep the same juz, hizb and passage when switching maps. Memorization shows current mastery. Repetition uses the selected period and distinguishes unassigned, pending, partial and complete work. Show the selected hizb subtotal and the overall total separately.
- **FR-016** Offer the next incomplete passage. Only an assigned teacher may credit further practice against an existing assignment. Preserve its target and memorization mark.

### Learning units per pupil

- **FR-017** Teachers and office staff may set وحدة التعلّم from either map for the selected pupil. Show a worked example before applying. Age never determines the default. Guardians may change وحدة العرض locally and return to the teacher’s setting. Their preview cannot alter assignments or another person’s view.

| Choice | Passage boundaries |
|---|---|
| سورة كاملة | One complete surah. Offer a shortcut to short surahs in hizb 60. |
| مقطع من سورة | Group a configurable number of consecutive verses within one surah. End the last group at the surah boundary. The teacher can specify a surah and exact inclusive first and last verses for a lesson. |
| صفحة | One page of the walkthrough’s 604-page Warsh reference. |
| ثُمن حزب | One of eight designated portions of a hizb. |
| رُبع حزب | Two consecutive eighths starting at a quarter boundary. |
| نصف حزب | Four consecutive eighths starting at a half boundary. |
| حزب كامل | All eight eighths of one hizb. |

- **FR-018** Apply the unit to both maps, the passage list, teacher plan and new assessments and assignments. Identify the unit in the report. Keep the original passage references in history and practice details.
- **FR-019** Preserve the location and all historical marks, targets and counts when regrouping. Group an assignment where its original passage begins. Count its identity once in overall totals, even if accessible from two hizb. A mark covers only the assessed interval. A larger unit requires coverage of its entire range for full mastery. Label partial-verse boundaries and the division scheme. Use the [Warsh reference tables](research.md) and fictional pupils with different starting units.

### Edge cases

- Show explicit empty states for full attendance and complete homework. Late arrival counts as attendance.
- Allow a single verse. Reject reversed ranges, out-of-range verses and groups that would continue into another surah. Shorten the final generated group as needed.
- Allow repetition without a memorization mark. Changing a unit, recording homework or adjusting a deduction must never create a new assessment.

## Success criteria

- **SC-001** All nine role and period combinations work at phone and desktop widths without horizontal scrolling.
- **SC-002** A late receipt removes one missing item in every containing report.
- **SC-003** Each printout contains one pupil and no walkthrough controls.
- **SC-005** All 60 hizb open and an earned certificate identifies only the selected pupil.
- **SC-006** Teacher, family and office results agree after recording a passage. Homework affects none of the three results. Only the deduction changes with the absence policy.
- **SC-007** All 30 juz are selectable by phone, desktop and keyboard. Completing an assignment updates the map, report and roster without changing another pupil or the mastery mark.
- **SC-008** Assign الملك 4–7, record five of ten repetitions, switch to quarters and complete the original assignment. June moves from 102/120 to 112/130 and stays at 16.83/20. Verify guardian preview isolation and gap-free coverage for all seven choices, including short final groups.

## Assumptions and traceability

Season means academic term. The example uses released marks and completed
periods. The grading rules are proposals for school review. FR-007, FR-008 and
SC-004 are retired. FR-010–013 and SC-006 replace them. See the
[data model](data-model.md) and [validation walkthrough](quickstart.md).
