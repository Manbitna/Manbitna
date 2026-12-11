# Implementation Plan: QR self check-in for attendance

**Branch**: `020-qr-self-check-in` | **Date**: 2026-12-10 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/020-qr-self-check-in/spec.md`

## Summary

A teacher's phone shows a QR code that changes every 10 seconds. The code is an HMAC over the
session, the teacher's membership and the time step, under a key the phone received with its
offline register. Students with accounts scan it in the app. The server checks the code, the
roster and the time, writes a self-recorded "present" mark that never beats a teacher's mark, logs
the attempt, and writes an `attendance.arrived` event for flagged guardians. The office prints
fixed per-session codes from the web. One migration (`0064`), one new endpoint, three widened
reads, Android and iPhone screens together. The guardian notification needs 005's attendance
projector, which is not built yet. Details and alternatives are in [research.md](research.md).

## Technical Context

**Language/Version**: Rust (stable, edition 2024) on Cloudflare Workers; Kotlin with Jetpack
Compose; Swift with SwiftUI.

**Primary Dependencies**: Existing ones (axum, tokio-postgres, Askama + htmx, Fluent, `sha2` and
`code::hmac_sha256`, Room, the `:api` and `ManbitnaAPI` clients). New, each justified in R11:
`qrcode` (Rust, print page SVG), `com.google.zxing:core` (Android drawing),
`play-services-code-scanner` (Android scanning, no camera permission). iPhone uses Core Image and
AVFoundation.

**Storage**: Postgres on Neon. Migration `0064_self_check_in.sql`: three columns on
`attendance_settings`, `source` on `attendance_marks`, `attendance.arrived` in `outbox_kind`, new
table `check_in_attempts` with its purge function. See [data-model.md](data-model.md).

**Testing**: `cargo test` (domain code checks with fixed vectors, db apply rules, `tests/access`
matrix and budget), Android unit tests and `connectedDebugAndroidTest`, XCTest and XCUITest,
Playwright for the print page, `cargo run -p tokens -- parity`.

**Target Platform**: Android and iPhone for showing and scanning; web for the office print page and
the settings.

**Project Type**: Web service with server-rendered pages and a JSON API, plus two native apps.

**Performance Goals**: A scan request uses at most 6 queries and 1 queue send (R8). The print page
renders a week's codes for one group, or a day's for the school (~40), within 10 ms CPU. The
register read adds one HMAC. All checked by the budget test.

**Constraints**: One school per request; access re-checked at the scan; scans and codes work
offline; no secret in the repo (`CHECK_IN_SECRET` through OpenTofu); Arabic first, RTL; no
hard-coded strings; Android and iPhone in the same change.

**Scale/Scope**: Pilot school, ~100 students, ~15 groups; at most ~30 scans per session within a
few minutes.

## Constitution Check

*Gate before Phase 0, re-checked after Phase 1: passes, no exceptions.*

- **I. Arabic first**: new strings (show code, check in, eight refusal messages, notification
  text, print card, settings) go into the shared strings for ar, fr, en; camera prompt in Arabic.
  Arabic review of the notification and refusal texts is a task (constitution I requires it for
  notifications and errors).
- **II. One tenant**: the school comes from the scanning membership's request context; a code of
  another school resolves to no session and answers `invalid`. `tests/access` covers a student of
  school B scanning school A's phone and printed codes, and the print page across schools.
- **III. Verified relationships**: phone keys only for the teacher of record, re-checked at the
  code's time (R3); scans only for a student on the roster at the session date; arrival
  notifications resolved at delivery from current, verified, flagged guardian links. Negative tests:
  expired substitute's code, student of another group, guardian link ended, unflagged guardian,
  student without an account, teacher role trying the scan endpoint.
- **IV. History**: scans are logged append-only; a scan never overwrites a teacher's mark; a
  teacher's change to a scanned mark keeps the scan in the log, shown in the register history.
- **V. Money**: not touched.
- **VI. Per-school configuration**: self check-in, arrival notifications and the lead time are
  school settings with defaults; attendance mode (daily or per session) is respected.
- **VII. Phone first**: teacher and student flows are phone-only; a check-in is one tap and a scan.
- **VIII. Simplicity**: reuses the register read, the offline stores, the outbox, the 005 delivery
  path and the 018 print layout. Three new dependencies are each the smallest option on their
  platform (R11). No new service or layer.
- **Data protection**: the check-in log is new personal data, justified by misuse review (FR-008),
  kept 120 days (R6). The printed card shows no pupil data. The notification is discreet (005).
- **Repo rules (AGENTS.md)**: demo data in `tools/seed/src/demo/attendance.rs` (R13); arrival
  notifications reach the demo mailbox through 005's demo transport; Android and iPhone screens
  together with the parity check; no new app-callable SQL function, so `APP_CALLABLE_FUNCTIONS` is
  unchanged (if one is added, the allowlist test changes in the same commit).
- **Free tier**: one request per scan, within 10 ms and 50 subrequests (R8).

## Project Structure

### Documentation (this feature)

```text
specs/020-qr-self-check-in/
├── spec.md
├── plan.md                 # this file
├── research.md             # R1 to R13
├── data-model.md
├── quickstart.md
├── contracts/self-check-in.md
├── checklists/requirements.md
└── tasks.md                # /speckit-tasks
```

### Source Code (repository root)

```text
migrations/0064_self_check_in.sql                     # settings columns, mark source, outbox kind, check_in_attempts, purge
crates/domain/src/attendance/check_in.rs              # NEW: code format, parse, MAC, window and freshness rules (pure, tested with vectors)
crates/domain/src/events.rs                           # attendance.arrived kind and dedupe key
crates/db/src/registers.rs                            # teacher-beats-scan apply rule; source on reads; check-ins in history
crates/db/src/check_in.rs                             # NEW: scan transaction (session, roster, register, mark, log, outbox); purge
crates/db/src/attendance_settings.rs                  # three new fields
crates/app/src/check_in.rs                            # NEW: key derivation from CHECK_IN_SECRET; code card rendering (qrcode SVG)
crates/app/src/api/check_in.rs                        # NEW: POST …/check-ins
crates/app/src/api/registers.rs                       # check_in object on the register read
crates/app/src/api/attendance.rs                      # settings fields
crates/app/src/web/office/attendance/check_in_codes.rs   # NEW: print page on the 018 print flow
crates/app/src/web/office/attendance/settings.rs      # three settings on the web
crates/app/templates/office/check_in_codes.html       # NEW
crates/app/src/services.rs, crates/worker/src/runtime.rs, crates/devserver/src/main.rs   # CHECK_IN_SECRET
crates/app/src/jobs.rs                                # purge_check_in_attempts in the cron dispatch
infra/modules/cloudflare/{main,outputs}.tf, infra/envs/*/outputs.tf, .github/workflows/deploy.yml   # secret
locales/{ar,fr,en}.ftl and the shared mobile strings  # new keys
specs/004-attendance-and-cover/contracts/openapi.yaml # contract (source of truth)
ios/ManbitnaAPI/Sources/Attendance004/openapi.yaml    # copy, regenerated client
android/app/src/main/java/com/manbitna/app/api/AttendanceApi.kt     # models and call
android/app/src/main/java/com/manbitna/app/attendance/              # ShowCodeScreen, code generator, count polling
android/app/src/main/java/com/manbitna/app/attendance/local/        # store check_in with the register (Room migration)
android/app/src/main/java/com/manbitna/app/checkin/                  # NEW: student CheckInScreen, scan queue (WorkManager)
android/app/src/main/java/com/manbitna/app/home/                     # student home "check in" action
ios/Manbitna/Pages/Register/                                         # ShowCodeView, code generator, count polling, offline store field
ios/Manbitna/Pages/CheckIn/                                          # NEW: student CheckInView, scanner, scan queue
ios/Manbitna/Home/RoleHomeView.swift                                 # student home action
ios/Manbitna/Info.plist                                              # NSCameraUsageDescription
tools/seed/src/demo/attendance.rs                                    # R13
tests/access/tests/check_in.rs                                       # NEW: role × school × outcome matrix
tests/access/tests/attendance_budget.rs                              # scan and print page budget
tests/e2e/attendance-check-in-codes.spec.ts                          # NEW: print page
```

**Structure Decision**: existing layout. The code rules live in `domain` as pure functions with
fixed test vectors, and the Android and iPhone generators are tested against the same vectors, so
the three implementations agree.

## Delivery slices

1. **Foundation**: migration, domain code rules and vectors, secret, settings. No visible change.
2. **Teacher shows the code** (US1): register read `check_in`, Android and iPhone show-code
   screens, offline store.
3. **Student scans** (US2): scan endpoint and transaction, log, Android and iPhone scan screens and
   queue, student home action.
4. **Teacher keeps control** (US3): apply rule, `source` in the register screens, history.
5. **Office prints** (US5): print page, audit, e2e.
6. **Guardians told** (US4): `attendance.arrived` event (in slice 3's transaction) and its
   projection. **Blocked by 005 T053 and T054.**
7. **Polish**: demo data, budget, Arabic review, parity, quickstart run.

Slices 1 to 5 and the event write of slice 6 ship without 005. The feature is done when slice 6
passes, which needs 005's projector.

## Risks

- **005 attendance projector not built** (R9): today no guardian gets any attendance
  notification. US4 and its demo-mailbox check wait for it. Decide whether this change builds 005
  T053 and T054 or waits for them.
- **Apply-rule change in `registers.rs`** touches the 004 sync, the most tested path of the app;
  its existing tests must stay green and get the new teacher-beats-scan cases.
- **Clocks**: a phone with a badly wrong clock and no recent server contact shows codes that the
  server refuses (`expired`). The app shows "check your phone's time" when its offset is unknown and
  the clock differs from the last server time by more than a minute.
- **Phones without Google Play services** cannot scan on Android (R11). The pilot assumes Play
  services; the student is told to ask the teacher.
- **Room migration** for the new register field on Android; the iPhone store gets the same field.

## Complexity Tracking

No constitution exceptions. Three new dependencies are justified in research R11.
