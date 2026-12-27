# 052 · Audio on a scheduled session

[Teacher register](index.html#teacher/session) · [Pupil timetable](index.html#pupil/week) · [Guardian Home](index.html#guardian) · [Live controls](room.html) · [Reconnect](room.html#retry)

The 10:00–11:00 Maths session for class 5A stays on the timetable throughout. A teacher can stop and restart audio until the scheduled end. A substitute’s authority may expire sooner. No separate timer cuts the class short. Attendance, room booking and pay stay unchanged.

## Try the walkthrough

1. Open «تشغيل الصوت» in the register. One sheet shows the whole class by default. Choose «اختيار تلاميذ» for a subset. Check the names and count, then tap «تشغيل الآن». Only the teacher of record or authorised cover gets this control.
2. Confirm «إيقاف الصوت». The same register now offers «إعادة تشغيل الصوت». Review the audience again. Try a different selection. Each confirmed restart gets a fresh broadcast and one start alert per eligible recipient. The session-ended example has no start action.
3. On the pupil timetable, find «صوت مباشر» on Maths. The row names the teacher and child and explains who can hear them. Tap «الانضمام للاستماع» to listen muted. An old alert cannot enter a newer broadcast. Switch guardian profiles to check that the other child sees only their own schedule.
4. In the room, use the connection menu to simulate a short interruption, repeated failures or offline mode. Select Connected to restore the network. The same room returns muted. A pupil needs another offer and must explicitly enable the microphone. Try the terminal cases for lost access, closure and a new broadcast. None retries automatically.
5. The teacher can offer a turn before a pupil raises a hand, cancel an offer or mute a speaker. A teacher cannot open a pupil’s microphone. Only the teacher sees a named roster.

## What the preview simulates

Web and phone frames share state. The role and scenario controls load fictional examples. For review, selected invitees appear connected immediately. The example uses a fixed schedule, simplified register and simulated retry timer. It never requests microphone access, calls a provider, changes attendance or sends a real notification. The [room contract](../../../specs/052-online-course/contracts/room.md) defines server checks, credential handling and notification rules for implementation.

## Preview states

[Stopped with restart available](restart.png) · [Offline](offline.png) · [Retrying](recovery.png) · [Reconnected and muted](reconnected.png)

Choose **Restart** or **Reconnect** in the walkthrough toolbar. In the room, select **Offline** in the Connection menu, then **Connected**. The preview also offers a [direct offline example](room.html#offline).
