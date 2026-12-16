# Research: Office redesign and student card attendance

Each entry: decision, why, alternatives. Items marked **verify** are assumptions from reading the code that the first task of the milestone must confirm.

## R1 · Redesign is edits to existing pages, not new pages

- **Decision** Keep today's routes (`office/today`, `registers/outstanding`, `office/sessions`, `office/timetables`, `office/groups`, `inbox`, `office/calendar`, `sessions/{id}/register`). Re-template and re-style them. Add only `office/scan` and `sessions/{id}/scan`.
- **Why** FR-002 forbids dropping existing destinations. Existing tests, deep links and the service-worker register cache keep working.
- **Alternatives** A parallel `/v2` set of pages (double maintenance, fails FR-002); rewriting in a client framework (violates the stack).

## R2 · Navigation and return context

- **Decision** Reorder `nav::DEFS` into the screens.md rail (المكتب → التخطيط → التواصل والإدارة), keep the other authorised entries under their existing sections. Parent stays selected through `also` paths (already supported). Return context travels as a `ret` query parameter holding a path on the same school, validated against `/s/{slug}/` and capped in length. Scroll and filter state restore through the htmx history snapshot plus the existing `date-picker.js`/`ui.js` hooks.
- **Why** Needs no server session state and survives refresh and direct links (FR-007). A same-school path check prevents an open redirect.
- **Alternatives** Server-side "last list" session (stale across tabs); `history.back()` only (breaks on direct navigation). Checked (T002): `ui.js` restores no scroll position today; only dialog hash and tab scrolling. Scroll restore on return therefore relies on the browser's own history restoration for a normal back navigation, plus `ret` links that re-open the list with its query in the URL.

## R3 · Web camera scanning

- **Decision** `static/js/scan.js` (≈3 KB gzip) uses `getUserMedia` (rear camera preferred, camera picker when more than one) and `BarcodeDetector` for `qr_code`. Where missing, it loads `static/js/vendor/qr-decode.js` on demand. Choose a small permissively licensed decoder and record licence in `static/js/*.LICENSE` like htmx. Each frame is decoded in the page; only the card string is posted. Frames are never stored or uploaded (FR-017).
- **Why** `BarcodeDetector` covers Chrome and Android with zero bytes. Safari and Firefox need a decoder. Lazy loading keeps every other page under 30 KB.
- **Alternatives** WASM decoder from a Rust crate (larger, new build step); rely on native apps only (violates FR-014 web).
- **Budget** Add scanner-page entries to `tests/e2e/budget.spec.ts`: base scripts + `scan.js` ≤ 30 KB; decoder measured separately and loaded only after permission.


**As built (T003):** the fallback decoder is jsQR 1.4.0 (Apache-2.0), unmodified `dist/jsQR.js` from https://registry.npmjs.org/jsqr/-/jsqr-1.4.0.tgz (integrity `sha512-dxLob7q65Xg2DvstYkRpkYtmKm2sPJ9oFhrhmudT1dZvNFFTlroai3AWSpLey/w5vMcLBXRgOJsbXpdN9HzU/A==`, checked against the registry metadata). It is vendored as `static/js/vendor/qr-decode.js` (257 KB, 57.6 KB gzip) with a small `window.MBQrDecode` shim, licence in `static/js/vendor/qr-decode.LICENSE`. `scan.js` loads it only after the camera starts and only where `BarcodeDetector` is missing; no other page loads it and `package.json` is unchanged. It is not counted in the 30 KB page budget and has its own 60 KB gzip check in `tests/e2e/budget.spec.ts`.

## R4 · Web scan transport

- **Decision** Web page posts to `POST /s/{slug}/{role}/office/scan` (and `.../sessions/{id}/scan`) as an htmx request returning the result fragment, calling the same `db::check_in` functions as the JSON API. Cookie auth and CSRF are the existing web pattern.
- **Why** One implementation of the rules; the web already does not call `/api/v1` from pages (register island posts to web `register/sync`). Checked (T002): `register.js` posts same-origin with cookies and an `X-Mb-Register-Scope` header; there is no CSRF token, the app relies on the `Sec-Fetch-Site` check (access tests send `sec-fetch-site: same-origin`).

## R5 · Native cameras (deferred: native apps follow in a later spec; kept as input for it)

- **Android**: replace the Play services full-screen scanner with CameraX preview + bundled ML Kit barcode model on the entrance and session scanner screens. Rear camera first, camera switch if multiple, stop on `onPause`/permission loss. Check APK stays under 15 MB (bundled model adds roughly 2–3 MB, **verify**).
- **iPhone**: keep `AVCaptureMetadataOutput`, add framing overlay, result line, auto-resume, entrance mode. Lifecycle stop on `scenePhase` change.
- **Why** FR-017/021 need a result line below a live frame and automatic resume.

## R6 · Entrance resolution lives in one SQL function

- **Decision** `app.resolve_card_registers(student_id, now)` is a `SECURITY INVOKER`, RLS-bound function returning candidate registers for the pupil: effective `group_enrolments` on the school-local date → sessions of those groups that are `scheduled`/`changed` (includes one-off, substitute and additional sessions; cancelled and withdrawn excluded) → register identity (the register row, or the would-be register key `(group, date)` for daily scope, `(session)` for per-session) → apply `card_scan_open` window → exclude submitted → deduplicate by register identity → mark `already_marked` for eligible registers with an existing mark. Called once per scan. Not added to `APP_CALLABLE_FUNCTIONS` unless the app role calls it directly (it does, so grant `EXECUTE` to `manbitna_app` and add it to the allowlist test in the same change, per AGENTS.md). Revoke from `PUBLIC`. **As built (T029):** no SQL function was added. `db::check_in::entrance` runs one `RESOLVE` query over the existing `app.expected_registers(today, today+1)` plus the day's cancelled sessions, the `scan_id` replay check and the school switch, and `domain::attendance::check_in::resolve` decides. Nothing is added to `APP_CALLABLE_FUNCTIONS`. 
- **Why** Single round trip keeps CPU low (constitution). Doing window arithmetic in SQL duplicates `check_in::window`, so the function returns session start/end/due and mode and Rust applies `check_in::window` (same function as scoped scans). That keeps one definition of the window.
- **Alternatives** Multiple queries from Rust (more round trips); materialised "eligible today" table (stale on timetable change).

## R7 · Ambiguity and idempotency

- **Decision** Entrance scan request carries `scan_id` and the code. Response `outcome` is one of existing outcomes plus `no_session`, `choose`, `not_authorised`, `stale_choice`. `choose` writes **one** attempt row (outcome `choose`, no register) and no mark or alert. The operator's choice is a **new** request with a new `scan_id`, the same code and `session_id`. The server re-resolves, requires the chosen session to be in the current eligible set (else `stale_choice` with refreshed choices), then follows the scoped path. Dismissal sends nothing.
- **Why** Satisfies FR-020 "revalidate", "stale choice never redirected", and keeps `scan_id` replay protection (same id + different body = `scan_id_reused`, existing behaviour). A hash of the request already guards the second device case: both devices resolve to the same register, and the unique mark per `(register, student)` plus `ON CONFLICT` keep one acceptance and one outbox event.
- **Alternatives** Server-held pending choice (state to expire and clean).
- **`closed` vs `no_session`** If the pupil has no eligible register but has an authorised cancelled or submitted register today, return `closed` (spec decision table row 4). Otherwise return `no_session`.
- **Reception** `Role` has no reception role. A reception operator is a staff membership (for example finance officer) holding an active `card_scanning` grant.

## R8 · Authority

- **Decision** New enum value `card_scanning` on `permission`. `Permission::ALL` becomes six. Grant creation uses the existing `manage_roles` route with reason. Grants carry `ends_at` and revoke immediately. Entrance operator rules:
  - Director, administrator: all eligible registers, school scan switch applies.
  - Teacher of record or effective cover: only registers they currently teach, even in entrance mode.
  - Any other staff membership (reception, finance officer, teacher outside own groups): needs an active `card_scanning` grant; sees choices with group, teacher, time, room only. No roster, contact or finance data.
  - Students and guardians: never.
- **Why** FR-015/016, Principle III. The spec's proposed default ("eligibility limited to current assignments for teachers") is adopted as written. **Owner decision recorded** by the spec's Assumptions; revisit if the school wants teachers to scan the whole gate.
- Rights are checked on entry (page load), on each scan, on choice and on recent-list read. A grant that ends mid-session returns `not_authorised` and the client stops the camera.

## R9 · Required negative tests

Second-school card; second-school operator; entrance operator without grant; expired grant; revoked mid-session; teacher with expired cover; teacher scanning a card for another teacher's group; student or guardian scan; withdrawn enrolment; future transfer (not yet effective); two similar namesakes (matched only by card identity); cancelled session; submitted register; stale choice after closure; duplicate scans from two devices (concurrent); scan_id reuse with another body; offline replay rejected (no queue); entrance-only operator cannot open roster, corrections, contacts or finance routes. Add as module `entrance_scan` in `tests/access/tests/` plus `mod entrance_scan;` in `main.rs`.

## R10 · Overdue count and reminders

- **Decision** One function `schedule::overdue_registers(date, now)` returns distinct expected, unsubmitted registers strictly past `due_at` (respects per-session grace and daily cutoff, excludes cancelled and withdrawn). Home, Today and the late-registers page all call it, so counts agree by construction (FR-003). Reminder uses the existing `register/remind` route and delivery path; the review step is a confirm dialog listing the named recipient and the message. "Sent" state is derived from the existing reminder record. Checked (T002): there is no reminder table. A reminder is an `attendance_outbox` row of kind `register.reminder` whose payload carries `session_id`; "sent" is the latest such row for the session (`db::registers::outstanding` already reads it). Fixed definition (T008): overdue is `expected_registers.due_at < now` (strictly past), unsubmitted, shared by Home, Today and the late list through one SQL fragment in the `db` crate.
- **Why** One definition prevents Home/Today drift.

## R11 · Overlap picker

- **Decision** Weekly overview cell with more than one lesson shows a count; the pick opens a table directly below (fragment). Overlap detection uses interval intersection, not equal start time, so partial overlaps appear. The grid shows seven school-ordered days and only occupied intervals. Reuse `static/js/timetable-grid.js` only for the editor; the read view is server-rendered.

## R12 · Demo and mailbox

- **Decision** Add entrance-scan demo data to `tools/seed/src/demo/` in the same milestone as the grant (cards for Waha-fixture pupils with overlapping classes, a reception persona with a `card_scanning` grant, a second school). The arrival alert already goes to the demo mailbox (`crates/app/tests/demo_mailbox.rs`); no real sender is wired. Template coverage test (`tests/access/tests/demo_template.rs`) must pass.

## Open items for the owner (no blockers for M1–M3)

1. Confirm the web decoder library choice and licence before M4 (research R3).
2. Confirm Android APK size after ML Kit bundling is acceptable (R5).
3. Arabic copy for new strings (`انتهى المسح عند …`, `أيّ حصة يحضرها الطالب؟`, error texts) needs an Arabic-speaking review before done.
