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
  An offline web roster must have a server-approved expiry within its correction window and
  any scheduled membership end, capped at 72 hours. Registers marked as cover or readable
  only because a former substitute submitted them stay online-only. An index listing live
  cover is also online-only. Expiry removes HTML, not the queue.
  See 004 research R3/R5 for offline retention and recovery.
- **Android:** cached eligibility never acts as a new grant. Keep only the active user’s authorized
  offline school/role data; explicit sign-out ends access. Foreground/background sync uses the
  same account, membership and session identity as the draft. Ordinary session expiry permits safe
  reauthentication; never send an old account’s batch as a different user.
  `/api/v1/me` returns the authenticated person's stable `account_id`. An email change does not
  change the owner of their drafts. Against an older server without this ID, bind local work to
  that verified session only; a matching email address is never proof of ownership.
  Each stored tap travels as a draft under its original op id: shortly after the tap while the
  app is open, otherwise by a background job that survives closing the app and is found again at
  sign-in and on return to the foreground. A submission seals the remaining marks after every
  earlier batch. "Draft received" (the school's register still open) is shown apart from "final
  accepted" (`submitted`); only the school's acceptance makes the register read-only. Android
  cannot prove when a cover ends, so a substitute's roster and cover rows are never shown from the
  phone's copy; a refresh refused with 403/404 removes the roster and keeps its marks blocked
  until the teacher discards them. Register store version 1 had no owner: the upgrade keeps its
  marks and sealed batches unchanged in a quarantine that is never read, shown or sent, drops
  its cached rosters, and the app only says that data from the earlier version exists (see
  quickstart, "Android register store upgrade from v1").
- **Notice (FR-026):** displaying the current revision to one of its recipients is what records an
  opening. The web notice page, answering a navigation (`Sec-Fetch-Mode: navigate` and
  `Sec-Fetch-Dest: document`, or a client that sends neither), writes one `opened` receipt for that
  recipient, revision and acknowledgement epoch; a revisit writes nothing. The list (rows are plain
  links), an alert's link `/inbox/open/{locator}` (it only resolves), `HEAD`, a scripted fetch, the
  history page, the sender's or office's own reading and an archived notice record nothing. A request
  made ahead of any tap (`Sec-Purpose`, `Purpose`, `X-Purpose` or `X-Moz` naming prefetch, prerender
  or preview, as the speculation rules of every page send) is answered `425` and shows nothing, so
  the real navigation always reaches the server, with or without JavaScript. Opening never
  acknowledges. One explicit acknowledgement of a notice that asks for one records the missing
  opening in the same transaction; `canAcknowledge` is true until acknowledged, opened or not. A
  client that displays a notice itself (Android) calls `…/opened` when it does; an API read records
  nothing. A true display rechecks access. Preserve one receipt per kind/version/recipient.
- **Calls (FR-027, FR-028) and archive:** the call sheet is a normal page
  (`…/students/{id}/contact?date=`) that the absent list links to; only that page loads
  `contact.js`. A dial and its later outcome are one logical attempt under one client-generated call
  id, carried by the guardian's Call link (`data-client`) and its outcome form (`client_id`).
  Repeating the id returns that attempt; a repeat that names an outcome records it on the open
  attempt, never on a second one; a different outcome for an attempt that has one is
  `409 outcome_already_recorded`; an id that belongs to another student or guardian is `422`. The
  outcome has no default (the form's first choice is empty and a submission without one is refused),
  and nothing assumes the call connected. The attempt keeps who dialled and who chose the outcome,
  and the history names the guardian called. Archive reason is mandatory for web and Android; record
  it in the school’s audit trail. Use the existing school contact only when already permitted, never
  a guardian’s number.
- **Office daily pages (FR-003, FR-015):** `daily_ops_tabs` is the one list of the day's pages
  (today, sessions, cover desk, outstanding registers, absent pupils, absences, release, attendance
  settings), filtered by what the role may open, so a tab never names an address its own page does
  not serve. The cover coordinator (a teacher membership) gets the cover desk and its absences
  (`/teacher/cover`, `/teacher/cover/absences`) and nothing else of the office. A shortcut into
  another area is shown only to a role that holds the destination's permission, and otherwise the
  page says who can act: the attendance mode's link to school settings, and the guardian record's
  invitation and account link. Server access is unchanged.
- **Teacher absences (FR-013):** the teacher's home action and the week's header action are
  labelled "Report my absence" and "My absences"; the home greeting uses the display name as
  stored, never a split of it.
- **Cover and absences (FR-027, FR-029):** the cover options and the cancellation step are pages,
  reached by links from the desk (which returns to the session's row, `#desk-{id}`). Choosing
  "cancel" only asks: the write is the second step, which names the class, date and time and carries
  the reason forward, and a refusal there keeps the reason typed. Confirming an absence redirects
  to its own page, refreshed; a refusal (for example it was withdrawn meanwhile) is a `409` full page
  that says the absence can no longer be confirmed and shows its current state; no result depends on
  htmx.
- **Layout:** the 013 FR-007 phone rule remains; within narrow timetable containers use a day
  switcher or FR-006 count-and-select fallback rather than clipping individual lessons. At desktop
  widths retain the full week. Grouped lists are not timetables on Android. On the web the table
  measures its own container (what the tablet rail leaves), in `rem` so larger text asks for more
  room: under 56 rem it shows one day with the seven-day switcher; from 56 rem the whole week, in
  which a cluster of overlapping lessons is a count to open and choose from. A day view keeps
  lanes side by side only while each has 6.5 rem. Page navigation
  (`<nav class="tabs">`) wraps instead of scrolling; the phone bar follows the page in the flow.
- **Finance:** an unavailable module is not a balance of zero. Demo copy changes no permissions.
- **Android family contact:** `GET /api/v1/m/{membershipId}/context` may return
  `school.contact_phone` for that school; older responses, absent and null values all mean
  no dial action. This is the school's published office contact, not guardian/staff contact data.
