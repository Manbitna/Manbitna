# Contract deltas

- **Register (FR-001, FR-024, FR-025, FR-036):** Same-origin web sync and JSON correction requests use
  the existing batch format and cookie/CSRF checks on the apex and the school host. Errors return
  `application/problem+json`, including 401 without a redirect. The island must bind its queued
  request to the account/school/membership rendered on the page with `X-Mb-Register-Scope`. A request
  from an old tab without that binding is refused; ordinary HTML forms are unchanged. A sync
  receipt adds localized `receipt_text` for draft or final; correction rejections may add a
  localized `title`. The form-only path still returns HTML.
  Keep pending edits separately from the sealed request. Loss of a usable reply replays the
  same body and batch ID; edits after a definite rejection use a new batch ID. An incomplete
  final submission stays atomic, names the missing pupils, and waits for an edit or another
  explicit submit before it can be sent again. If another device submitted first, show the
  school's read-only counts and present differing device marks as proposals; never send them
  on the teacher's behalf as corrections. For a correction, name the pupil and current mark,
  require a deliberate replacement and a reason, and show the outcome with that pupil.
  See 004 research R3/R5 for offline retention and recovery.
- **Android:** cached eligibility never acts as a new grant. Keep only the active user’s authorized
  offline school/role data; explicit sign-out ends access. Foreground/background sync uses the
  same account, membership and session identity as the draft. Ordinary session expiry permits safe
  reauthentication; never send an old account’s batch as a different user.
- **Notice:** explicit acknowledgement may record a missing opening in the same transaction for
  that notice version; opening on its own does not acknowledge. A preload/preview never records
  an opening. A true display must still recheck access. Preserve one receipt per kind/version/recipient.
- **Calls and archive:** a dial and its later outcome refer to one logical attempt; no automatic
  “reached” outcome. Archive reason is mandatory for web and Android; record it in the school’s
  audit trail. Use the existing school contact only when already permitted, never a guardian’s number.
- **Layout:** the 013 FR-007 phone rule remains; within narrow timetable containers use a day
  switcher or FR-006 count-and-select fallback rather than clipping individual lessons. At desktop
  widths retain the full week. Grouped lists are not timetables on Android.
- **Finance:** an unavailable module is not a balance of zero. Demo copy changes no permissions.
- **Android family contact:** `GET /api/v1/m/{membershipId}/context` may return
  `school.contact_phone` for that school; older responses, absent and null values all mean
  no dial action. This is the school's published office contact, not guardian/staff contact data.
