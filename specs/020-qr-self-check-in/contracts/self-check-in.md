# Contract changes: QR self check-in

The source of truth is `specs/004-attendance-and-cover/contracts/openapi.yaml`, amended in this
change. Its copy `ios/ManbitnaAPI/Sources/Attendance004/openapi.yaml` and the Android
`AttendanceApi` models are regenerated or updated from it in the same change.

## Changed: `GET /api/v1/m/{membershipId}/sessions/{sessionId}/register`

New optional field on the register, present only for the teacher of record when the school's
`self_check_in` is on and the session is not cancelled:

```yaml
check_in:
  type: object
  required: [phone_key, teacher_membership_id, window_opens_at, window_closes_at, server_time]
  properties:
    phone_key: { type: string, format: byte }        # K_phone, research R1
    teacher_membership_id: { type: string, format: uuid }
    window_opens_at: { type: string, format: date-time }
    window_closes_at: { type: string, format: date-time }  # session end; submission closes it earlier
    server_time: { type: string, format: date-time }
```

Each mark gains `source: teacher | check_in_phone | check_in_print`.

## Changed: `GET …/sessions/{sessionId}/register/history`

Adds `check_ins` (director and administrator only): `[{student_id, outcome, code_kind,
scanned_at, received_at}]`, newest first.

## New: `POST /api/v1/m/{membershipId}/check-ins`

Student memberships only; any other role gets the uniform 404.

Request:

```json
{ "scan_id": "uuid (v7, from the device)", "code": "MB1.T....", "scanned_at": "2026-12-10T08:01:12Z" }
```

Responses (all `200` with an outcome, so a queued offline scan can tell the student what happened;
transport errors keep the scan queued):

```json
{ "outcome": "accepted", "session": { "group_label": "…", "starts_at": "…" } }
{ "outcome": "already_recorded", "session": { … } }
{ "outcome": "already_taken" | "not_on_roster" | "expired" | "invalid" | "not_in_charge" | "closed" | "disabled" }
```

- Replaying the same `scan_id` with the same body returns the stored outcome. The same `scan_id`
  with another body is `422 scan_id_reused`.
- `invalid` covers a malformed code, a bad MAC and a session of another school, with no detail.

## Changed: attendance settings read and write (`…/admin/attendance-settings`)

Three new fields: `self_check_in` (boolean), `arrival_notifications` (boolean),
`check_in_lead_minutes` (integer 0..60).

## New web route (office print)

`GET /s/{slug}/{role}/office/check-in-codes?from=YYYY-MM-DD&to=YYYY-MM-DD&group={id}` (director,
administrator). `to` defaults to `from`; at most 7 days. An A4 print view of labelled QR cards, on
the 018 print layout. Each request writes an audit record `check_in_codes.printed` with requester
and filter. Other roles get the uniform refusal.

## Events (004 → 005)

| `kind` | Written when | Audience (at delivery) |
|---|---|---|
| `attendance.arrived` | A scan is accepted and `arrival_notifications` is on | Guardians flagged `receives_attendance` on a current, verified link to the student |
