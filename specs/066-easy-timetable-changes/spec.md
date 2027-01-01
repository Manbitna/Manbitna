# Feature Specification: Easy timetable changes

**Feature Branch**: `066-easy-timetable-changes`

**Created**: 2026-12-31

**Status**: Draft

**Input**: User description: "I want to make changing the timetables a lot easier than today, which is painfully difficult to do, with a seamless way to make changes to timetables for the audience we're targeting (not tech savvies)."

**Approved screens**: [mockup](../../design/mockups/066-easy-timetable-changes/index.html) and
[notes](../../design/mockups/066-easy-timetable-changes/NOTES.md) (founder, round 6, 2026-12-31).

Words used below:

- **Office**: the director and the administrators of the school.
- **Lesson**: a session of a group on a date. A **regular lesson** repeats every week.
- **Change**: moving a lesson, changing its length, teacher or room, swapping two lessons, cancelling or adding one.
- **Once** («هذه المرة فقط») and **every week** («كل أسبوع»): the two answers to «متى؟».
- **Lesson hours**: the times of day when the timetable shown has regular lessons, on any day of the week.
- **Prepared timetable**: a private copy for Ramadan, exams or a new term, published when it is ready.

## The problem

The office has two separate ways to change the timetable. A lasting change means creating a draft, finding the lesson in
it, editing six fields, saving, previewing and publishing. A single change is made on another page, with typed times and a
required reason. People must know which one they need before they start, and they learn about a clash after saving.

## Clarifications

### Session 2026-12-31 (mockup rounds 1 to 6, founder)

- Q: What does adding a lesson fill in? → A: The teacher, group or room the timetable shows, and the time that was drawn.
- Q: How are lessons at the same time shown? → A: Side by side, as in Google Calendar. There is no "show all" button.
- Q: How is a time chosen? → A: By dragging to any time, not from fixed boxes. The full day is in view and times without
  lessons are clearly marked.
- Q: How is a drag abandoned? → A: Escape.
- Q: What happens when pointing at a lesson? → A: It is highlighted. It does not grow over the others.
- Q: How are teachers and rooms chosen? → A: From a list with a search above it. Taken rooms are clearly marked.
- Q: What does Spotlight offer? → A: Adding a one-off session and changing the timetable.
- The founder approved the recommended answers to the questions in the notes: a confirmed change applies at once (FR-012),
  «هذه المرة فقط» is selected first (FR-010), a lesson can move to another day once (FR-011), notices wait five minutes
  (FR-030), families can be told about a weekly change (FR-029), no typed reason (FR-013), a weekly change also reaches a
  timetable being prepared (FR-018), and later single changes are named (FR-017).

### Session 2026-12-31 (after the spec, founder)

- Q: Where do families see a changed lesson? → A: More visibly than today, and smartly: a push notification, and a card on
  Home for a while, not always. (FR-032 to FR-033b)
- Q: Does a one-off session always tell families? → A: Yes. (FR-027)
- Q: Do times without lessons need a setting? → A: No, they are read from the regular lessons. (FR-003)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Move a lesson (Priority: P1)

Nabila, the director, opens «الجدول» and sees the whole week. She drags Tuesday's lesson of الأولى أ to 10:30. While she
drags, the times that fit are green and the label on the lesson says «مناسب». She lets go. A window shows the lesson
before and after, asks «متى؟» and says who will be told. She keeps «هذه المرة فقط» and confirms. The lesson is in its new
place, with «تراجع» beside the message. She could also have tapped the lesson, chosen «نقلها إلى وقت آخر» and tapped the
new time.

**Why this priority**: Moving a lesson is the most common change and the hardest one today.

**Independent Test**: In the demo school, move one lesson once and another one every week, by dragging and by tapping.
Check the week, the following week, and what the teacher and a guardian see.

**Acceptance Scenarios**:

1. **Given** a regular lesson on Tuesday at 08:00, **When** Nabila moves it to 10:30 «هذه المرة فقط», **Then** only that
   Tuesday changes and the next one is at 08:00.
2. **Given** the same lesson, **When** she chooses «كل أسبوع», **Then** every later Tuesday is at 10:30 and past weeks
   stay as they were.
3. **Given** the teacher has another lesson at the new time, **When** she drops the lesson there, **Then** it goes back and
   the reason names the teacher and the other lesson.
4. **Given** two lessons that fit in each other's place, **When** she drops one on the other, **Then** the window proposes
   to swap them.
5. **Given** a drag in progress, **When** she presses Escape, **Then** the lesson is back in its place and releasing the
   mouse does nothing.
6. **Given** a change she just confirmed, **When** she chooses «تراجع» within five minutes, **Then** the lesson is back
   and nobody received a notice.
7. **Given** a lesson being dragged to a time outside lesson hours, **When** she drops it, **Then** the window warns her
   and lets her continue.

---

### User Story 2 - Change the teacher or the room, or cancel (Priority: P1)

Nabila taps a lesson. Four choices appear, each saying what it is now: another time, another teacher, another room, cancel.
She taps «تغيير الغرفة». Empty rooms come first. Taken rooms are in a group of their own, with a lock, the word «مشغولة»,
who is inside and until when. She picks a room and confirms with the same window.

**Why this priority**: These are the other everyday changes, and they share the same window.

**Independent Test**: Change a teacher once, a teacher every week, a room once, and cancel a lesson once. Check each
person's timetable.

**Acceptance Scenarios**:

1. **Given** eight lessons at 08:00, **When** Nabila opens the room list for one of them, **Then** empty rooms come first
   and each taken room shows its group, its teacher and when it is free.
2. **Given** the teacher list, **When** she types «عربيه», **Then** teachers of «العربية» are found.
3. **Given** a teacher who does not teach the group, **When** Nabila chooses them «كل أسبوع», **Then** the window says the
   group becomes one of theirs from that date, and confirming makes it so.
4. **Given** a lesson, **When** she cancels it once, **Then** the cancellation window of 038 is used, with its short list
   of reasons, and the lesson stays visible as cancelled.
5. **Given** a lesson, **When** she cancels it «كل أسبوع», **Then** it stops from that date and earlier lessons and their
   registers stay.

---

### User Story 3 - Add a lesson where it belongs (Priority: P2)

The timetable shows Amina's week. Nabila presses on an empty place on Monday and drags from 14:45 to 15:30. A window opens
with Amina, Monday and the time filled in. She picks the group. The window says the time fits. She confirms.

**Why this priority**: Less frequent than changing a lesson, and it builds on the same calendar.

**Independent Test**: Add a lesson from the whole school's week, from one teacher's and from one group's. Check what is
filled in each time.

**Acceptance Scenarios**:

1. **Given** the timetable shows one teacher, **When** Nabila draws a time, **Then** the window has that teacher, day, start
   and end, and each can be changed.
2. **Given** a single press on an empty place, **When** the school has a lesson hour there, **Then** that hour is filled in.
3. **Given** a time when the group is busy, **When** the window opens, **Then** it says so and does not let her continue.
4. **Given** she answers «هذه المرة فقط», **When** she confirms, **Then** the lesson is an extra session as in 039.

---

### User Story 4 - Do it from Spotlight (Priority: P2)

Nabila presses Ctrl K and types «حصة إضافية الثالثة أ الأربعاء 09:15». The first result is «إضافة حصة استثنائية» with the
group, date and time. She presses Enter and finds the window filled in. Another day she types «تغيير جدول أمينة» and lands
on Amina's timetable, ready to change.

**Why this priority**: The founder asked for it. The office has neither action in Spotlight today.

**Independent Test**: As director, administrator and teacher, search for each action with and without a name, on the web
and on both phone apps.

**Acceptance Scenarios**:

1. **Given** the director opens Spotlight, **When** nothing is typed, **Then** both actions come first in the suggestions,
   after any register waiting and any pinned task.
2. **Given** a typed group, day and time in any order, **When** she opens the result, **Then** all three are filled in and
   «متى؟» is not asked.
3. **Given** two teachers named رشيد and رشيدة, **When** she types «تغيير جدول رشيد», **Then** both are offered by full name.
4. **Given** a teacher, **When** they search for «تغيير الجدول», **Then** the action is not offered, and their own way to
   add an extra session is unchanged.

---

### User Story 5 - Prepare Ramadan, exams or a new term (Priority: P2)

Before Ramadan, Nabila chooses «إعداد جدول جديد», «جدول لفترة محدودة» and the dates. She gets a private copy of the current
timetable. She changes the lesson hours once and every lesson follows. She changes a few lessons with the same gestures.
A bar counts her changes. She reviews them as sentences, removes one, and publishes.

**Why this priority**: It happens a few times a year, but today it costs hours of typing.

**Independent Test**: Prepare a Ramadan timetable from the demo school's, shorten all the hours, change one teacher,
publish, and check that the regular timetable returns after the last day.

**Acceptance Scenarios**:

1. **Given** five lesson hours, **When** Nabila changes them once, **Then** every lesson of the copy follows, on every day.
2. **Given** new hours that overlap, **When** she tries to continue, **Then** the two hours are named and nothing changes.
3. **Given** a timetable being prepared, **When** a teacher or guardian opens theirs, **Then** they see the current one.
4. **Given** the review, **When** she undoes one line, **Then** only that change is removed.

---

### User Story 6 - Do it on a phone (Priority: P2)

At the school gate, Nabila opens «الجدول» on her phone, taps a lesson and chooses «نقلها إلى وقت آخر». She gets a list of
the times that fit, the same day first. She taps one and confirms.

**Why this priority**: The office works mostly on a computer, but urgent changes happen away from it.

**Independent Test**: Do stories 1 to 4 on Android and iPhone, without dragging.

**Acceptance Scenarios**:

1. **Given** the phone app, **When** she moves a lesson, **Then** only times that fit are listed, then possible swaps, and
   «وقت آخر» lets her type a time.
2. **Given** the same change on Android and iPhone, **When** both are done, **Then** the steps, words and result are the
   same.
3. **Given** no connection, **When** she confirms, **Then** she is told the change was not saved and can try again.

---

### User Story 7 - Know about a change (Priority: P2)

Amina's phone tells her that Tuesday's lesson moved. Her timetable shows the new time and the old one. Adam's mother sees a
card on Home and the change in Adam's timetable.

**Why this priority**: A change nobody hears about is worse than no change.

**Independent Test**: Make a change with and without the families' tick. Check the notices, the cards and the demo mailbox.

**Acceptance Scenarios**:

1. **Given** a move confirmed at 09:00 for the next day, **When** five minutes have passed, **Then** the teacher is told
   and, if ticked, the group's guardians.
2. **Given** a lesson that starts within two hours, **When** the change is confirmed, **Then** the notices leave at once.
3. **Given** a guardian, **When** a lesson of their child moves, **Then** they get a push that says the old and the new time,
   and it opens the child's timetable on that lesson.
4. **Given** a change made ten days ahead, **When** two days have passed, **Then** the card is gone from Home, and it comes
   back the day before the lesson.
5. **Given** the card, **When** the guardian taps «فهمت», **Then** it is gone on all their devices and the lesson keeps its
   mark in the timetable.
6. **Given** a swap of two lessons of one child, **When** the notices leave, **Then** the guardian gets one push and the
   child has one card with both lessons.

### Edge Cases

- Two people change the same lesson at the same moment: the second one is told what changed and sees the current week.
- The place was free when it was shown and is taken when the change is confirmed: nothing is saved and the reason is shown.
- A weekly change clashes only in a later week, for example with a single change already made there: the window names that
  week before anything is saved.
- A lesson moved every week falls on a holiday in some weeks: it does not take place on those days.
- The lesson has started or is in the past, or its register has a mark: it opens for reading and cannot be changed here.
- A weekly change is made on a day when today's lesson has already started: it applies from the next one.
- The week shown is in a temporary timetable: a weekly change applies until that timetable ends, and the regular one is
  untouched. The window says so.
- The group's activity period ends before the new date: the place does not fit and the reason says so.
- A pupil of the group has another lesson at the new time: it is a warning, as today.
- More than eight lessons at once: the open day scrolls sideways.
- Very short lessons: the group's name stays readable, and the rest is in the tooltip and in the window.
- A school with no lessons yet: no time is striped, the day runs from 08:00 to 17:00, and one press takes one hour.
- Undo after the place was taken again, after the lesson started, or after a mark: refused, with the reason.
- The person who is changing the timetable loses the office role during the change: confirming is refused.

## Requirements *(mandatory)*

### Functional Requirements

**The week**

- **FR-001**: The office's «الجدول» page MUST be the place where the timetable is changed. There is no edit mode to enter,
  and the words draft, version and publish do not appear on the way to a single change.
- **FR-002**: The week MUST be drawn to scale on a time axis, with the full day in view on a desktop screen without
  scrolling down. It runs from half an hour before the first lesson hour to at least one hour after the last one, and
  farther when a lesson falls outside. It scales to the window down to a readable minimum, below which the page scrolls.
- **FR-003**: Times outside lesson hours MUST be striped, before, between and after them. Weekly rest days, holidays and
  closures stay shaded with their reason, and all seven days stay visible (013 FR-002, FR-003). The current time is shown
  as a line on today.
- **FR-004**: Lessons that overlap MUST share the width of the day, and a lesson MUST use the free width beside it. When
  more than two overlap in a day of the week shown, one day opens wide enough for each of its lessons to be read, and the
  other days stay beside it as narrow previews. Today opens first, otherwise the first teaching day. One press on another
  day opens it. After a change, the day of the changed lesson opens. No button that counts or lists hidden lessons is
  used.
  *Amended 2027-01-01 (Amended by 067): The whole-week overview with all seven days at equal width is now the default.
  Slots with three or more overlapping lessons collapse into a proportional cluster card that opens a centered modal
  (bottom sheet on narrow screens) listing every lesson with direct edit actions and a button to zoom that day. Day focus
  is on demand through the toolbar toggle («الأسبوع» / «تركيز يوم») or by clicking any day header (067 FR-001 to FR-008).*
- **FR-005**: Pointing at a lesson, or reaching it with the keyboard, MUST highlight it without changing its size or
  covering another lesson. Its full text MUST be available in a tooltip and to screen readers.
- **FR-006**: The page MUST let the office show the whole school, one group, one teacher or one room, and move between
  weeks.
  *Amended 2027-01-01 (Amended by 067): Dated timetable views use the compact three-part segmented week selector
  («الأسبوع السابق», «هذا الأسبوع», «الأسبوع التالي») without the long bilingual Gregorian and Hijri date-range sentence.
  The active «هذا الأسبوع» segment carries the school tint only on the current week, and a compact month and year tag
  appears in the toolbar on other weeks (067 FR-009 to FR-013).*

**Changing a lesson**

- **FR-007**: Pressing a lesson MUST open four choices: another time, another teacher, another room, cancel. Each says what
  it is now. The window also links to the lesson's own page and register.
- **FR-008**: With a mouse or a pen, dragging a lesson MUST move it to any time and day by quarter hours, and dragging its
  bottom edge MUST change its length. While it moves, the times that fit are green, the lessons in its way are red, the
  others fade, and a label on it says the result in words: fits, a warning, the reason it does not fit, or a swap. Colour
  is never the only sign.
- **FR-009**: Escape MUST cancel a drag of any kind and leave everything as it was. Every result of dragging MUST also be
  reachable by pressing the lesson and then the new time, by typing the day and time, and with the keyboard alone. On a
  touch screen a drag scrolls the page.
- **FR-010**: Every change outside a prepared timetable MUST be confirmed in one window showing the lesson before and after,
  «متى؟» with «هذه المرة فقط» selected first and «كل أسبوع», each with its date, any warning, and who will be told. The
  confirming button repeats the answer.
- **FR-011**: A change made once MUST be able to move the lesson to another day of the same term, inside the group's
  activity period. The original place shows that the lesson moved.
- **FR-012**: A confirmed change MUST apply at once for everyone who sees the lesson, with no draft or publishing step. A
  change applies completely or not at all, including a swap and a weekly change.
- **FR-013**: No typed reason is asked for a change of time, length, teacher or room. Cancelling once follows 038 (its
  confirmation, reasons and notice). Cancelling every week ends the lesson from that date and asks for no reason.
- **FR-014**: The teacher and room lists MUST have a search above them that ignores hamza, taa marbuta and vowels. Teachers
  are found by name or subject. Free teachers come first, then those outside their recorded hours, then the busy ones with
  whom and until when; other employees follow in a group of their own (003 FR-026). Empty rooms come first; taken rooms
  are in their own group with a lock, a grey row, the word «مشغولة», who is inside and until when.
- **FR-015**: For a single lesson, the teacher list MUST link to reporting an absence and finding cover (004), which stays
  the way to replace an absent teacher.

**Weekly changes**

- **FR-016**: A change made every week MUST apply from the first week in which neither the old nor the new time of the lesson
  has started, to the end of the timetable in force on that date. No week loses its lesson because of the change. Earlier
  lessons, registers and history stay as they were. A weekly change already planned for a later date keeps what this change
  does not touch.
  *Amended 2027-01-01 (Amended by 067 FR-033): Authorised office members may start a permanent weekly change from a
  recurring session that has already started, passed, or has a marked or locked register. The change takes effect from the
  first upcoming unstarted week (strictly after any marked or locked occurrence), hides and refuses one-off edits, and
  leaves past records untouched. Non-recurring extra sessions that have started or been marked remain read only.*
- **FR-017**: Before confirming a weekly change, the system MUST check every later week it touches. A clash names its week
  and stops the change. Single changes already made to later lessons are named, and the person chooses to keep them or to
  replace them; keeping them is selected first.
- **FR-018**: When a new regular timetable is being prepared, a weekly change MUST also be applied to it if the lesson is
  still the same there and the place fits, and the window says so. Otherwise the prepared timetable keeps its own and the
  window says that.
- **FR-019**: A weekly change of teacher MUST assign the new teacher to the group from that date when they are not already
  assigned, and say so before confirming. It does not end the other teacher's assignment.
- **FR-020**: Weekly changes made this way MUST NOT appear as separate timetables in «النسخ والمسوّدات». They appear in the
  history of the timetable they changed.

**What fits**

- **FR-021**: A place MUST be refused when the group, the teacher or a chosen room is already taken, or the date is a
  holiday, a closure or outside the group's activity period. The reason names who or what is taken.
- **FR-022**: These MUST be warnings that can be passed: a time more than 15 minutes outside lesson hours, a time outside
  the teacher's recorded hours, a weekly rest day or a day the programme does not teach, and pupils of the group who have
  another lesson.
- **FR-023**: When the lesson's room is taken at the new time and the person did not choose that room, the system MUST
  propose an empty one and say so. It never changes a room or teacher without showing it (003 FR-024).
- **FR-024**: When a place is refused only because of one other lesson and each fits in the other's place, the system MUST
  propose to swap them.
- **FR-025**: The places shown are a help. The rules MUST be checked again when the change is confirmed, against the
  timetable as it is then.

**Adding**

- **FR-026**: Pressing on an empty place and dragging MUST choose the time of a new lesson by quarter hours. A single press
  takes the lesson hour there, or one hour. The window has the drawn day and time, and the teacher, group or room the
  timetable shows; a group brings its teacher. Everything can be changed, and the window says at once whether it fits.
- **FR-027**: A lesson added once MUST be an extra session under 039, with its session type, its optional note and its rule
  that families are always told, so the tick box of FR-029 is not shown. A lesson added every week joins the timetable
  under FR-016 to FR-020.

**Telling people**

- **FR-028**: The teachers concerned MUST always be told of a change, including the one who no longer teaches the lesson.
  The person who made the change is not told of it.
- **FR-029**: The guardians of the groups concerned MUST be told of a change made once or every week unless the person
  unticks it. The box is ticked at first and names the groups and the number of pupils.
- **FR-030**: Notices MUST leave five minutes after confirming, or at once when a lesson concerned starts within two hours.
  Several changes to the same lesson before they leave make one notice with the final result. A change undone before then
  sends nothing. A change undone later sends a notice to those who received the first one.
- **FR-031**: The notice follows 003 FR-025: group, day, date, time and room, with the old time when it moved and the new
  teacher's name when the teacher changed. It has no reason and no other pupil's name. A weekly change says «كل أسبوع» and from which date.
- **FR-032**: Guardians MUST be told of a changed, moved or swapped lesson by a push, a card on Home, and a mark on the
  lesson in the child's timetable and on the child's page. The notice is not in «الرسائل», where it goes today. Cancelled lessons (038) and extra sessions (039) keep their notices and also get the card.
- **FR-032a**: The Home card MUST appear only while it is useful. It shows for two days after the notice, and again from the
  day before the lesson until the lesson ends. For a weekly change, the lesson is the first one at the new time. «فهمت»
  hides it earlier on every device of that guardian, and a new change to the lesson shows it again. A card never needs
  to be removed by the school.
- **FR-032b**: There MUST be at most one card for each child, with the nearest change first, up to three changes, and a
  link to the child's timetable for the rest. It says the child, the group, the old and the new day and time, the room when
  it changed, and once or from which date.
- **FR-032c**: The mark in the timetable MUST stay on a lesson changed once, for as long as the lesson can be seen. A weekly
  change is marked in the first week at the new time only.
- **FR-033**: The push and the email MUST say what changed, under the rules of 037 and 050, and leave with the notice of
  FR-030. Opening one leads to the changed lesson in the child's timetable. The teachers of FR-028 get the existing
  mandatory notification of a lesson change.
- **FR-033a**: A guardian MUST get at most one push for each of their children for one confirmed change, even when it moves
  several lessons, and it names only that child (050). A change to a lesson that starts within two hours is sent as
  time-sensitive, so the phone shows it at once.
- **FR-033b**: Families' notifications of a lesson change are in the existing optional category, on by default. A guardian
  who turned it off still has the card and the mark.

**Undoing and history**

- **FR-034**: After each change, a message MUST offer «تراجع», and the changes to lessons that have not started MUST be
  listed under the timetable as sentences with who made them, when, and «تراجع».
- **FR-035**: Undoing MUST be a new record with its person and time, and never erases the change. It is refused, with the
  reason, when the old place is taken, when a lesson concerned has started, or when its register holds a mark.
- **FR-036**: Every change MUST be recorded with who, when, before, after and whether it was once or every week.

**Preparing a timetable**

- **FR-037**: «إعداد جدول جديد» MUST ask only whether it is for a limited period or the rest of the year, and the dates. It
  starts from a copy of the current timetable and gets a name from its dates that can be changed later.
- **FR-038**: A prepared timetable MUST be changed with the same gestures, without «متى؟» or notices, and only the office
  sees it. A bar counts the changes and says nobody sees them yet.
- **FR-039**: The office MUST be able to change the lesson hours of a prepared timetable in one window. Every lesson at an
  hour follows it on every day. A lesson that did not match an hour keeps its length. Hours that overlap are named and stop
  the change.
- **FR-040**: The review MUST list each change as a sentence that can be undone, name the clashes that stop publishing and
  the lessons outside a teacher's recorded hours, and say who will see the timetable after publishing. Publishing keeps the
  rules of 003, including that it is silent.

**Spotlight**

- **FR-041**: Spotlight MUST offer the office «إضافة حصة استثنائية» and «تغيير الجدول», alone or with a group or a teacher.
  Before typing they come first among the office's suggestions, after a register waiting and pinned tasks. They are also
  offered on a group or a teacher found by name.
- **FR-042**: A group, a teacher, a day or date and a time MUST be understood in any order with the first action, and a
  group or a teacher with the second. What was understood is shown in the result before it opens. What was not understood
  is never dropped silently (044 FR-009).
- **FR-043**: «إضافة حصة استثنائية» MUST open the window of FR-026 with what was typed, accept any date 039 allows, and not
  ask «متى؟». «تغيير الجدول» MUST open the timetable on the teacher or group typed, otherwise on the whole school. Opening
  a result changes nothing by itself.
- **FR-044**: Both actions MUST be found with everyday words in Arabic, French and English, for example «حصة استدراك»,
  «emploi du temps» and "timetable".

**Phones and other surfaces**

- **FR-045**: Android and iPhone MUST offer stories 1 to 4 to the office in the same change (017 FR-003), with one day at a
  time and a list of times that fit instead of dragging. Narrow web pages work the same way. Windows are centred on a
  desktop and bottom sheets on phones and narrow pages.
- **FR-046**: Preparing a timetable (story 5) is on the web. A phone shows that one is being prepared.
- **FR-047**: The director's assistant (026) MUST be able to make the same changes, once or every week, under the same rules
  and with an explicit confirmation showing before and after.

**Access**

- **FR-048**: Only the director and the administrators of the school MAY change the timetable. Access is checked again when
  reading and when confirming. Teachers, guardians and students read what 003 and 019 allow; a teacher keeps the rights of
  038 and 039 over their own lessons.
- **FR-049**: Automated tests MUST cover: another school's lesson, teacher, group and room; a teacher, a guardian and a
  student trying to make a change; a role ended between opening and confirming; an out-of-date confirmation; and two people
  changing the same lesson.
- **FR-050**: Who holds a room or teaches at a time MUST be shown only to the office. Guardian notices never name other
  pupils or teachers' phone numbers.

**Delivery**

- **FR-051**: All text MUST be translated, Arabic first and right to left, and work for a second school with other days,
  hours and time zone.
- **FR-052**: Each change MUST fit the pilot's limits for one request, including a weekly change that touches every week to
  the end of the year.
- **FR-053**: The demo school MUST include a recent change of each kind, a day with at least eight lessons at once, and a
  timetable being prepared. Its notices go to the demo mailbox.
- **FR-054**: This feature changes these requirements. The affected specs MUST be amended in the change that builds each
  part:

| Spec | What changes |
|---|---|
| 003 FR-011, FR-013 | A single weekly change needs no draft or preview; its window shows who is concerned |
| 003 FR-014 | A change made once may move to another day, and asks for no reason |
| 003 FR-025 | Weekly changes made here tell people; notices may wait five minutes; families get a card instead of a message in «الرسائل» |
| 013 FR-006, FR-007 | Overlaps follow FR-004 instead of a count in the cell |
| 013 FR-026, FR-028 | Preparing starts from «الجدول», and its drag editor becomes the week of FR-002 |
| 019 FR-004 | «الجدول» opens the week that can be changed |
| 038 FR-051 | The office can also end a lesson every week |
| 039 FR-006, FR-028 | The office adds an extra session from the week and Spotlight; its notice may wait five minutes |
| 037 and 050, their lists of events | A weekly change, a late undo, and where the notice opens |
| 044 FR-005, FR-011 | The two office actions and their place before typing |

### Key Entities

- **Timetable change**: what was changed, once or every week, from which date, before and after, who made it, when, and
  whether it was undone. A swap or a change of hours is one change with several lessons.
- **Pending notice**: the notice of a change, who it is for, and when it leaves. It is dropped when the change is undone.
- **Lesson hours**: the times at which the regular lessons of a timetable take place. They are read from its lessons, and
  each timetable has its own.
- **Change card**: what a guardian sees on Home for one child. It is worked out from the changes and the time, and only the
  «فهمت» of a guardian is recorded.
- **Prepared timetable**: the existing draft of 003, with its list of changes since the copy.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: At least two of three office staff who have never seen the screen move a lesson to another day, for good, in
  under one minute and without help.
- **SC-002**: An office member makes one room change and one cancellation in under one minute (003 SC-002 allowed three).
- **SC-003**: Moving a lesson takes one drag and one confirmation, or at most five presses without dragging.
- **SC-004**: No change creates a double booking of a group, a teacher or a room, including when two people confirm at the
  same time.
- **SC-005**: Everyone concerned sees a confirmed change the next time they open their timetable, and nobody receives a
  notice for a change undone within five minutes, unless a lesson concerned started within two hours.
- **SC-006**: With eight lessons at the same hour, each group's name can be read in the open day on a 1280-pixel screen.
- **SC-007**: Changing all the lesson hours for Ramadan takes one window and under three minutes.
- **SC-008**: From Spotlight, a one-off session with its group, day and time typed is added in under 30 seconds.
- **SC-009**: Every past lesson, register and notice is identical before and after a weekly change.
- **SC-010**: No change card is on a guardian's Home after the changed lesson has ended.

## Assumptions

- Lesson hours are read from the regular lessons, so the school has nothing to set up. A setting can be added if a school
  asks for one.
- The mockup draws the five teaching days. The product keeps showing all seven (013); rest days without lessons are narrow.
- In the mockup, the window for a one-off session has a box to tell families. It is not built: they are always told
  (founder, 2026-12-31).
- The group's recorded teachers, rooms, availability, holidays and terms already exist (003).
- Changes need a connection. They are not kept on the device to be sent later.

## Out of Scope

- Teachers changing the timetable, beyond what 038 and 039 allow.
- Automatic timetable generation, and timetables that alternate between two weeks.
- Preparing a timetable on a phone.
- Moving several lessons in one drag.

## Dependencies

- 003 (timetable), 005 (school notices), 004 (absence and cover), 013 and 019 (how timetables are shown and who sees them), 017 (parity of the
  phone apps), 026 (assistant), 037 and 050 (push and email), 038 (cancelling), 039 (extra sessions), 044 (Spotlight).
