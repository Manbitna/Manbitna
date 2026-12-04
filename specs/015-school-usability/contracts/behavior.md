# Contract deltas

- **Register:** HTML page URLs remain unchanged. The JavaScript sync/correction endpoints accept
  the existing batch format and return a JSON result or structured problem, including unauthenticated
  responses (no successful HTML redirect). The form-only path still returns HTML. Keep pending
  operations until the server’s receipt; retransmit an uncertain batch with its original identity.
  An incomplete final submission stays atomic; a conflict with another submitted register does
  not overwrite it. See 004 research R3/R4 for refused membership, stale data and purge behavior.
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
