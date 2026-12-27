# Contracts: Invite from anywhere

All require `ManageInvitations`, checked on each request, inside the actor's school.

## Web

| Route | Does |
|---|---|
| `GET /s/{slug}/{role}/invite?person=&as=&back=` | the form; `as` presets the role |
| `GET /s/{slug}/{role}/invite/people?q=` | suggestions fragment, at most 8, with state |
| `GET /s/{slug}/{role}/invite/permissions?role=` | permissions fragment for the role |
| `POST /s/{slug}/{role}/invite` | one tap or form: `person_id`, `role`, optional `email`, `grants`, `starts_on`, `ends_on`, photo |
| `GET /s/{slug}/{role}/invite/bulk?…` | the summary for `person_id` repeated, or `student_id` / `group_id` for guardians |
| `GET /s/{slug}/{role}/invite/guardians?student_id=` | the short list when a student has several guardians to invite |
| `POST /s/{slug}/{role}/invite/bulk` | sends one chunk of at most 50 and reports what remains |
| existing `…/admin/invitations/{id}/resend` and `/revoke` | used by row menus and undo |

`POST …/admin/invitations` and the People page's own sheet are removed; `?invite=` links point here.
`back` is accepted only as a path of the same school.

## JSON API

- `POST /admin/invitations`: unchanged shape. New refusals: a permission that cannot apply to the
  role (field `grants`). An invite of a pending one returns it; an expired one is resent.
- `POST /admin/invitations/bulk`: `{ "person_ids": [...] | "student_id": "…" | "group_id": "…",
  "role": "guardian" }` (`student_id` and `group_id` mean their guardians),
  returns `{ invited, queued, no_email, already_sent, has_account, remaining: [person_id] }`.
  `?preview=true` returns the counts and sends nothing.
- People, staff, guardian, student and group-roster responses gain
  `account: { state, invitation_id?, queued_until? }`, only for an inviter. Older apps ignore it.

## MCP (director server)

- New tool `admin_invitation_bulk`, marked as a write that sends email, with the preview flag.
- `account` appears in the list tools because they read the same API.

## Phone apps

The same states, one tap with undo, and one form (bottom sheet) on every screen of FR-001 that the
app has. The People screen's invite form is replaced by it.
