# Data model: QR self check-in

**Migration**: `migrations/0064_self_check_in.sql`. Details and reasons are in
[research.md](research.md).

## Changed: `attendance_settings` (004)

| Column | Type | Default | Notes |
|---|---|---|---|
| `self_check_in` | boolean NOT NULL | `true` | Spec FR-004. |
| `arrival_notifications` | boolean NOT NULL | `true` | Spec FR-014. |
| `check_in_lead_minutes` | smallint NOT NULL, CHECK 0..60 | `15` | Window opening before the session start (FR-007). |

Edited through the existing settings write; audited as `attendance_settings.updated`.

## Changed: `attendance_marks` (004)

| Column | Type | Default | Notes |
|---|---|---|---|
| `source` | `mark_source` NOT NULL | `'teacher'` | New enum `mark_source`: `teacher`, `check_in_phone`, `check_in_print`. |

Rules (R5):
- A scan writes only when no row exists, or when the row has `mark IS NULL` and
  `source <> 'teacher'`.
- A teacher op on a row with `source <> 'teacher'` is applied without the time comparison and sets
  `source = 'teacher'`.
- `app.attendance_marks_guard` gains one check: `source` may change only from a check-in value to
  `teacher`, never back.

## Changed: `outbox_kind` (004)

Adds `attendance.arrived`. Payload `{register_id, student_id}`. Dedupe key
`arrived:<register_id>:<student_id>`.

## New: `check_in_attempts`

Append-only (trigger refuses UPDATE and DELETE outside the purge job), tenant row-level security.

| Column | Type | Notes |
|---|---|---|
| `id` | uuid PK | UUIDv7 from the server. |
| `school_id` | uuid NOT NULL → `schools` | |
| `scan_id` | uuid NOT NULL | From the device; `UNIQUE (school_id, scan_id)`. |
| `membership_id` | uuid NOT NULL → `memberships` | The student's membership. |
| `student_id` | uuid NOT NULL → `students` | |
| `session_id` | uuid → `sessions` | NULL when the code named no session of this school. |
| `register_id` | uuid → `registers` | NULL when no register was touched. |
| `code_kind` | `check_in_code_kind` (`phone`, `print`) | NULL when the code could not be read. |
| `code_step` | bigint | Phone codes only. |
| `teacher_membership_id` | uuid → `memberships` | Phone codes only. |
| `scanned_at` | timestamptz NOT NULL | Device time (corrected by the app's offset). |
| `received_at` | timestamptz NOT NULL DEFAULT now() | |
| `outcome` | `check_in_outcome` NOT NULL | `accepted`, `already_recorded`, `already_taken`, `not_on_roster`, `expired`, `invalid`, `not_in_charge`, `closed`, `disabled`. |

Indexes: `(school_id, register_id)` for the history read; `(school_id, received_at)` for the purge.

Grants: `SELECT, INSERT` to `manbitna_app`. Purge: `app.purge_check_in_attempts()` deletes rows
older than 120 days, called from the cron dispatch table. `REVOKE … FROM PUBLIC`; not app-callable
(the cron job runs it as the job role, like `app.purge_register_syncs`), so
`APP_CALLABLE_FUNCTIONS` is unchanged. If the plan ends up needing an app-callable function, it is
added to the allowlist test in the same change.

## Not stored

- `CHECK_IN_SECRET`: Worker secret only.
- Phone keys: derived on each register read, never stored on the server. Stored on the teacher's
  phone with the offline register and deleted with it.
- Codes shown on screen: never stored.

## Access

| Action | Who | Check |
|---|---|---|
| Get `phone_key` | Teacher of record of the session today | Same check as opening the roster (004 R7). |
| Scan | A student membership with an account | Student on the session's roster at the session date; code valid (R1 to R4). |
| See `source` on marks | Whoever may read the register (004) | Unchanged. |
| Read check-in log | Director, administrator | Through the register history read. |
| Print codes | Director, administrator | Audited print record. |
| Get "arrived" | Guardians with a current, verified link and `receives_attendance` | Checked at delivery by 005. |
