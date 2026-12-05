# Web routes contract: 004 Teacher absence, cover and student attendance

Server-rendered pages served by the Rust Worker (Askama + htmx). This is the web counterpart of
[openapi.yaml](openapi.yaml): the URLs, what each page shows, who may open it, and how it maps to the
API and to the Android app. Everything in 001
[web-routes.md](../../001-school-workspace-access/contracts/web-routes.md) "Conventions (all pages)"
applies and is not repeated: `<html lang="ar" dir="rtl">`, context in the URL, forms that work without
JavaScript, `HX-Request` fragments, same-origin checks, the `__Host-mb_session` cookie, the CSP and the
Arabic error pages.

## Conventions specific to 004

- **Roles in the URL.** `{role}` is the caller's active role. Office pages exist under `director` and
  `administrator`; the cover pages also exist under `teacher` for the designated **cover coordinator**
  (the route checks the designation, research R10, and shows nothing else of the office). The coordinator is a teacher
  membership, and `/s/{slug}/teacher/absences…` stays the teacher's **own** reports, so the coordinator's absence list, detail,
  confirmation and on-behalf entry live at `/s/{slug}/teacher/cover/absences…` (the same handlers and templates as
  `/{role}/absences…`, with the cover-desk permission check), next to `/s/{slug}/teacher/cover`.
- **Pages are `Cache-Control: private, no-store`.** Only the service worker keeps a time-limited copy
  of register pages (research R5).
- **Components** are cited by their 009 number: attendance control #14, list row #22, status chip #24,
  count badge #25, data table #31 (desktop office lists), banner #33, toast #34, dialog #35, bottom sheet
  #36, empty state #37, skeleton #38, sync indicator #39.
- **Every record change** (decide, confirm, correct, release, withdraw, amend) asks for a reason through
  dialog #35 where the spec requires one; the confirm button stays disabled until 3 characters are typed.
- **Names** are shown exactly as stored; phone numbers appear only in the call sheet, inside `<bdi>`.
- **Mark wording** comes from `ui::mark_label(mark)`, which uses the school's label overrides.
- **Dates and times** follow the school's digit, month and calendar settings (001 R10).
- **Sessions** are 003's dated class meetings; nothing here refers to sign-in sessions (001 `auth_sessions`).
- **Problem answers** on the web render the same Arabic `title` as the API, in a banner (#33) or a field
  message (#40).

## Teacher and substitute

| Method & path | Purpose | API operation | Spec |
|---|---|---|---|
| `GET /s/{slug}/teacher/registers` | "سجلاتي": registers the teacher may take for today and the next two teaching days, each as a list row (#22) with a status chip (#24: لم يبدأ · قيد التسجيل · مُرسل), the cover badge for cover sessions, and the sync indicator (#39). Asks the service worker to cache today's and tomorrow's register pages | `listMyRegisters` | FR-012, FR-015, US3 |
| `GET /s/{slug}/teacher/sessions/{sessionId}/register` | The register: header with group, time, room; sync indicator under the header; one row per pupil with the attendance control (#14); "الباقون حاضرون"; submit button with the sync indicator beside it. After submission the rows and counts come from the school; corrections are separate actions inside the correction window | `getRegister` | FR-012–FR-016, FR-020 |
| `POST /s/{slug}/teacher/sessions/{sessionId}/register` | **No-JS submit**: the whole register in one form post (all marks plus `submit`). Re-renders the page with a toast (#34 "أُرسل السجل") or the Arabic problem (`roster_incomplete` lists the unmarked pupils) | `syncRegister` | FR-014, FR-016 |
| `POST /s/{slug}/teacher/sessions/{sessionId}/register/sync` | **Island endpoint**: accepts `SyncRequest`, adds a localized `receipt_text` to `SyncResult`, and returns structured problems, including 401 rather than a sign-in redirect. The sign-in cookie authenticates, the origin is checked, and `X-Mb-Register-Scope` must match the current account, school, and membership | `syncRegister` | FR-016, 015 FR-024/025 |
| `POST /s/{slug}/teacher/sessions/{sessionId}/register/mark-remaining` | No-JS fallback for "الباقون حاضرون": sets only unmarked pupils to present and re-renders with a toast whose undo form posts `…/register/clear` with the affected ids | `syncRegister` | FR-014 |
| `POST /s/{slug}/teacher/sessions/{sessionId}/register/clear` | Clears the named pupils back to unmarked (the undo) | `syncRegister` | FR-014 |
| `POST /s/{slug}/{role}/sessions/{sessionId}/register/corrections` | Correct marks (teacher of record inside the window; office at any time). A dialog (#35) names the pupil, shows the current mark and requires a new mark and reason. JSON `CorrectionRequest` posts require the same queue binding and return a result or structured problem. A form refusal reopens the pupil's correction; success returns to that pupil | `correctRegister` | FR-017, US3-3, US4-2, 015 FR-036 |
| `GET /s/{slug}/teacher/absences` | "غياباتي": the teacher's own reports with their status (مُبلَّغ · مؤكَّد · مسحوب) | `listAbsences` | FR-001 |
| `GET /s/{slug}/teacher/absences/new` · `POST …` | Report an absence: start, end, optional reason with the hint not to write health details. On success a toast and the absence detail | `reportAbsence` | FR-001, US1 |
| `GET /s/{slug}/teacher/absences/{absenceId}` | The absence and, once confirmed, its affected sessions with their cover state | `getAbsence` | FR-002 |
| `POST /s/{slug}/teacher/absences/{absenceId}` | Edit while `reported` | `updateAbsence` | FR-001 |
| `POST /s/{slug}/teacher/absences/{absenceId}/withdraw` | Withdraw with a reason (dialog #35) | `withdrawAbsence` | US1 |
| `GET /s/{slug}/teacher/` (home sections) | For the designated cover coordinator the home also shows 001's `cover_desk` section (count of sessions without a decision, linking to `/teacher/cover`). Fills 001's `registers_due` section ("السجلات المستحقة", the next registers due); a substitute's cover sessions appear in `registers_due` and in 003's `next_session` with the cover badge (no separate section id). Data from `listMyRegisters` | `listMyRegisters` | 001 FR-012 |

## Office (director and administrator; cover pages also for the cover coordinator)

| Method & path | Purpose | API operation | Spec |
|---|---|---|---|
| `GET /s/{slug}/{role}/absences` | Absences with filters (status, teacher, dates); data table (#31) on desktop, list rows on phones | `listAbsences` | FR-002 |
| `GET /s/{slug}/{role}/absences/new` · `POST …` | Enter an absence **on behalf of** a teacher: teacher picker, range, reason. If the range has started, the late-reason field is required (FR-011). The record says who entered it for whom | `reportAbsence` | FR-001, US1-2 |
| `GET /s/{slug}/{role}/absences/{absenceId}` | Absence detail: reporter, on-behalf flag, status, every affected session as a row with its state chip; "تأكيد الغياب" while `reported`. Sessions of an unconfirmed absence are listed as pending confirmation | `getAbsence` | FR-002, US1-1, US1-3 |
| `POST /s/{slug}/{role}/absences/{absenceId}/confirm` | Confirm. Response lists the affected sessions, all pending, each with a "قرار" action | `confirmAbsence` | FR-002 |
| `POST /s/{slug}/{role}/absences/{absenceId}` | Edit while `reported` | `updateAbsence` | FR-001 |
| `POST /s/{slug}/{role}/absences/{absenceId}/withdraw` | Withdraw with a reason | `withdrawAbsence` | FR-011 |
| `POST /s/{slug}/{role}/absences/{absenceId}/amend` | Change a confirmed absence (administrator, director): new range and a dated reason; creates the replacement | `amendAbsence` | FR-011 |
| `GET /s/{slug}/{role}/cover?date=` | **Cover desk**: every session needing a decision on the date (default today), grouped by state, undecided first; count badge (#25) per state. Undecided sessions stay listed until decided. Layout is a list on phones and a table on desktop | `getCoverDesk` | FR-005, US2-3 |
| `GET /s/{slug}/{role}/cover/sessions/{sessionId}` | htmx fragment, shown in a bottom sheet (#36): the session, then free teachers first, "آخرون" behind an override, blocked people greyed with the reason; external substitutes with an "دعوة" field when they have no account | `getCoverOptions` | FR-006, FR-007, US2-1 |
| `POST /s/{slug}/{role}/cover/sessions/{sessionId}` | Decide: assign, cancel, or "غير مغطّاة — تم القرار" with a note. **Removing a substitute is this same action**: choose "غير مغطّاة" or cancel, with a reason. The override reason, the change reason (dialog #35) and the "السماح بإرسال إعلانات لهذا الفوج" checkbox appear when relevant. On `cover_conflict` the sheet reloads showing the current decision and who made it | `decideCover` | FR-005–FR-011, US2 |
| `GET /s/{slug}/{role}/cover/sessions/{sessionId}/history` | Every decision on the session, newest first, with actor, time, reason | `getCoverHistory` | FR-011 |
| `GET /s/{slug}/{role}/registers/outstanding?from=&to=&group=&teacher=` | **Outstanding registers**: today by default, with the previous days one tap away; grouped by day then group, with the teacher and a status chip; overdue first. "تذكير" per row. A totals line (expected, submitted on time) over the chosen range gives the SC-001 rate | `listOutstandingRegisters` | FR-018, US4-1 |
| `POST /s/{slug}/{role}/sessions/{sessionId}/register/remind` | Remind the teacher of record (toast; at most one per register per clock hour, by the outbox `dedupe_key`; a second answers `rate_limited` with the time of the first) | `remindRegisterTeacher` | FR-018 |
| `GET /s/{slug}/{role}/registers/release` | Registers awaiting release (office review policy), each with the counts per mark and a "إتاحة للأسر" action; empty state when the policy is release on submission | `listAwaitingRelease` | FR-022, US5-1 |
| `POST /s/{slug}/{role}/sessions/{sessionId}/register/release` | Release one register | `releaseRegister` | FR-022 |
| `GET /s/{slug}/{role}/sessions/{sessionId}/register` | Office view of any register, read-only with "تصحيح" per pupil (dialog with reason) and the correction history | `getRegister`, `getRegisterHistory` | FR-017, US4-2 |
| `GET /s/{slug}/{role}/attendance/absent?date=&group=` | **Absent pupils**: pupils whose effective mark is غائب, متأخر or بعذر, with the group, the session and the follow-up status ("لم يُتَّصل" · "اتُّصل: لا رد"). Tapping a row opens the call sheet | `listAbsentPupils` | FR-024, US6 |
| `GET /s/{slug}/{role}/students/{studentId}/contact` | Call sheet (bottom sheet #36, the 002 call-sheet partial reused): guardians in priority order (002's `guardians_of`), each with **name and relationship above a call button**, the unverified badge, and past attempts. Two taps from the absent list: row, then call | `listContactAttempts` | FR-024, US6-1 |
| `POST /s/{slug}/{role}/students/{studentId}/contact-attempts` | Log the attempt for a guardian (`guardian_id`) with a current link to the student. The call link is `<a href="tel:…" data-attempt="/…/contact-attempts">`; `static/js/contact.js` (its own island, at most 0.5 KB gzip, not the register island) sends the log with `navigator.sendBeacon` on tap. Without JS, the "سجّل اتصالًا" form posts the guardian, outcome and note together. Requires `contact_visibility` | `startContactAttempt` | FR-024, US6 |
| `POST /s/{slug}/{role}/contact-attempts/{attemptId}/outcome` | Record the outcome once (reached · no answer · wrong number · left message) | `recordContactOutcome` | FR-024, US6-2 |
| `GET /s/{slug}/{role}/students/{studentId}/attendance?from=&to=` | A pupil's attendance, including unreleased registers and the corrections with actor, time and reason; the contact events appear beside it as a separate kind of event | `getStudentAttendance`, `listContactAttempts` | US4-2, US6-2 |
| `GET /s/{slug}/{role}/admin/attendance-settings` · `POST …` | Release policy, correction window (teaching days), cutoff and grace, excuse-conversion roles, mark labels, **cover coordinator** (with a reason when replaced). Shows the attendance mode with a link to the 001 settings (changes take effect the next school day) | `getAttendanceSettings`, `updateAttendanceSettings` | FR-004, FR-013, FR-017, FR-019, FR-022, FR-025 |
| `GET /s/{slug}/director/`, `GET /s/{slug}/administrator/` (home sections) | Fill 001's `uncovered_sessions` (director: "جلسات بلا قرار", count badge linking to the desk, with today's absences as items), `cover_desk` (administrator, same data) and `registers_due` ("سجلات ناقصة", links to outstanding). All three ids are already in 001's `HomeSection` enum; 004 fills them | `getAttendanceToday` | 001 FR-012, SC-003 |

## Families and students

| Method & path | Purpose | API operation | Spec |
|---|---|---|---|
| `GET /s/{slug}/guardian/child/{studentId}/attendance` | The "الحضور" tab of 001's child page: released marks of that child, one row per session (per day in daily mode), with a "عُدِّل" flag when corrected. 403 if the child is not linked now; nothing from an unreleased register | `getChildAttendance` | FR-022, US5 |
| `GET /s/{slug}/student/attendance` | The student's own released attendance | `getMyAttendance` | FR-022 |

Attendance notifications (FR-023) are inbox items and push, delivered by 005 from the
`attendance.visible` events; there is no 004 page for them.

## Static files and the service worker

| Path | Purpose |
|---|---|
| `/static/js/register.js` | The offline register island, at most 6 KB gzip, loaded only on register pages and "سجلاتي" |
| `/static/js/contact.js` | The call-tracking island, at most 0.5 KB gzip: on tap of a `tel:` link carrying `data-attempt` it sends `navigator.sendBeacon` to log the attempt. Loaded only on the call sheet and the absent-pupils list, never on register pages; counted in the 30 KB page budget |
| `/sw.js` | Service worker dispatcher for registers and web push. The register module (at most 3 KB gzip) caches shell assets and eligible teacher register pages, network first. HTML expires after 72 hours. Root scope lets it invalidate private HTML on same-host sign-in, sign-out and other session changes, and deliver Background Sync `register-flush` messages to open pages. |

The island's behaviour, states and flush triggers are in research R3 and R5; its page-level contract:

- **Enhancement only.** Without JavaScript the page still works as a normal form; with it, each tap is
  saved to IndexedDB first, then sent.
- **Indicator** (#39) distinguishes local edits and a local final-submit intent, sending,
  an acknowledged draft, a confirmed final register, and a refusal or unconfirmed receipt. The
  receipt time uses the school's clock and digits.
- **Conflicts** from `SyncResult.conflicts` adopt the school's draft marks without overwriting a newer
  local tap. A `register_submitted` problem puts the school's effective marks in the read-only view
  and offers differing local marks as proposals on their pupil rows. Save a correction only after a
  deliberate new mark and reason.
- **Offline isolation.** Private HTML is invalidated on session transitions. Pending edits are
  associated with the account, school, membership and register within that origin. Another account
  cannot restore or replay them; returning to the same authorized membership can. Expired sign-in
  pauses delivery. Discard targets only the current register's pending marks and requires
  confirmation. The upgrade retires the `registers-v1` private cache and updates the existing
  `/s/` worker without unregistering it. Legacy unowned operations are isolated rather than
  replayed or shown; see [015's rollout and recovery](../../015-school-usability/quickstart.md#web-register-upgrade-from-v1).

## Web ↔ API ↔ Android parity

Every row above has an API operation (third column). The Android screens are these 18 (screens and sheets; the home tiles are not counted):

| Android screen (`com.manbitna.app…`) | Web routes it matches | API operations |
|---|---|---|
| `attendance/MyRegistersScreen` | `/teacher/registers`, teacher home sections | `listMyRegisters` |
| `attendance/RegisterScreen` (+ `CorrectionSheet`, offline store, sync worker) | register page, corrections | `getRegister`, `syncRegister`, `correctRegister` |
| `absence/ReportAbsenceScreen`, `MyAbsencesScreen` | `/teacher/absences…` | `reportAbsence`, `listAbsences`, `getAbsence`, `updateAbsence`, `withdrawAbsence` |
| `absence/AbsencesScreen`, `AbsenceDetailScreen` | `/{role}/absences…` | `listAbsences`, `getAbsence`, `confirmAbsence`, `amendAbsence`, `withdrawAbsence`, `reportAbsence` |
| `cover/CoverDeskScreen`, `CoverOptionsSheet`, `CoverHistoryScreen` | `/{role}/cover…` | `getCoverDesk`, `getCoverOptions`, `decideCover`, `getCoverHistory` |
| `followup/OutstandingRegistersScreen` | `/{role}/registers/outstanding` | `listOutstandingRegisters`, `remindRegisterTeacher` |
| `followup/ReleaseQueueScreen` | `/{role}/registers/release` | `listAwaitingRelease`, `releaseRegister` |
| `followup/AbsentPupilsScreen`, `CallSheet` (reuses 002's `ui/MbCallSheet`) | `/{role}/attendance/absent`, call sheet | `listAbsentPupils`, `listContactAttempts`, `startContactAttempt`, `recordContactOutcome` |
| `followup/PupilAttendanceScreen` | `/{role}/students/{id}/attendance` | `getStudentAttendance`, `getRegisterHistory` |
| `family/ChildAttendanceScreen`, `family/MyAttendanceScreen` | guardian and student pages | `getChildAttendance`, `getMyAttendance` |
| `admin/attendance/AttendanceSettingsScreen` | `/{role}/admin/attendance-settings` | `getAttendanceSettings`, `updateAttendanceSettings` |
| Home tiles (001 `home/`) | director and administrator home sections | `getAttendanceToday` |

No function is web-only. The only web-only code is the service worker and the island, which are the
web's counterpart of Room and WorkManager.

## htmx fragments

| Fragment | Trigger | Returns |
|---|---|---|
| `GET /s/{slug}/{role}/cover/sessions/{sessionId}` | Tapping "قرار" on a desk row | The options sheet body (free, override, blocked) |
| `POST /s/{slug}/{role}/cover/sessions/{sessionId}` | Confirming a decision | The updated desk row, with `HX-Trigger: toast`; on `cover_conflict` the current decision instead |
| `POST /s/{slug}/{role}/absences/{absenceId}/confirm` | "تأكيد الغياب" | The affected-sessions list |
| `GET /s/{slug}/{role}/attendance/absent?date=` | Changing the date or group | Table body rows |
| `GET /s/{slug}/{role}/students/{studentId}/contact` | Tapping an absent row | The call sheet |
| `POST /s/{slug}/{role}/sessions/{sessionId}/register/remind` | "تذكير" | The row with the reminder time, plus a toast |
