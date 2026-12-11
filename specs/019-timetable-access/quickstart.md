# Quickstart: validating 019

How to show that every timetable is reachable and correctly guarded. Routes and API are in
[contracts/timetable-views.md](contracts/timetable-views.md).

## Prerequisites

- 018 merged; this branch on top of it.
- Local demo running (`docker compose up`, see `specs/010-demo-school/`), seeded with the open
  regular draft added by this feature.

## Automated checks

```bash
cargo test -p domain policy
```

```bash
cargo test -p db timetable::reads
```

```bash
cargo test -p access-tests --test access -- timetable_subjects::
```

```bash
npx playwright test tests/e2e/timetable/subject-weeks.spec.ts
```

```bash
cargo run -p tokens -- parity
```

Android: `./gradlew :app:testDebugUnitTest :app:connectedDebugAndroidTest`. iPhone: the Demo and
Fixtures test plans in `ios/`.

Expected: all pass; the access matrix covers each role × subject kind × own school and second
school, plus unknown ids answering exactly like refused ones.

## Walkthrough (demo, desktop then a 390 px phone)

1. **Director, group** (US1): Groups → a full-time group → "الجدول". The week shows only that
   group, with teacher and room on each session. Select the teacher's name: the teacher's week
   opens on the same week. Select a room: the room page shows every group using it.
2. **Director, cover**: Teachers → the external substitute → "الجدول", previous week. The covered
   session shows, marked as cover.
3. **Director, student in two groups**: Students → a pupil in a full-time group and the Qur'an
   circle → "الجدول". Both groups' sessions show; any overlap is marked.
4. **Director, draft** (US2): on the same group, switch to the exam-week draft. The page opens on
   the draft's first week; the moved session sits on its new day; the header names the draft and
   its planned start. Switch back to "in force".
5. **Teacher** (US3): "جدولي" → a session's group → the group's week, all its sessions; registers
   link only from the teacher's own sessions. From the roster, open a pupil's week. Change the
   address to a pupil of another group: not found.
6. **Guardian** (US4): "جدول الأبناء" opens the first child; switch to the second child in one tap;
   the week stays the same.
7. **Student**: own week from the navigation; no draft anywhere.
8. Repeat 1, 5 and 6 on Android and iPhone demo builds.

## Negative checks (manual spot check of the automated matrix)

- Teacher whose assignment to a group ends today: the group and its pupils are not found.
- Substitute who covered a session last week: no access to that group or its pupils.
- Guardian whose link ended today: the child is gone from the switcher; the old address is not
  found.
- Director of the second fixture school: every subject id of the first school is not found.
