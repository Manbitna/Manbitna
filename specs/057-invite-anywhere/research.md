# Research: Invite from anywhere

Paths are under `crates/` unless they start elsewhere.

## R1. Account state

**Decision**: one batched query, `db::invitations::account_states(person_ids)`, called by each page
after its own list query. It returns per person: has an account, the pending invitation (id, held
until), an invited membership whose invitation expired (id), and whether an email is on file.

**Rationale**: the People list already derives `linked` and `invited` inside its query
(`db/src/persons.rs`), and the staff directory has its own `has_account`. Twelve places need the
same answer; editing twelve queries would give twelve definitions. One extra round trip per page.

**Alternatives**: a database view (needs a migration and grants for no gain); a column on `persons`
(a cache of memberships that can drift).

**Mapping**: account if any membership has `account_id`. Else sent if a pending, unexpired
invitation exists, including one held by the daily quota (the People filter today counts only those
with `sent_at`; it moves to this definition). Else no email or no account.

## R2. Expired invitations

`db::invitations::create` refuses with `MembershipExists` while the `invited` membership exists, and
expiry does not end it. A one-tap invite on an expired invitation would fail.

**Decision**: the shared service resends when an invited membership of that role exists, and creates
otherwise. A second tap on a pending invitation does nothing and returns its state.

## R3. Bulk within the request limits

One invitation today costs several database round trips plus its own transaction and queue send in
`submit_invitation`. A request has 50 subrequests and 10 ms of CPU.

**Decision**: `db::invitations::create_many` inserts memberships, invitations, default grants and
audit events with set-based statements; `EmailQueue` gains `enqueue_many` (Workers `send_batch`,
already used in `worker/src/queue.rs`). The quota is read once for the chunk and what does not fit is
held until tomorrow, as today. Chunk size 50; the page asks for the next chunk until none remain.

**Alternatives**: a new background job (tokens exist only in the message, so the job would have to
create invitations as the system, losing the member as actor); looping the single invite in chunks
of five (hundreds of families means a hundred requests).

**To prove in the first bulk task**: a round-trip count for 50 under 40, as
`tests/behaviour_notes_api.rs` does, and CPU inside the budget. Lower the chunk if not.

## R4. Permissions by role

`Permission::applies_to` exists and the grants forms use it. The invite path does not check it:
`people::invite` passes any permission through. **Decision**: refuse inapplicable permissions in
`people::invite`, which web, JSON API, MCP and add-employee all call (FR-016).

## R5. Guardian email and the contacts permission

`people::set_email` refuses a guardian's address to someone without `contact_visibility`.
Administrators do not hold it by default. **Decision**: keep the rule; the form explains it.
One tap still works when the address is on file, since nothing is shown.

## R6. The form without new JavaScript

**Decision**: a server-rendered sheet at `{role}/invite`, loaded by htmx into any page and usable as
a plain page without it. Typing swaps a fragment of suggestions (`persons::search_names`, which
already folds Arabic variants); each suggestion is a link that reloads the form with that person.
Changing the role reloads the permissions fragment, which drops ticks the new role cannot hold.

**Alternatives**: the inbox picker (`inbox-draft.js` filters a list already in the page; a school
has over a thousand people); a new combobox script (not needed for links).

The sheet is a plain `sheet`, not `action-sheet`, so it is centred on wide screens (FR-017). Other
action sheets are not touched.

## R7. Student rows and accounts

No column records "this pupil may have an account"; 001 FR-016 is carried out by inviting. Student
list and group rows therefore show guardians' state and invite guardians; the pupil's own account is
offered only on the pupil's page.

## R8. Undo

Cancel calls `db::invitations::revoke`, which ends the invited membership. The queue consumer skips
a revoked invitation, so a fast cancel usually stops the email; the interface does not promise it.

## R9. Screens not drawn

Group page, search results, new-message picker and notice recipient preview have no mockup.
**Decision**: they reuse the approved pieces only (state chip, row button, header action), add no
layout, and are checked on a demo build before the pull request is ready.
