# Data model: Invite from anywhere

No table, column, migration or SQL function. Invitations, memberships and grants are feature 001's.

## Account state (derived, per person)

| State | When | Offers |
|---|---|---|
| `account` | a membership has an account | nothing |
| `sent` | a pending, unexpired invitation, sent or held | resend, cancel |
| `no_email` | none of the above, and no email address on file | invite (form) |
| `none` | otherwise, including expired and cancelled | invite (one tap or form) |

Carried with it: `invitation_id` (sent), `queued_until` (sent and held), `expired_invitation_id`.
Computed only for an actor allowed `ManageInvitations`; others get nothing at all.

For a guardian and an inviter without `contact_visibility`, `no_email` reads as `none`.

## Student row state (derived from guardians)

`StudentRow.state`, first match: `none` or `no_email` if any guardian has that state (`none` if both
occur); `sent` if any guardian is `sent`; `account` if there is at least one guardian; otherwise
nothing. `StudentRow.to_invite` is the guardians in `none` or `no_email`.

## Role given by a place

| Started from | Role |
|---|---|
| teachers list or page | teacher |
| guardians list or page, guardian row, student or group row, absence, notice recipients | guardian |
| student page, the pupil's own invite | student |
| employee, People, search, message picker | the person's one kind if unambiguous, else the form asks |

## Rules

Cited by tasks as `AccountState.*`, `Invite.role`, `Invite.grants`, `Invite.on_sent`, `Invite.on_expired`
`Bulk.counts`, `StudentRow.state` and `StudentRow.to_invite`.

- Grants: the role's defaults, plus those ticked in the form, each of which must `apply_to` the role.
- One tap and bulk: defaults only, no dates.
- Invite on `sent`: no change, current state returned.
- Invite with an expired invited membership of that role: resend.
- Bulk result counts: `invited`, `queued`, `no_email`, `already_sent`, `has_account`.

## Cancel

`sent` to `none` through revoke, with a fixed reason text, audited as today.
