# 052 · Audio on a scheduled session

[Teacher timetable](index.html#teacher/week) · [Register](index.html#teacher/session) · [Pupil timetable](index.html#pupil/week) · [Guardian Home](index.html#guardian) · [Live controls](room.html)

## Settled direction

Audio belongs to an existing session. Every view uses the same fictional Maths occurrence, class 5A, Tuesday 15 December, 10:00–10:30 in room 3. Starting audio never creates another calendar item. Stopping it leaves the register, room booking, attendance and pay unchanged.

## Walkthrough

1. Open the teacher’s timetable. Select فتح سجلّ الحصّة on Maths. Choose تشغيل الصوت in the session header. Keep the whole class or select a subset, then review the names and confirm microphone access. Only the current teacher or authorised cover can start.
2. On Pupil Home or the timetable, find صوت مباشر on that same row. Open عرض الحصّة. Check the teacher, child, time and room. Choose الانضمام للاستماع to enter muted. A start alert opens these details. On Guardian Home switch to سليم to see a different child's schedule. The “No audio access” scenario keeps Maths visible without exposing the broadcast.
3. In the room, teachers can mute themselves or stop a pupil’s turn. Permission to speak still requires the pupil to open their own microphone. Only teachers see the roster. Confirm إيقاف الصوت and return to the same register. The timetable entry remains.

The preview shows one week with a day picker and a simplified register. Attendance editing and unrelated timetable navigation are outside the walkthrough. The role and scenario controls load independent fictional examples. For review, selected invitees appear connected immediately. Device transfer, microphone checks and admission are simulated. No live media or messages leave the page.

## Spec amendments before implementation

- Rewrite 052 US1 and FR-001–005 around the existing 003 occurrence ID. Resolve the current assignment or valid cover from that occurrence. Replace group-level creation with a session action. Carry the occurrence through audience review, admission, moderation and FR-016 audit events. Keep repeat starts idempotent and preserve the teacher and group concurrency limits.
- Amend FR-006–008 and FR-017. Show the live marker and the action only to eligible invitees, on the ordinary session row across Home, 019 timetables and the selected child's schedule. Link push and authenticated alerts to the same occurrence. Guard against stale membership, sibling leakage and exposing a subset invitation. Keep one alert per eligible account and child.
- Extend FR-009–014 to revalidate the session and authority on entry, reconnect and handoff. Require verified removal of an earlier device before transfer. Close audio on cancellation, loss of authority or deadline. Do not copy a live connection to a rescheduled occurrence. Keep FR-015 separation from attendance, pay and 039 notices.
- For FR-018, attach the fictional demo state to an existing scheduled session. Keep alerts in the demo mailbox. Verify role access, cancellation races, stale links, microphone refusal, muted re-entry and parity on web, Android and iPhone. Connector access follows the existing session grants. Joining, speaking and moderation stay interactive.

## Assumptions for implementation review

- Start window and deadline. Recommend allowing starts during an active session only, with the earliest of its scheduled end, cover expiry and the existing 30-minute cap. A longer session needs a decision on whether a teacher can restart audio.
- Use the timetable occurrence and teacher of record for eligibility. Use session details where there is no per-session register.
- Audience. The approved design preserves 052’s whole-class default and optional subset. The teacher can offer a turn without waiting for a raised hand. An offer never activates a pupil’s microphone.
