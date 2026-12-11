# Research: QR self check-in for attendance

**Feature**: [spec.md](spec.md) | **Plan**: [plan.md](plan.md) | **Date**: 2026-12-10

Each section gives the decision, why, and what else was considered. Facts about the code were read
on `main` at 44bcba36.

## R1. What the code says and how it is checked

**Decision**: a code is a short text in the QR, checked by the server with an HMAC. Two kinds:

| Kind | Text in the QR | Key |
|---|---|---|
| Phone (changes) | `MB1.T.<session>.<teacher>.<step>.<mac>` | `K_phone = HMAC(CHECK_IN_SECRET, "phone" ‖ school ‖ session ‖ teacher_membership)` |
| Printed (fixed) | `MB1.P.<session>.<mac>` | `K_print = HMAC(CHECK_IN_SECRET, "print" ‖ school ‖ session)` |

- `<session>` and `<teacher>` are UUIDs in base64url (22 characters each). `<step>` is
  `floor(unix_seconds / 10)`. `<mac>` is the first 10 bytes of `HMAC(K, kind ‖ session ‖ step)`
  (printed: no step), base64url. A phone code is about 80 characters, which fits a version-5 QR
  at error-correction level M and scans from a few steps away.
- The school is not in the text: the server takes it from the student's signed-in membership and
  rejects a code whose session is not in that school (row-level security finds no session). A code
  from another school therefore fails as "not found", with nothing revealed (spec, Access).
- The teacher's phone receives only `K_phone` for the registers it may hold (the register read,
  R7), never `CHECK_IN_SECRET`. It computes codes offline. The printed key never leaves the server.
- `CHECK_IN_SECRET` is a new Worker secret, separate from `OTP_PEPPER`, made by OpenTofu
  (`random_password` in `infra/modules/cloudflare`, output, pushed by the deploy step) like the
  pepper. The devserver and tests use a fixed fictional value.
- The server side reuses `code::hmac_sha256` (`crates/app/src/code.rs`). No new crate for HMAC.

**Rationale**: this is the TOTP idea (RFC 6238) without the six-digit truncation: unforgeable
without the key, checkable later from the text alone, and needing no connection on the phone that
shows it. Putting the teacher's membership in the key gives the substitute edge case for free: the
server checks that this membership was the teacher of record at the code's time (R3).

**Alternatives considered**:
- **A random token stored per register**: needs the register row before the code is shown and a
  round trip to rotate it; fails offline.
- **Signing with an asymmetric key** so students' phones could check codes: nothing needs a
  student-side check, and the QR would be larger.
- **Six-digit TOTP codes typed by hand**: possible later as a fallback; not asked for.

## R2. Forwarded photos and offline scans together

**Decision**: the student's app stamps every scan with its own time (corrected by the offset to
server time it learnt at its last successful request, R7). The server accepts a phone code only if:

1. the code's step is within the session's check-in window (R4);
2. `|step_time − scanned_at| ≤ 60 s`;
3. `scanned_at ≤ received_at + 60 s` (no scans from the future);
4. the scan reaches the server before the end of the school day of the session (offline grace,
   spec FR-010).

A printed code skips 2. Its check is the window (1), the grace (4) and the roster.

**Rationale**: a photo forwarded and scanned later in the app is stamped with the later time, so (2)
refuses it, whether or not either phone is online. An honest offline scan keeps its true time and
passes. Getting past (2) takes setting the phone's clock back on purpose. The scan log (R6) and the
teacher's review cover that, as the spec accepts. The 60-second tolerance covers screen-to-scan
delay and leftover clock error.

**Alternatives considered**:
- **Freshness judged at the server's receive time**: refuses every honest offline scan.
- **Location or Bluetooth proximity**: out of scope in the spec.

## R3. Who may show a code, and the substitute case

**Decision**: the register read gives `K_phone` only to the teacher of record (regular or a
current cover assignment, 004 R7), the same check that opens the roster. At scan time the server
checks that `<teacher>` was the teacher of record for that session **at the code's step time**.
So a substitute's codes stop working for anything they display after their assignment ends, and an
honest offline scan made while they were in charge still counts.

**Alternatives considered**: a per-session key shared by all teachers of record is simpler, but an
expired substitute's phone could keep making valid codes offline, against the spec's edge case.

## R4. Registers that do not exist yet, daily mode, the window

**Decision**:
- A code names a **session**, not a register, because a register row only exists once someone
  opens it (004: `registers` has `created_by`). An accepted scan creates the register in progress
  if needed, through the same insert the sync uses. `app.registers_guard` already allows any
  membership to create it as long as it follows its session. `created_by` is the student's
  membership.
- In daily mode the code names the **day's anchor session**: the group's first session of the day,
  as `app.expected_registers` picks it (`row_number() … ORDER BY start_time, id`). The print page
  lists one code per group per day in daily mode, and one per session in per-session mode.
- The window opens `check_in_lead_minutes` (new setting, default 15) before the session start, and
  closes at the earlier of the session end and the register's submission (spec FR-007). A cancelled
  session has no window.

## R5. Scans never beat the teacher

The 004 last-write rule (R3 of 004: effective time `min(marked_at, received_at)`) would let a scan
that reaches the server first beat an earlier offline mark by the teacher. Two rules fix that:

**Decision**:
- `attendance_marks` gets `source mark_source NOT NULL DEFAULT 'teacher'`
  (`'teacher' | 'check_in_phone' | 'check_in_print'`).
- **A scan only fills a pupil with no mark**: it inserts a row, or fills a row whose `mark IS NULL`
  and whose last writer was a scan. If the teacher has touched the pupil (any `source = 'teacher'`
  row, even one cleared back to NULL), the scan writes nothing and answers `already_taken`. A
  teacher clearing a mark is a decision; a scan does not undo it.
- **A teacher op always beats a self-recorded mark**, whatever the times. In the sync apply
  (`crates/db/src/registers.rs`), when the stored row has `source <> 'teacher'`, the op is applied
  without the time comparison and the row becomes `source = 'teacher'`. Between two teacher ops the
  004 rule is unchanged.
- Self-recorded marks stay drafts: the register is submitted only by the teacher's submit (004
  FR-015). An unsubmitted register never counts as an absence (004 FR-021).
- History: the check-in log (R6) keeps the scan. A teacher change to a self-recorded mark before
  submission is a normal draft write (004 keeps drafts as last-write, not history). That meets the
  spec's history requirement (FR-013) only if the overwritten scan is kept somewhere. The scan's log
  row is that record, and the register history read (`…/register/history`) adds the accepted scans
  of the register.

## R6. The check-in log

**Decision**: a new append-only table `check_in_attempts` with one row per scan request, accepted or
refused: student, membership, session, register (if any), code kind, code step, `scanned_at`
(device), `received_at`, outcome, and the client's `scan_id` (idempotency).
- Outcomes: `accepted`, `already_recorded`, `already_taken`, `not_on_roster`, `expired`,
  `invalid`, `not_in_charge` (the teacher was not in charge at the step), `closed` (session
  cancelled or register submitted), `disabled` (school turned check-in off).
- `UNIQUE (school_id, scan_id)`: a retried request returns the stored outcome and writes nothing.
- Read by administrators and directors (an office page section "check-ins" on a register's
  history, web and apps through the existing history read).
- **Personal data**: who scanned what and when. It is needed to review misuse (spec FR-008).
  Retention: 120 days, then purged by a new entry in the cron dispatch table (004 R19), the same
  way `purge_register_syncs` works. An accepted scan's effect lives on in the mark (`source`).
- A scan from another school's code is not logged in that other school (no row there; R1).

## R7. What the phones get, and clocks

**Decision**:
- The register read (`GET …/sessions/{sessionId}/register`) gains a `check_in` object for the
  teacher of record when the school has check-in on: `phone_key` (base64), `teacher_membership_id`,
  `window_opens_at`, `window_closes_at`, `server_time`. The Android Room store and the iPhone
  offline store keep it with the register they already download for offline use (004 R4, 017).
- Each app keeps a server-time offset from the `Date` header of its last successful request and
  uses it for code steps (teacher) and scan stamps (student).
- While the code is shown and the phone is online, the teacher's app re-reads the register every
  10 seconds to update the count of checked-in pupils (spec FR-003). Offline, the count shows the
  last known value with the 004 sync indicator.

## R8. The scan request

**Decision**: `POST /api/v1/m/{membershipId}/check-ins` with `{scan_id, code, scanned_at}`, by a
student membership only. It returns `{outcome, session: {group_label, starts_at}}` for accepted and
`already_recorded`, and the outcome alone otherwise. One request does: the session read with the
teacher-of-record check, the roster check (current enrolment at the session date), at most one
register insert, at most one mark insert or update, one log insert, at most one outbox insert, then
one queue send after commit. That is about 6 queries and 1 subrequest for the queue, within the
10 ms and 50-subrequest budget. A budget test measures it next to `attendance_budget.rs`.

Offline: the student app queues scans (same sealed, replayable idea as 004 R3, one scan per
request) and sends them on reconnect. A queued scan past the grace time is dropped with a message
telling the student to see the teacher.

## R9. Guardian notifications

**Decision**:
- A new outbox kind `attendance.arrived` is written in the same transaction as an accepted scan,
  when the school's `arrival_notifications` setting is on. Its payload is `{register_id,
  student_id}` (ids only, like every 004 event). The dedupe key is
  `attendance.arrived:<register_id>:<student_id>`, so a replay never notifies twice.
- Delivery uses the attendance projector of 005 (T053, T054), with the existing `'attendance'`
  intent kind. `dispatch_scope.sql` already keeps only guardians whose current, verified link has
  `receives_attendance`. The projector maps `attendance.arrived` to a localised "arrived" text.
  Arrival does **not** wait for release (spec FR-014).
- With `arrival_notifications` off, no event is written. The arrival is visible to families only
  when the register is released, as any present mark is.
- **Prerequisite, not built yet**: the 005 attendance projector does not exist. The Worker keeps
  004 events in the queue "until the attendance projector is installed"
  (`crates/worker/src/events.rs`), and the devserver only acknowledges them. Today no guardian gets
  any attendance notification, absences included. US4 cannot pass until 005 T053 and T054 are
  done. US1 to US3 and US5 do not depend on them.

## R10. Settings

**Decision**: three columns on `attendance_settings` (one row per school, 004):
`self_check_in boolean NOT NULL DEFAULT true`, `arrival_notifications boolean NOT NULL DEFAULT
true`, `check_in_lead_minutes smallint NOT NULL DEFAULT 15 CHECK (0..60)`. They are edited on the
existing attendance settings page and API (director, administrator) and audited as
`attendance_settings.updated`. Self check-in still only reaches students with their own account
(001 FR-016).

## R11. QR libraries

**Decision**:
- **iPhone**: Core Image `CIFilter.qrCodeGenerator()` to draw, AVFoundation
  `AVCaptureMetadataOutput` to scan. No new dependency. A new Arabic `NSCameraUsageDescription`
  (from the shared strings); `PrivacyInfo.xcprivacy` needs no new API category for the camera.
- **Android, drawing**: `com.google.zxing:core` (pure Java, about 500 KB, no Android permission).
  Android has no built-in QR encoder.
- **Android, scanning**: Google code scanner (`play-services-code-scanner`). Google Play services
  shows the camera UI, so the app needs **no CAMERA permission**. Phones without Play services see
  "scan not available, ask your teacher".
- **Web print page**: the `qrcode` crate (pure Rust, no default features, SVG output). A day's page
  in a pilot school has at most ~40 codes; the budget test checks the print page within 10 ms.

**Alternatives considered**: CameraX with ML Kit on Android (needs the camera permission and more
code); drawing QR codes in the browser with a JS library (adds JS to a page that has none, and the
codes would appear only after the script runs).

## R12. Printing

**Decision**: an office page `…/office/check-in-codes` (director, administrator) with a date (or a
week) and an optional group, on the 018 print flow (`directory_print.rs` pattern: A4, labelled
cards, one print record per request in the audit log with requester and filter). Each card: group,
room, day, time, the QR and a short line telling students to scan it in the app. No pupil names.
The web is otherwise unchanged; scanning stays in the apps.

## R13. Demo

**Decision**: the demo template (`tools/seed/src/demo/attendance.rs`) gets today's session for one
group with check-in on, three demo students with accounts, two of them already checked in
(`source = 'check_in_phone'`), one guardian flagged, and two log rows (one accepted, one
`expired`). Once the 005 projector exists, demo arrival notices go to the visitor's demo mailbox
through the demo transport, as every 005 delivery does (005 FR-027). The template coverage test
(`tests/access/tests/demo_template.rs`) fails until the new table has demo rows.
