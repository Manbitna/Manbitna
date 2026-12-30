# Feature Specification: Announced absence

**Feature Branch**: `059-announced-absence`

**Created**: 2026-12-29

**Status**: Draft

**Input**: Usability audit of 28 December 2026 (issue 173): "A guardian can report a child's absence, and the school sees it where it works."

**Amended**: 2026-12-30 (with [037](../037-mobile-push-notifications/spec.md)). Guardian absence reports,
changes and cancellations also alert active assigned/covering teacher(s) for the pupil across the
reported span (route `session` to the earliest upcoming session's register, else `student` to the
pupil's record), with no reason or dates in the push. The existing `attendance` category is now shown
in Director, Administrator, and Teacher settings as well as Guardian settings.

## Clarifications

### Session 2026-12-29

- Q: May a guardian give illness as a reason? → A: Yes. One coarse word from a fixed list, never free text. It is health data about a child, so FR-013 limits who reads it and FR-017 how long it is kept.
- Q: Does a report excuse the absence? → A: No. It informs; a person of the school still chooses the mark.
- Q: What does "mark the remaining present" do with an announced pupil? → A: Leaves the pupil unmarked.
- Q: Who may report? → A: Verified guardians, and the office on a family's behalf. Adult learners later.
- Q: Which days? → A: Today to 60 days ahead, at most 14 days in one report. The office may also enter past days.
- Q: Must the office accept a report? → A: No. It can cancel a wrong one with a reason.
- Q: Is the family still told «ابنكم غائب» (004 FR-023) on an announced day? → A: Yes, unchanged.
- Q: Who is pushed? → A: The director and administrators, category attendance, on by default, with the general line only.
- Q: Does the office call an announced family? → A: Not when the mark is absent or excused. Yes when it is late, which nobody announced.
- Q: Are mockups approved first? → A: No, the founder asked for the screens to be built directly.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A guardian reports an absence (Priority: P1)

A child is ill in the morning. The guardian taps «إبلاغ عن غياب» on Home. The child is known and «اليوم» is chosen; they pick a reason and send.

**Why this priority**: it is the most common thing a family has to tell the school, and there is no way to say it.

**Independent Test**: with one child, report today in three taps from Home and see the report on the child's page.

**Acceptance Scenarios**:

1. **Given** a guardian with a verified link, **When** they send a report for today, **Then** it shows on the child's page and the school is told.
2. **Given** a report already covers one of the days, **When** another guardian reports it, **Then** nothing is added and they are offered the existing one to change.
3. **Given** a link that is not verified or has ended, **When** the guardian opens Home, **Then** there is no button, and a direct request is answered as not found.
4. **Given** no connection, **When** the guardian sends, **Then** they are told it was not sent.

### User Story 2 - The teacher sees it on the register (Priority: P1)

The pupil's row says «أبلغت الأسرة بالغياب» (no gendered form: a teacher is not given a pupil's sex, 002). Nothing is marked and no reason is shown.

**Independent Test**: report, open the register, use "mark the remaining present": the pupil stays unmarked and the register cannot be sent until the teacher chooses.

### User Story 3 - The office works from it (Priority: P1)

The office Home says how many pupils are announced absent today and opens the list. Once marked absent, those families are not in «للاتصال».

**Independent Test**: announce two pupils, mark one absent and one late: only the late one is to call.

### User Story 4 - Change and cancel (Priority: P2)

A guardian shortens, extends or cancels a report while it is not over. Registers, lists and counts follow. Every version stays, with who and when.

**Acceptance Scenarios**:

1. **Given** a report that started two days ago, **When** the guardian cancels it, **Then** it ends yesterday and the past days stay announced.
2. **Given** someone changed the report first, **When** the guardian saves, **Then** nothing is overwritten and the newer state is shown.

### User Story 5 - The office records a call (Priority: P2)

A family phones. The office records the same report from the pupil's attendance page or the absent list, as received by phone or at the desk. Past days are allowed.

### User Story 6 - History (Priority: P3)

The pupil's reports are listed for the office and the verified guardians, past and cancelled ones included.

### Edge Cases

- The report arrives after the register was sent: lists and counts follow, the mark does not change.
- The pupil comes anyway: a card scan or the teacher marks present; the report stays until someone cancels it.
- A holiday, or every session of the pupil that day is cancelled: the report is kept and counts nowhere that day.
- The pupil leaves the school or the link ends: access stops, the records stay, and the report shows in no list.
- Two sessions or two groups on a day: the flag shows on each register of that day; the office list has one row for the pupil.
- "Today" is the school's day, also just after midnight.
- A double tap or a retry makes one report.
- Siblings: one report for each child.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A guardian with a current, verified link to an enrolled pupil MUST be able to report that pupil absent for one day or a range, from today to 60 days ahead and at most 14 days, with one reason from a fixed list and no free text.
- **FR-002**: A report MUST NOT create, change or remove any attendance mark, register, charge or pay record.
- **FR-003**: A report MUST NOT overlap another active report of the same pupil; the person is offered the existing one to change.
- **FR-004**: A guardian linked and verified at that moment MUST be able to change or cancel any active report of that pupil, whoever made it, while its last day is today or later. A guardian MUST NOT change days already past: the first day of a started report is fixed, and cancelling it ends it yesterday.
- **FR-005**: The office (director, administrators) MUST be able to record a report for a family, past days included, with the channel (phone or desk), and to change or cancel one with a reason.
- **FR-006**: Each report, change and cancellation MUST be a new record with actor, time and, for an office change or cancellation, reason. Nothing is rewritten or deleted, except the erasure of FR-017.
- **FR-007**: Every register row of a pupil with an active report covering the session's day MUST show that the family announced it, on web, Android and iPhone, online and in the offline roster. It MUST show no reason.
- **FR-008**: "Mark remaining present" MUST leave announced pupils unmarked.
- **FR-009**: The absent pupils list MUST label announced entries and offer a view of all pupils announced for the chosen day who have a session that day, whether or not the register was taken. An announced absent or excused entry MUST NOT appear in «للاتصال» or in the menu count.
- **FR-010**: The office Home MUST state how many pupils are announced absent today and open that view; nothing shows when there is none.
- **FR-011**: A report, change or cancellation by a guardian MUST appear in the notification center of the director and administrators and send them the general push (037), which never names the child, the days or the reason. One made by the office alerts nobody.
- **FR-012**: Access MUST be checked again at every read and action. Ending a link removes that guardian's access; the school's record stays.
- **FR-013**: The reason MUST be readable only by the office and the pupil's guardians whose link is verified and current. It MUST NOT reach teachers, or appear in a push, lock screen, email, log (the entry of a refused request, 032 FR-040, included), audit detail, printed document, export, count, list of the absent pupils, or assistant tool result.
- **FR-014**: Every screen MUST exist on web, Android and iPhone, Arabic first, with the same labels (017 FR-003).
- **FR-015**: The demo school MUST include reports in each state, and its messages go to the demo mailbox.
- **FR-016**: The director's MCP server MUST offer listing, recording, changing and cancelling, within FR-013. The free text of an office reason is left out of tool results too.
- **FR-017**: The reason of each version MUST be erased 90 days after the last day that version names. The days, the actors and the times stay as long as the attendance records they explain.
- **FR-018**: A guardian MUST NOT be shown the name of another guardian of the child, nor the office's written reason: a version says it was made by them, by another guardian or by the administration.

### Key Entities

- **Absence report**: a pupil, first and last day, a reason, a channel. Made of versions; the highest is the current one. Active unless cancelled.

### Personal data

- **Days announced**: needed so that the register, the call list and Home know the absence was announced.
- **Reason** («مرض»، «موعد»، «ظرف عائلي»، «سفر»، «سبب آخر»): «مرض» is health data about a child (GDPR Art. 9; Algerian Law 18-07). It is collected because the office decides from it whether the absence can be excused, and whether to follow up an illness or expect the pupil back on a date, which today it learns only by phoning the family. One word is enough for both, so there is no detail and no free text. Protection: FR-013, enforced by the database for every role but the office and verified guardians, and erasure after 90 days (FR-017), the period 038 uses for its medical label. The period is confirmed with the Law 18-07 review before real data (038 gate G2).
- **Office reason** for a change or cancellation: free text of at most 280 characters, with the usual hint not to write health details. Read by the office only.

### Notifications

FR-011, category attendance. Teachers get no push: the register says it. The child's other guardians get none: the child's page says it.

## Success Criteria *(mandatory)*

- **SC-001**: A guardian with one child completes a report in under 30 seconds and three taps from Home.
- **SC-002**: 100% of the active reports for a session's day show on its register.
- **SC-003**: No announced pupil marked absent or excused is in the to-call count.
- **SC-004**: No report can be read from another school, by a teacher, or by a guardian without a verified link.
- **SC-005**: No reason is older than 90 days after the last day it covers, plus one day for the daily job.

## Assumptions

- Arriving late and leaving early are out of scope; so are adult learners reporting for themselves.
- The office may record a report for any enrolled pupil, whatever the guardians' links.
- No copy promises the family that the absence is excused: «وصل الإبلاغ», never «قُبل العذر».
