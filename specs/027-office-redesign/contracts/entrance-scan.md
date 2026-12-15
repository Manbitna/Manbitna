# JSON API: entrance scanning (amends 020 `self-check-in.md`)

All routes: `/api/v1/m/{membershipId}/…`, authenticated, bound to the membership's school. Responses use the existing result envelope. Scans require connectivity; clients never queue them.

## POST `/check-ins/entrance`

Resolve a student card without choosing a session.

Request

```json
{ "scan_id": "uuid", "code": "string ≤ 256", "session_id": "uuid (optional: the confirmed choice)" }
```

Response `200`

```json
{
  "outcome": "accepted | already_recorded | already_taken | choose | no_session | closed | invalid | disabled | not_authorised | stale_choice",
  "student_name": "string (accepted, already_*)",
  "target": { "session_id": "uuid", "group": "string", "room": "string|null", "starts_at": "iso", "ends_at": "iso" },
  "choices": [ { "session_id": "uuid", "group": "string", "teacher": "string", "room": "string|null", "starts_at": "iso", "ends_at": "iso" } ]
}
```

Rules

- `student_name` and `target` appear only for accepted or already-recorded results. `choose` and `stale_choice` return `choices` and **no pupil name** unless the operator's authority allows seeing the pupil in the listed groups (director/administrator, or the pupil is on a register the operator teaches). Decision: directors and administrators see the name on a `choose`; operators holding only `card_scanning` or teaching only some of the groups do not (FR-016 minimum disclosure). The prototype shows the name because it simulates a director.
- `choose` writes one attempt row, no mark, no alert. Dismissing needs no request.
- A choice is a new request with a new `scan_id` and `session_id`. The server re-resolves; a `session_id` not in the current eligible set returns `stale_choice` with refreshed `choices`, or `closed`/`no_session`.
- `invalid` covers unknown, foreign-school, malformed and bad-signature cards. No details.
- Same `scan_id` with the same body returns the stored outcome. Same `scan_id` with a different body returns `409 scan_id_reused` (existing).
- `not_authorised`: no grant, expired or revoked grant, student/guardian role, or teacher with no current assignment.
- Accepted: one present mark (`source = check_in_card`, `context = entrance`), one attempt, and one `attendance.arrived` outbox event when arrival notifications are on (flagged linked guardians only, existing rules).
- Rate limit: reuse the existing per-membership API limit; scans are cheap but the resolver is one query.

## POST `/check-ins` (existing, session scope)

Unchanged request. New outcome strings `not_authorised`. Scoped scan inside a register never switches register; a card for another group returns `not_on_roster` with no name (020 FR-009).

## GET `/check-ins/recent?scope=entrance|register&register_id=uuid&limit=20`

Newest-first accepted events only, plus `count`.

```json
{ "count": 12, "items": [ { "student_name": "…", "group": "…", "operator": "…", "at": "iso", "session_id": "uuid|null" } ] }
```

- `scope=entrance`: requires entrance authority. `session_id` is included only if the caller can open that session (re-checked per row). Operators with only `card_scanning` get names, group, operator and time, and no `session_id`.
- `scope=register`: requires read access to the register.

## GET `/me/scan-capabilities`

```json
{ "entrance": true, "session_scope": true, "scan_enabled": true }
```

Lets clients show or hide the entrance action without guessing. Always re-checked server-side on use. `404` for roles that can never scan.

## Errors

Existing problem+json codes: `404 not_found` for unavailable features, `422 validation_failed`, `409 scan_id_reused`. A revoked grant mid-camera returns `200 not_authorised`; clients stop the camera and explain.
