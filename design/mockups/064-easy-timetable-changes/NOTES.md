# 064 · Easy timetable changes: mockup notes

Status: approved by the founder on 2026-12-31 (round 6), with the recommended answers below. The spec is
[064](../../../specs/064-easy-timetable-changes/spec.md); where the two differ, the spec wins.

Open `index.html` over HTTP from the repo root. Every frame is live: it opens at the step in its caption and can be
clicked on from there. `overview.png` is the whole page. `app.js` holds the screens and real clash checks on the demo
school's timetable; `shell.js` is the product shell captured for 061. Fictional people; today is Sunday 10 January 2027.

## The problem

The office has two systems for one need. A lasting change goes through a timetable version: create a draft (5 fields),
find the lesson in it, edit it (6 fields), save, preview, publish. A single change goes through another page, with typed
times and a required reason. The person must know which one they need before starting, and clashes appear after saving.

## The proposal

1. Tap the lesson. 2. Say what changes: time, teacher, room, cancel. 3. Pick a place that fits. 4. Answer «متى؟»:
«هذه المرة فقط» or «كل أسبوع». 5. Confirm. «تراجع» stays available.

The words draft, version, publish and one-off do not appear on this path. A draft remains for preparing a whole
timetable (Ramadan, exams, a new term), changed with the same taps.

## Screens drawn

- Web, office: the week, lesson choices, choosing a place, confirming, done with undo and recent changes, another
  teacher, another room, swap, typing the time, many lessons at once, drawing a new lesson, dragging, add a lesson, prepare a timetable, school hours, review and publish.
- Android and iPhone, office: the day, lesson choices, times that fit, confirming, done, another teacher, another room.
- Android and iPhone, teacher (جدولي) and guardian (Home card).

Not drawn: Friday and Saturday (the demo has one Saturday lesson, left out here), past lessons, the list of reasons when cancelling once, narrow web
(it takes the phone layout with bottom sheets), preparing a timetable on phones (same steps), dark mode, the student's view.

## Decided, founder, round 1

- The confirmation (before, after, «متى؟», who is told) is approved as drawn.
- Adding a lesson uses what the table shows. The selected teacher, group or room comes filled in, and can be changed.
- A lesson can be dragged to another time. Dropping opens the same confirmation. A blocked place sends the lesson back
  and says why; a place where two lessons fit each other proposes the swap. Mouse and pen only: on a touch screen a
  drag scrolls the page, so phones keep the list of times. Every drag has the same result by tapping, which also
  serves the keyboard and screen readers.
- The teacher and room lists have a search above them. It ignores hamza, taa marbuta and vowels, and finds a teacher
  by subject.
- A taken room has its own group, a lock, a grey row and the word «مشغولة», with who is inside and until when. Busy
  teachers use the same signs.

## Decided, founder, round 2

- No «عرض كل الحصص» button inside the table. Overlaps follow Google Calendar.

How it is drawn:

- The week is to scale: a lesson is as tall as it is long, and one that starts at 08:30 begins halfway down the hour.
- Lessons that overlap split the width of the day. A lesson takes any free width beside it.
- Google squeezes eight events into a narrow day until the names are unreadable. Here, when more than two lessons
  overlap, one day opens wide and the others stay beside it as a preview. Today opens first; a tap on another day
  opens it. After a change, the day of the changed lesson opens. Above eight at once, the open day scrolls sideways.
- Pointing at a card, or reaching it with the keyboard, only highlights it (founder, round 5): it never grows over the
  others. Names that are cut off show in full in the tooltip, and in the window that a tap opens.
- A lesson can be dropped on a folded day.
- Phones keep the list of the day, where nothing overlaps.

## Decided, founder, round 3

- No predefined boxes. Pressing on an empty place and dragging chooses the time, as in Google Calendar.
- The full day is in view.
- Times when no lesson should take place are clearly marked.

How it is drawn (the week is approved in round 4):

- The day runs from 07:30 to 17:00 (longer if a lesson falls outside) and scales to the window. Nothing is folded.
- Drawing and moving go by quarter hours. A single press takes the school's hour under the pointer, or one hour.
- Striped times are outside the school's lesson hours: before, between and after them. A lesson can still go there,
  with the warning «خارج أوقات الحصص». The mockup takes these hours from the lessons themselves; the spec must say
  where a school sets them, and add closed days from the calendar.
- While a lesson moves, green is where it fits, the lessons in its way are red and the others fade. The label on the
  moving lesson says the result in words, so colour is never the only sign.
- Dragging the bottom edge of a lesson changes how long it lasts.
- Without a mouse: «نقلها إلى وقت آخر» then one press on the new time, or «كتابة الوقت».

The shipped drag editor (`static/js/timetable-grid.js`) already draws to scale, so the spec can start from its grid.

## Decided, founder, round 4

- The week is approved as drawn.
- Escape cancels a drag: moving a lesson, changing its length or drawing a new one. The lesson is back where it was and
  releasing the mouse afterwards does nothing.
- Spotlight gets two actions for the office: add a one-off session, and change the timetable.

How the actions are drawn:

- «إضافة حصة استثنائية»: a group, a teacher, a day and a time can be typed with it in any order. The form opens with
  them filled in, and what is missing is chosen there. «متى؟» is not asked, because the action already says once.
- «تغيير الجدول»: opens the timetable, on the teacher or group that was typed.
- Both come first before typing, and are offered on a group or a teacher found by name. Same on Android and iPhone.

What the product has today (044): `extra-session` is in the task list (`crates/app/src/spotlight.rs`) for teachers only,
and needs a group first. The timetable is a page result, and `move-lesson` needs a lesson first. The spec amends 044
FR-005 and FR-011 (order before typing) and gives the office the 039 session. Teachers keep `extra-session` as it is
and do not get «تغيير الجدول».

## Entry points

- «الجدول»: the week becomes the editor. Today its lessons open the session page; that link moves into the choices.
- To add in the spec: the same choices from a lesson in the week of a group, a teacher or a room (019), and from «اليوم».

## What the product already gives

- The clash rules, availability warnings and "assign this teacher and continue" (`crates/app/src/timetable.rs`).
- Copying a version and publishing it from a date, and applying a one-off change at once (003 FR-014).
- Notices to teachers and guardians for one-off changes (003 FR-025), «معدّلة» marks, the toast with undo.

## Open product questions (recommended answer drawn)

1. Apply one change at once, without draft or publish? Yes. The confirmation shows before, after and who is told.
2. Which answer to «متى؟» is selected first? «هذه المرة فقط», the one that does least harm. The button repeats it.
3. Move to another day «هذه المرة فقط»? Yes. New: today a one-off change keeps the session's date.
4. When do notices leave? Five minutes after confirming, so an undo reaches nobody; at once when the lesson starts
   within two hours.
5. Tell families about a «كل أسبوع» change? Yes, with the same tick box. Today publishing a version is silent (FR-025).
6. Keep the required reason? No for time, teacher and room. Cancelling once keeps its list (038).
7. «كل أسبوع» while a new regular timetable is being prepared? Apply it to both, and say so. Only one regular draft can
   exist, so the quick change cannot use that draft.
8. A lesson moved every week that already has single changes ahead? Name them in the confirmation and ask.
9. A teacher absent today? Unchanged: absence and cover (004) stay the way to replace someone for a day off.
   «تغيير المعلّم» for a single lesson should link to it.

## To put in the spec

- Spotlight: the two actions with their words in Arabic, French and English, a day and a time read from the text, the
  rows on both phone apps, and the same access checks as the pages they open. The one-off form keeps the session type
  of 039 (school-editable list) and any date, neither of which is drawn here.

- Amends 003 FR-011, FR-013, FR-014, FR-025 and US4, and 013: its drag editor and the drag here
  become one, on the week itself.
- «كل أسبوع» creates and publishes a version in one transaction. It must check every later week, not only the one
  shown, and stay within 10 ms of CPU and 50 subrequests. Small versions must not flood «النسخ والمسوّدات».
- A swap and a change of school hours touch several slots together; the no-overlap constraints must hold at the end of
  the change, not after each slot.
- Undo is a new record with actor and time, never a deletion (constitution IV). It is refused when the place was taken
  since, once the lesson has started, or when its register holds a mark.
- The places offered are computed for display and checked again when confirming.
- Who may change is unchanged: director and administrator. Teachers and guardians read only. Access tests: other
  school, teacher, guardian, a stale confirmation, two people changing the same lesson.
- The guardian card sits on Home and the child's page, never in «الرسائل».
- Android and iPhone together (017 FR-003); MCP tools for the same changes; Spotlight action «تغيير حصة».
- Demo seed: one recent change of each kind. The delayed notice needs its demo mailbox port and push event.
- Test with two or three office staff: "move this lesson to Thursday, for good", without help, in under a minute.
