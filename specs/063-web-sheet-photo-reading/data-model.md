# Data Model: Web Sheet Photo Reading (063)

No database schema changes or migrations are introduced. All persistent records reuse 060 (`migrations/0147_sheet_photo_reading.sql`) and 061 (`paper_sheets`, `paper_sheet_events`, `registers`, `progress_*`).

All entities below exist exclusively in the active browser tab's JavaScript memory and are discarded on save, drop, rescan, `pagehide`, or reload (FR-022, FR-023).

## In-memory browser entities

### `ImageCrop`
Small grayscale snippet extracted from the warped canonical sheet before the full frame is discarded.

| Field | Type | Constraints |
|---|---|---|
| `width` | integer | `>= 1`; `40` for circle crops, table width for row context, cell width for handwriting |
| `height` | integer | `>= 1`; `40` for circle crops, up to 3 rows for row context, cell height for handwriting |
| `pixels` | `Uint8Array` | length equals `width * height`; 8-bit luma (`0..255`), zeroed on discard |

### `AnswerReading`
Proposed answer for one printed pupil row and logical field/day.

| Field | Type | Constraints |
|---|---|---|
| `id` | string | unique key `${row}:${day}:${field}` |
| `row` | integer | `>= 0` and `< rows_per_page` |
| `day` | integer | `>= 0` for attendance sessions; `0` for non-attendance grid sheets |
| `studentId` | string or null | UUID from `entry.printed_students[(page - 1) * page_size + row]` when printed |
| `field` | string | e.g. `attendance:<sessionId>`, `owed`, `new_grade`, `review_grade`, `next_repeat`, `unit`, `ex_0..ex_4`, `ch_0..ch_8`, `back_note`, `h_08..h_19` |
| `status` | enum | `"clear"`, `"doubtful"`, or `"unread"` |
| `proposedValue` | string or null | Attendance: `"present"`, `"absent"`, `"late"`, `"excused"`, or `null`; memorisation/extras: mapped option value (`"all"`, `"half"`, `"mastered"`, `"memorized"`, `"revision"`, `"5"`, `"10"`, `"20"`, unit key, `"1"`, or `""`); `null` when faint/unmarked multiple |
| `settledValue` | string or null | Equals `proposedValue` when `status === "clear"`; set by user confirmation otherwise |
| `confirmed` | boolean | `true` for clear answers or after explicit human confirmation; `false` for `doubtful`/`unread` until confirmed (including `multiple_underlined`) |
| `doubtReason` | enum or null | `"faint"`, `"multiple"`, `"multiple_underlined"`, `"unread"`, or `null` when clear |
| `circleCrops` | `ImageCrop[]` | `40x40` crops for each circle in the group (present on doubtful rows and non-present attendance rows) |
| `rowContextCrop` | `ImageCrop` or null | Full answer width covering row `r-1 .. r+1` for enlarged inspection dialog (FR-015) |

Validation rules:
- Sending/confirming is blocked while any active (non-sent, non-cancelled, printed) `AnswerReading` has `!confirmed` or `settledValue === null` (FR-012, FR-013).
- Attendance `present` clears omit exception entries when submitting to the server.

### `PageReading`
One decoded page of a sheet.

| Field | Type | Constraints |
|---|---|---|
| `pageNumber` | integer | `>= 1` and `<= totalPages` |
| `answers` | `AnswerReading[]` | active answers decoded on this page |
| `takenProposed` | `Record<number, boolean>` | attendance only: keyed by day column index; `false` blocks sending until human checks `taken` (061 FR-019, FR-016) |
| `handwritingCrops` | `Record<string, ImageCrop>` | keyed by `${row}:${colKey}` or `sheet:${boxKey}`; never interpreted as text (FR-009) |
| `doubtfulRatio` | number | `0.0 .. 1.0` |
| `exceedsDoubtCutoff` | boolean | `true` when `unresolved * 4 > total` (FR-018) |

### `SheetReading`
Collected pages for one numbered sheet.

| Field | Type | Constraints |
|---|---|---|
| `sheetId` | string | UUID |
| `number` | integer | `>= 1` |
| `kind` | enum | `"attendance"`, `"recitation"`, `"start"`, `"exercises"`, `"term"`, `"availability"` |
| `layout` | integer | `>= 1`; must be `<= SUPPORTED_MAX_LAYOUT` (`1`) or reading is refused (FR-019) |
| `totalPages` | integer | `>= 1` |
| `pages` | `Record<number, PageReading>` | keyed by `pageNumber` |
| `createdAtMs` | integer | epoch ms from `Date.now()` |

State transitions:
- `rescanMerge(existing, incoming)`: replaces `Unread` answers with newly read answers on the same `pageNumber`, preserving every previously confirmed or settled answer (`FR-017`).
- `canSend(reading, takenConfirmed, activeKeys)`: returns `true` iff every active answer has `confirmed === true` and (for attendance) every selected session has `takenConfirmed === true` (`FR-011`, `FR-012`, `FR-016`).
- `dispose(reading)`: zeroes every `ImageCrop.pixels` buffer and drops all references (`FR-023`).

### `PileQueue`
Ordered list of checked-in sheets in the active `/office/sheets/check-in` tab.

| Field | Type | Constraints |
|---|---|---|
| `items` | `QueuedSheetReading[]` | ordered by check-in sequence |

### `QueuedSheetReading`
| Field | Type | Constraints |
|---|---|---|
| `sheet` | object | `SheetSummary` returned by `resolve` / `check-in.json` |
| `entry` | object or null | `SheetEntry` returned with `resolve` (`include_entry: true`) |
| `reading` | `SheetReading` or null | `null` when only the QR code was checked in without full page corners, or cleared once saved |
| `pendingCount` | integer | `>= 0`; count of unconfirmed answers |
| `handwritingCount` | integer | `>= 0`; count of non-empty handwriting crops |
| `state` | enum | `"ready"`, `"needsConfirm"`, `"needsTyping"`, `"saved"`, or `"failed"` |

Transitions:
- Code-only frame: checked in on server; `reading = null` (not queued for review, shown as checked in).
- Full sheet frame: checked in on server + read into `PileQueue` (`needsTyping` if `handwritingCount > 0`, else `needsConfirm` if `pendingCount > 0`, else `ready`).
- Confirm succeeds: server records with `from_photo = true`, `state = "saved"`, `reading` disposed immediately.
- Confirm fails: `state = "failed"`, error shown for that sheet without blocking remaining sheets.
- Tab close, reload, or leaving check-in: `PileQueue.clear()` disposes every `reading` and crop buffer (`FR-023`).

## Reused server fields
- `from_photo` (`boolean`): already persisted by 060 (`migrations/0147_sheet_photo_reading.sql`) on `registers`, `paper_sheet_events`, `progress_*`, and `audit_events`.
