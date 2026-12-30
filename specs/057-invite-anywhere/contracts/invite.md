# Contracts: Invite from anywhere

All require `ManageInvitations`, checked on each request, inside the actor's school.

## Web

| Route | Does |
|---|---|
| `GET /s/{slug}/{role}/invite?person=&as=&back=` | the form; `as` presets the role |
| `GET /s/{slug}/{role}/invite/people?q=` | suggestions fragment, at most 8, with state |
| `GET /s/{slug}/{role}/invite/permissions?role=` | permissions fragment for the role |
| `POST /s/{slug}/{role}/invite` | one tap or form: `person_id`, `role`, optional `email`, `grants`, `starts_on`, `ends_on`, photo |
| `POST /s/{slug}/{role}/guardians/invite-many`, `POST …/students/invite-many` | the summary for the list's selection, posted by its selection bar; `GET …/guardians/invite-many` is everyone in the list (the header action) |
| `GET /s/{slug}/{role}/invite/guardians?student_id=` | the short list when a student has several guardians to invite |
| `POST /s/{slug}/{role}/invite/review` | the summary for `person_id` repeated (the short list's «invite all») |
| `POST /s/{slug}/{role}/invite/bulk` | for `person_id` repeated: sends one chunk of at most 50 and reports what remains |
| existing `…/admin/invitations/{id}/resend` and `/revoke` | used by row menus and undo |

`POST …/admin/invitations` and the People page's own sheet are removed; `?invite=` links point here.
`back` is accepted only as a path of the same school.

## JSON API

- `POST /admin/invitations`: unchanged shape. New refusals: a permission that cannot apply to the
  role (field `grants`). An invite of a pending one returns it; an expired one is resent.
- `POST /admin/invitations/bulk`: `{ "person_ids": [...] | "student_ids": [...] | "group_id": "…",
  "role": "guardian" }` (`student_ids` and `group_id` mean their current guardians; `guardian` is the only
  role for now), returns `{ invited, queued, no_email, already_sent, has_account, unverified,
  remaining: [person_id] }`. `?preview=true` returns the counts and sends nothing. At most 50 people a
  call: the client sends `remaining` again as `person_ids`. `no_email` is the true count for every
  inviter, as the form already says who has no address when it refuses.
- Student list items gain `guardians_account: { state, to_invite: [{ person_id, name, state }] }` (FR-023).
- People, staff, guardian, student and group-roster responses gain
  `account: { state, invitation_id?, queued_until? }`, only for an inviter. Older apps ignore it.

## MCP (director server)

- New tool `admin_invitation_bulk`, marked as a write that sends email, with the preview flag.
- `account` appears in the list tools because they read the same API.

## Phone apps

The same states, one tap with undo, and one form (bottom sheet) on every screen of FR-001 that the
app has. The People screen's invite form is replaced by it.
