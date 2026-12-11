# Quickstart: validate QR self check-in

Uses the fictional fixture schools and the demo school. See [data-model.md](data-model.md) and
[contracts/self-check-in.md](contracts/self-check-in.md) for the details checked here.

## Prerequisites

- Local stack: `docker compose up` (010), with migration `0064` applied.
- Android emulator with Google Play services, and the iPhone simulator (017). The code scanner
  needs a camera image: on the emulator use the virtual scene camera with the code on screen; on
  the simulator use the test hook that injects a scanned text (UI tests).
- For US4 only: the 005 attendance projector (005 T053, T054) built.

## Automated checks

```bash
cargo test -p domain check_in
cargo test -p db check_in
cargo test -p access-tests --test access -- check_in::
cargo test -p access-tests --test access -- attendance_budget::
cargo run -p tokens -- parity
```

Android and iPhone: unit tests for the code generator (same vectors as the Rust tests) and the scan
queue; UI journeys for "teacher shows code" and "student checks in".

## Manual walk-through (demo school)

1. **Show the code (US1)**: as the demo teacher, open today's register for the check-in group on
   Android, tap "show check-in code". The code changes every 10 seconds and the count shows 2.
   Repeat on iPhone.
2. **Scan (US2)**: as the third demo student, tap "check in" and scan. The confirmation names the
   group and time; the teacher's count shows 3 within 10 seconds; the mark shows "present
   (scanned)".
3. **Refusals**: scan again (already recorded); scan as a student of another group (not on the
   roster); scan a screenshot taken 2 minutes earlier (expired).
4. **Offline**: put both phones in airplane mode; show and scan; reconnect the student phone, then
   the teacher phone. The mark arrives and the count updates.
5. **Teacher control (US3)**: change a scanned pupil to "late", mark the rest, submit. History
   shows the scan and the change.
6. **Print (US5)**: on the web as an administrator, open the check-in codes page for today, print.
   Scan a printed card during its window (accepted) and one of tomorrow's (expired).
7. **Arrival (US4, needs 005 T054)**: after step 2, the flagged demo guardian's notice is in the
   demo mailbox; the unflagged guardian has nothing.
8. **Settings**: turn self check-in off; the code is no longer offered and a scan answers
   "disabled". Turn arrival notifications off; a new scan sends nothing.
