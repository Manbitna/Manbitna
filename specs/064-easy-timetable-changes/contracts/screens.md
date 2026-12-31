# Web routes, screens and messages

The approved screens are in the [mockup](../../../design/mockups/064-easy-timetable-changes/index.html). This file adds what
a drawing does not say.

## Web routes

Under `/s/{slug}/{role}/office`. Reads need `ViewDraftTimetable` or `ViewSchedule`, writes the action that guards timetable
publication today.

| Route | Does |
|---|---|
| `GET timetables` | The week, `?week=&subject=&id=&lesson=`. `lesson` opens its window |
| `GET timetables/regular` | The list of timetables that this page shows today (013 FR-024 to FR-030), linked from the header |
| `GET timetable-lessons/{id}` | Window with the four choices, `?view=time,teacher,room` |
| `GET timetable-lessons/{id}/blocks` | JSON `blocks` for the island |
| `GET timetable-lessons/new` | Window of a new lesson, `?date=&start=&end=&group=&teacher=&room=&once=1` |
| `POST timetable-changes/preview` | The confirmation window |
| `POST timetable-changes` | Confirms. Answers the week and a toast with «تراجع» |
| `POST timetable-changes/{id}/undo` | Undoes |
| `POST timetables/{id}/hours` | Changes the hours of a prepared timetable |
| `POST timetables/{id}/slots/{key}/reset` | Undoes one line of the review |

`GET office/sessions/{id}/change` redirects to the week with the lesson's window open, and `GET office/sessions/week` to the
week. The existing slot, publish and discard
routes serve the prepared timetable. A teacher, guardian or student gets the usual refusal on all of them.

## The island

`timetable-grid.js` keeps its name. It draws a new time, moves, changes a length, cancels on Escape, and asks the server for
the window. It has no words and no rule of its own. Without JavaScript each lesson is a link to its window, and the
window has the list of times and the typed time.

Keyboard: arrows move the focused lesson by a quarter hour or a day, Shift with arrows changes its length, Enter opens the
confirmation, Escape puts it back. Results are read out through the existing live region.

## Phones

| Screen | Android and iPhone |
|---|---|
| «الجدول» | One day on a time axis, seven-day switcher, a subject picker, «+» |
| Lesson | Bottom sheet with the four choices |
| Another time | Times that fit, the same day first, then swaps, then «وقت آخر» |
| Teacher, room | List with search, sections of `Choice.section` |
| Confirm | Before and after, «متى؟», tick box, button that repeats the answer |
| Guardian Home | The card, one for each child, with «فهمت» |

## Notifications

| To | Event | Category | Line (Arabic first, in the catalogue) |
|---|---|---|---|
| Teacher | `session_changed_by_office` | `cover_action`, mandatory | «تغيّرت حصة الأولى أ: من الثلاثاء 08:00 إلى الأربعاء 10:30» |
| Guardian | `lesson_changed` | `school_notices`, optional | «تغيّر موعد حصة سلمى: من الثلاثاء 08:00 إلى الأربعاء 10:30» |
| Guardian | `lesson_changed_soon` | `school_notices`, optional, time-sensitive | «تغيير اليوم في حصة سلمى: 10:30 بدل 08:00» |
| Guardian | `lesson_changed_weekly` | `school_notices`, optional | «ابتداءً من 12 يناير، حصة سلمى كل أربعاء 10:30» |
| Guardian | `lesson_change_undone` | `school_notices`, optional | «عادت حصة سلمى إلى موعدها: الثلاثاء 08:00» |

A teacher gets the same line for a weekly change or a late undo. The email has the details table of 050. The link opens the
child's week on that lesson, or the teacher's week. When access has ended it shows the usual unavailable page.

## Spotlight

| Key | Target | Roles | Opens |
|---|---|---|---|
| `add-extra-lesson` | none or a group or a teacher | Office | The new lesson window, `once=1` |
| `change-timetable` | none or a group or a teacher | Office | The week on that subject |

`extra-session` stays the teacher's. A typed time is a new value to read (`08:30`, `8h30`, «الثامنة والنصف»). Both apps get
the target and its values from the same answer.
