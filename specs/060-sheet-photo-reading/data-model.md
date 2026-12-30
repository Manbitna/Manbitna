# Data model: Read a sheet from a photo

Feature 060 adds one migration (`migrations/0143_sheet_photo_reading.sql`) and defines the in-memory client
entities that hold a photo reading on Android and iPhone. No new database tables and no new `app.*` callable
SQL functions are introduced.

## Database changes (`migrations/0143_sheet_photo_reading.sql`)

All columns are `NOT NULL DEFAULT false`. Tenant row-level security and grants follow 061 (`migrations/0121_paper_sheets.sql`).

### `Registers.from_photo`

- Table: `registers`
- Field: `from_photo boolean NOT NULL DEFAULT false`
- Constraints:
  - `CHECK (NOT from_photo OR sheet_id IS NOT NULL)` (`registers_from_photo_with_sheet`)
  - Extended `registers_sheet_with_submission`: `CHECK (status = 'submitted' OR (sheet_id IS NULL AND NOT quiet AND NOT from_photo))`
  - Column grant: `GRANT UPDATE (sheet_id, quiet, from_photo) ON registers TO manbitna_app`
  - Guard trigger `app.registers_guard()`: freezes `from_photo` once `OLD.status = 'submitted'` (same check as `sheet_id` and `quiet`).
- Privacy: never selected by family, guardian, student, or teacher-facing public queries. Only office register
  views read `sheet_id`, `sheet_number`, and `from_photo` (FR-024).

### `ProgressRecords.from_photo`

- Tables: `progress_lessons`, `progress_practice`, `progress_exercises`, `progress_handins`,
  `progress_notes`, `progress_goals`, `progress_preferences`
- Field: `from_photo boolean NOT NULL DEFAULT false` on each table
- Constraint: `CHECK (NOT from_photo OR sheet_id IS NOT NULL)` on each table
- Privacy: shown only to the office alongside who entered/confirmed the record; families see only the teacher's
  name (061 FR-018, 060 FR-024).

### `PaperSheetEvents.from_photo`

- Table: `paper_sheet_events`
- Field: `from_photo boolean NOT NULL DEFAULT false`
- Constraint: `CHECK (NOT from_photo OR kind = 'entered')` (`paper_sheet_events_from_photo_entered`)

## Client in-memory entities (Android and iOS)

These structures exist strictly in memory (ViewModel / `@Observable`). They are never written to Room,
DataStore, UserDefaults, temporary files, `SavedStateHandle`, or Sentry payloads (FR-021, FR-022, SC-006).

### `SheetReading`

| Field | Type | Constraints / Notes |
|---|---|---|
| `sheetId` | UUID string | matches `paper_sheets.id` |
| `number` | int | positive sheet number shown on screen |
| `kind` | enum | `attendance`, `recitation`, `start`, `exercises`, `term`, `availability` |
| `layout` | int | matches `layout_v1.json` `version` (currently `1`) |
| `totalPages` | int | `>= 1` |
| `pages` | map `int -> PageReading` | keys in `1..totalPages` |
| `createdAt` | timestamp | memory-only, used for UI display and lifecycle cleanup |

### `PageReading`

| Field | Type | Constraints / Notes |
|---|---|---|
| `pageNumber` | int | `1..totalPages` |
| `answers` | list of `AnswerReading` | one per pupil/field on this page, in printed row order |
| `takenCircle` | map `sessionId -> AnswerReading` | attendance only; tracks the last-row "register taken" circle (061 FR-019) |
| `handwritingCrops` | map `CellKey -> ImageCrop` | small in-memory PNG/bitmap crops of handwritten boxes, never OCR'd (FR-008) |
| `doubtfulRatio` | float | `doubtfulOrUnread / totalAnswers` (`0.0..1.0`) |
| `exceedsDoubtCutoff` | bool | true when `doubtfulOrUnread * 4 > totalAnswers` (`> 25%`, FR-016) |

### `AnswerReading`

| Field | Type | Constraints / Notes |
|---|---|---|
| `studentId` | UUID string | from `printed_students` |
| `field` | enum/string | `attendance:<sessionId>`, `owed`, `new_grade`, `review_grade`, `next_repeat`, `unit`, etc. |
| `status` | enum | `Clear`, `Doubtful`, `Unread` |
| `proposedValue` | string? | set when `status == Clear`, or when `doubtReason == MultipleUnderlined` (FR-013); `null` otherwise |
| `settledValue` | string? | `null` until user confirms or selects an answer; initialized to `proposedValue` only when `status == Clear` |
| `confirmed` | bool | `true` for `Clear` (editable by opening row); `false` for `Doubtful`/`Unread` until tapped by a person |
| `doubtReason` | enum? | `Faint`, `Multiple`, `MultipleUnderlined`, `Unread` (required when `status != Clear`) |
| `circleCrops` | list of `ImageCrop` | tiny `40 x 40 px` crops in printed circle order (FR-014) |
| `rowContextCrop` | `ImageCrop?` | 3-row strip around the pupil for the zoom sheet (FR-015) |

### `PileQueue`

In-memory queue used during «استلام الأوراق» (US5, FR-019, FR-020).

| Field | Type | Constraints / Notes |
|---|---|---|
| `items` | list of `QueuedSheetReading` | ordered by check-in scan order |

Each `QueuedSheetReading` contains:

| Field | Type | Constraints / Notes |
|---|---|---|
| `sheet` | `SheetSummary` | server metadata from `resolve` / `check-in` |
| `reading` | `SheetReading?` | `null` when only the QR code was seen (checked in without reading, FR-019) |
| `pendingCount` | int | count of `Doubtful` + `Unread` answers |
| `handwritingCount` | int | count of handwriting crops requiring manual input |
| `state` | enum | `Ready`, `NeedsConfirm`, `NeedsTyping`, `Saved`, `Failed` |

## Rules and state transitions

- **`Reading.canSend`**: false while any answer belonging to the session/sheet being saved has
  `settledValue == null` or `confirmed == false`, or (for attendance) when the user has not confirmed the
  "register taken" checkbox (FR-011, FR-012, 061 FR-019).
- **`Reading.rescanMerge`**: re-reading a page fills only rows whose status is `Unread` and keeps every
  already-settled or confirmed answer untouched (FR-017).
- **`Reading.lifecycle`**: full camera frames and warped bitmaps are released immediately after extracting
  crops. `SheetReading` and `PileQueue` are wiped on save, drop, switching to a different sheet, leaving the
  screen, app backgrounding, or termination (FR-022, SC-006).

## Audit

`paper_entered` audit events (`crates/db/src/paper.rs`) add `"from_photo": true|false` inside the event
details JSON. No photo data, crop, or mark text is written to audit or server logs.

## Demo data

`tools/seed/src/demo/paper.rs` and `tools/seed/src/demo/attendance.rs` keep printable sheets in `layout = 1`
and add one submitted register linked to a sheet with `from_photo = true`, demonstrating the office-only
source line on the web register page.
