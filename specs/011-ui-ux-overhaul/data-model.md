# Data Model: UI/UX Cohesion, Tabular Workspaces and Demo Polish

**Feature**: `011-ui-ux-overhaul` | **Date**: 2026-12-02

No PostgreSQL schema, migration, RLS policy or OpenAPI payload is changed by this feature. The entities below are the canonical Rust view-model structs in `crates/app/src/ui.rs` and `crates/app/src/web/` that drive the server-rendered Askama templates.

## 1. `TableCell` (`crates/app/src/ui.rs` `Cell`)

Represents one cell inside `ui::TableRow` for `components/content.html::table` (#31).

| Field | Type | Constraints & Validation Rules |
|---|---|---|
| `Cell.text` | `String` | Primary visible text; empty optional values formatted by callers use `"–"` (never `U+2014` em-dash). |
| `Cell.ltr` | `bool` | `true` wraps `Cell.text` in `<bdi class="ltr">` for IDs, phones, emails, ISO codes and Latin strings inside RTL pages. |
| `Cell.href` | `String` | Optional root-relative path (`""` when plain text; must start with `"/"` when non-empty) rendered as `<a class="link">`. |
| `Cell.sub` | `String` | Optional secondary line rendered beneath primary text in `t-small` secondary colour (`""` when absent). |
| `Cell.chip_kind` | `String` | Optional 009 status chip kind: `""` (no chip) or one of `"present"`, `"absent"`, `"late"`, `"excused"`, `"unmarked"`, `"neutral"`. |
| `Cell.chip_label` | `String` | Required non-empty localized label whenever `Cell.chip_kind` is non-empty (009 FR-013: never colour without word). |

## 2. `WeekGridSlot` (`crates/app/src/ui.rs` `GridSlot`)

Represents a placed session or timetable slot in `components/week_grid.html`.

| Field | Type | Constraints & Validation Rules |
|---|---|---|
| `GridSlot.start` | `String` | 24-hour `"HH:MM"` (`00:00`..`23:59`), parsed into minutes from midnight for overlap detection. |
| `GridSlot.end` | `String` | 24-hour `"HH:MM"`, must satisfy `end > start` (clamped to at least `start + 5` minutes for placement). |
| `GridSlot.classes` | `String` | Space-separated CSP-safe placement tokens: vertical `wg-h{0..23} wg-m{0..11} wg-lh{0..15} wg-lm{0..11}` plus horizontal overlap lane token `wg-c{lanes}-{lane}` where `lanes` is in `2..=4` and `lane` is in `0..lanes` (omitted when `lanes == 1`). |

## 3. `HomeRegisterRow` (`crates/app/src/web/home.rs` `RegisterLink`)

Represents a clickable due-register item on Teacher Home (`registers_due`) and Office Homes (`missing_registers`).

| Field | Type | Constraints & Validation Rules |
|---|---|---|
| `RegisterLink.href` | `String` | Non-empty root-relative register or queue URL (`/s/{slug}/{role}/...`). |
| `RegisterLink.primary` | `String` | Non-empty group label and localized scope/time summary without `U+2014` em-dashes. |
| `RegisterLink.secondary` | `String` | Optional localized date/room/teacher detail (`""` when none). |
| `RegisterLink.chip_kind` | `&'static str` | One of `"present"`, `"absent"`, `"late"`, `"excused"`, `"unmarked"`, `"neutral"`. |
| `RegisterLink.chip_label` | `String` | Non-empty localized status label matching `RegisterLink.chip_kind`. |

## 4. `AuditEventLabel` (`crates/app/src/web/admin/audit.rs`)

Maps stored `audit_events.action` codes to localized Fluent messages.

| Field | Type | Constraints & Validation Rules |
|---|---|---|
| `AuditRow.action_label` | `String` | Non-empty localized event description from Fluent (`audit-action-*`), falling back to a bidi-isolated readable label if an unknown custom code is encountered; never raw English for known 001–005 event codes in Arabic UI. |
| `AuditRow.at_formatted` | `String` | School-timezone date and `HH:MM` formatted in the school's `DigitSystem` (`Latn` or `Arab`). |
