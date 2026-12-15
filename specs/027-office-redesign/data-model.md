# Data model: Office redesign and student card attendance

Almost everything reuses existing tables. Changes are small and additive. Numbers follow the last migration on `main` (0071); renumber at merge.

## Migration 0072 · permission value

```sql
ALTER TYPE permission ADD VALUE 'card_scanning';  -- usable only after commit, so own file
```

`domain::Permission::CardScanning` joins `ALL` (now six) with label key `permission-card-scanning`. Grant creation, listing, expiry and revocation reuse feature 001 grants (`manage_roles`, reason, `ends_at`, `revoked_reason`). The grants UI lists the new value. Students and guardians cannot receive it (policy check in `grant_route`).

## Migration 0073 · entrance scans

| Change | Detail |
|---|---|
| `check_in_outcome` | add `no_session`, `choose`, `stale_choice`, `not_authorised` |
| `check_in_context` (new enum) | `session`, `entrance` |
| `check_in_attempts.context` | `check_in_context NOT NULL DEFAULT 'session'` |
| `check_in_attempts` constraint | `context = 'entrance'` allows `session_id IS NULL`; `accepted` still requires session, register and code kind |
| Index | `(school_id, received_at DESC) WHERE context = 'entrance' AND outcome = 'accepted'` for recent entrances |
| `attendance_marks.source` | no change; entrance acceptance uses `check_in_card`. Context is read from the attempt row (FR-013) |
| ~~`app.resolve_card_registers(student uuid, at timestamptz)`~~ (not built: replaced by one query over `app.expected_registers`, see research R6) | returns candidate rows described below. `REVOKE ... FROM PUBLIC`; `GRANT EXECUTE ... TO manbitna_app`; add to `APP_CALLABLE_FUNCTIONS` |

Retention is unchanged (120-day purge). The append-only trigger and RLS apply to the new rows because the table is the same.

### Resolver result

| Column | Meaning |
|---|---|
| `session_id`, `group_id` | the session that anchors the register (daily scope: anchor session) |
| `register_id` | existing register or null when it will be created on acceptance |
| `scope` | `day` or `session` |
| `starts_at`, `ends_at`, `due_at` | for `check_in::window` in Rust |
| `status` | session status; only `scheduled`/`changed` returned |
| `submitted` | excluded in SQL, kept for the "known closed target" outcome |
| `teacher_membership_id`, `cover_membership_id`, `room_label`, `group_name` | choice labels and teacher-authority filter |
| `existing_mark_source` | non-null when the pupil already has a mark in that register |

Rules baked into the query: effective enrolment on the school-local date (`starts_on <= d < ends_on`), withdrawn and non-`enrolled` students excluded, current school only (RLS plus `school_id = app.current_school_id()`), deduplicated by register identity.

## Entities (spec Key Entities → storage)

| Concept | Storage |
|---|---|
| Dated session | `sessions` (existing) |
| Register | `registers`, `attendance_marks` (existing) |
| Student card | signed code from `crate::check_in::card_code` (no storage) |
| Scanning authority | `memberships.role` + `permission_grants` (`card_scanning`) + teacher assignment/cover |
| Scan attempt | `check_in_attempts` with `context` |
| Draft mark and correction | `attendance_marks`, `attendance_corrections` (existing 004) |

## State transitions

- Attempt outcome is terminal per `scan_id` (append-only).
- `choose` → operator picks → new attempt (`accepted`/`already_*`/`closed`/`stale_choice`).
- Mark: blank → present (entrance or session scan, source `check_in_card`) → may be changed by a teacher (source moves to `teacher`, original attempt retained, existing guard trigger).
- Grant: active → expired or revoked. Effect is immediate on next request.

## Not stored

Camera frames, device identifiers, location. Entrance origin means "scanned in entrance mode", never location tracking.
