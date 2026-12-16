# Research: School suggestion box

## Author identity

- Decision: store `author_person_id` and `author_role`.
- Rationale: FR-004 scopes a list to school and role; a teacher who is also a parent gets two lists.
  A person who leaves and rejoins keeps their history.
- Rejected: `author_membership_id`, which loses the list when a membership is recreated.

## Who may send and read

- Teacher: active membership with a current `teaching_assignments` row, or a `cover_assignments` row
  not ended whose session is today (the window `app.student_ids_in_reach` uses). Not that function
  itself: it needs enrolled pupils.
- Administrator, finance officer: active membership; sending needs `staff_enabled`.
- Guardian: a current, verified `guardian_links` row; sending needs `guardians_enabled`.
- Students never. Reading own history needs the relationship, not the switch.

## Entry in the navigation

- Decision: `Actor.suggestion_box`, filled after `begin_request` by one query for every role but
  director (always) and student (never). No relationship and no history means no entry, so an expired
  substitute and office staff with the switch off see nothing.
- Rejected: changing `app.actor` and `begin_request`, a larger change for one flag.

## Stale actions and repeated sends

- The sender's form carries a UUIDv7. `INSERT … ON CONFLICT (id) DO NOTHING`, then read it back: same
  school, person and role returns the original receipt, anything else is refused. Eligibility is
  checked first on every try.
- A director action carries the version it saw. `UPDATE … WHERE id = $1 AND version = $2`; no row
  means someone else acted and the page shows the newer state.

## Unseen answers

- `seen_version` on the suggestion, moved only when the author opens it. A director's read writes
  nothing. Only decisions count as unseen; "under review" shows as a state.

## Connection loss (FR-003)

- htmx post that swaps only on success, so the typed text and the form id stay on screen. Without
  JavaScript the browser's own back and resend keep both. Apps keep the text in the view model and
  reuse the id until the send succeeds or the context changes.
