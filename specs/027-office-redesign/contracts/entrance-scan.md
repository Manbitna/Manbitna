# JSON API: entrance scanning (amends 020 `self-check-in.md`)

All routes: `/api/v1/m/{membershipId}/…`, authenticated, bound to the membership's school. Responses use the existing result envelope. Scans require connectivity; clients never queue them.

## POST `/check-ins/entrance`

Resolve a student card without choosing a session.

Request

```json
{ "scan_id": "uuid", "code": "string ≤ 256", "session_id": "uuid (optional: the confirmed choice)" }
```

Response `200`. Every key except `outcome` is optional and appears only as listed below.

```json
{
  "outcome": "accepted | already_recorded | already_taken | choose | no_session | closed | invalid | disabled | not_authorised | stale_choice",
  "student_name": "string",
  "target": { "session_id": "uuid", "group": "string", "room": "string|null", "starts_at": "iso", "ends_at": "iso" },
  "choices": [ { "session_id": "uuid", "group": "string", "teacher": "string", "room": "string|null", "starts_at": "iso", "ends_at": "iso" } ]
}
```

| `outcome` | Keys present | Effect |
| --- | --- | --- |
| `accepted` | `student_name`, `target` | One present mark, one attempt, one arrival event when notifications are on |
| `already_recorded` | `student_name`, `target` | An earlier accepted scan marked this register. Nothing written, no second alert |
| `already_taken` | `student_name`, `target` | A teacher or office mark exists (or was cleared). Nothing written |
| `choose` | `choices` (two or more), `student_name` only for office operators or when every choice is a register the operator teaches | Nothing but one attempt row. Client pauses, shows the choices, waits |
| `stale_choice` | `choices` (may be empty or one), same name rule | The chosen `session_id` is no longer eligible. Nothing written. Client shows the refreshed choices or the closure |
| `closed` | none | The pupil has no eligible register but has a cancelled or submitted one today that the operator may know about |
| `no_session` | none | No eligible register for this card now, for this operator |
| `invalid` | none | Unknown, foreign-school, withdrawn pupil, malformed or bad-signature card |
| `disabled` | none | The school switched self check-in off |
| `not_authorised` | none | Staff membership without entrance authority now (no active `card_scanning` grant, grant expired or revoked) |

Daily-mode schools: `target.session_id` and `choices[].session_id` are the **anchor** session of the group's day register (`GET /sessions/{id}/register` accepts it). A client must send back exactly the `session_id` it was given.

Rules

- `student_name` and `target` appear only for accepted or already-recorded results. `choose` and `stale_choice` return `choices` and **no pupil name** unless the operator's authority allows seeing the pupil in the listed groups (director/administrator, or the pupil is on a register the operator teaches). Decision: directors and administrators see the name on a `choose`; operators holding only `card_scanning` or teaching only some of the groups do not (FR-016 minimum disclosure). The prototype shows the name because it simulates a director.
- `choose` writes one attempt row, no mark, no alert. Dismissing needs no request.
- A choice is a new request with a new `scan_id` and `session_id`. The server re-resolves; a `session_id` not in the current eligible set returns `stale_choice` with refreshed `choices`, or `closed`/`no_session`.
- `invalid` covers unknown, foreign-school, withdrawn, malformed and bad-signature cards. No details.
- Check order: role, authority, school switch (`disabled`), card (`invalid`), resolution. An operator without authority learns nothing about the card.
- A replay of an `accepted` or `already_*` request (same `scan_id`, same body) returns the stored outcome with `student_name` and `target`. A replay of `choose` or `stale_choice` returns the same outcome with the choices as they are now; it never writes.
- A confirmed choice is revalidated under the register lock. If the window closed, the register was submitted or the session was cancelled between the choice and the write, the result is `closed`.
- Same `scan_id` with the same body returns the stored outcome. Same `scan_id` with a different body returns `409 scan_id_reused` (existing).
- Authority (research R8): director and administrator reach every eligible register. A teacher reaches only registers they currently teach (teacher of record or effective cover), and a teacher who is outside the pupil's groups gets `no_session`, never a name. Any other staff membership (for example the finance officer used for reception) needs an active `card_scanning` grant. Staff with a grant see every eligible register of the card. `not_authorised` is only for a staff member who has neither of these now.
- A student or guardian membership gets `404 not_found` (they can never scan).
- Accepted: one present mark (`source = check_in_card`, `context = entrance`), one attempt, and one `attendance.arrived` outbox event when arrival notifications are on (flagged linked guardians only, existing rules).
- Rate limit: reuse the existing per-membership API limit; scans are cheap but the resolver is one query.

## POST `/check-ins` (existing, session scope)

Unchanged request. Amended by 028 (FR-012, FR-013): the session scope stays open after the scan window while the operator may still mark the register by hand, and the arrival alert is sent only up to 30 minutes after the window closed. Entrance scope is unchanged. New outcome strings `not_authorised`. Scoped scan inside a register never switches register; a card for another group returns `not_on_roster` with no name (020 FR-009).

## GET `/check-ins/recent?scope=entrance|register&session_id=uuid&limit=20`

Newest-first accepted events only, plus `count`.

```json
{ "count": 12, "items": [ { "student_name": "…", "group": "…", "operator": "…", "at": "iso", "session_id": "uuid|null" } ] }
```

- `scope=entrance`: requires entrance authority. Director and administrator see every row. A teacher without a grant sees only rows of registers they teach. Operators holding `card_scanning` see names, group, operator and time. `session_id` is included only if the caller can open that session (director, administrator, or teacher of the session), re-checked per row; otherwise `null`.
- `scope=register`: requires read access to the register (director, administrator, or a teacher who teaches the group). The register is named by its session (`session_id`, the anchor session in daily mode), because the register row may not exist yet. Unknown or unreadable is `404`. `limit` is 1–50, default 20.

## GET `/me/scan-capabilities`

```json
{ "entrance": true, "session_scope": true, "scan_enabled": true }
```

Lets clients show or hide the entrance action without guessing. Always re-checked server-side on use. `404` for student and guardian memberships. `entrance` is true for director, administrator, teacher and any staff membership holding an active `card_scanning` grant; `scan_enabled` is the school's self check-in switch (`entrance` stays true when it is off so the screen can explain; the scan answers `disabled`). `session_scope` is true for the roles that may scan a register: director, administrator and teacher.

## Errors

Existing problem+json codes: `404 not_found` for unavailable features and for students and guardians, `422 validation_failed`, `scan_id_reused` for the same `scan_id` with another body (same status as `POST /check-ins`). A revoked grant mid-camera returns `200 not_authorised`; clients stop the camera and explain.
