# Web Endpoint Contracts: Web Sheet Photo Reading (063)

All routes live under `Surface::Web` (`/s/{slug}/{role}/office/sheets/...`), authenticate with the session cookie (never bearer API tokens), enforce `is_same_origin` on unsafe methods, and check `Action::ManagePaper` (returning `404` on JSON endpoints when unauthorized, foreign, altered, or director-only behaviour slip scanned by a non-director, matching 060 `FR-024`).

No endpoint accepts image bytes, crops, or base64 photo data (FR-022).

## Existing form endpoints extended with `from_photo`

- `POST /s/{slug}/{role}/office/sheets/{id}/enter`
  - Accepts optional form field `from_photo=1` (preserved across attendance 2-step review and 422 re-renders).
  - Propagates `from_photo: true` into `paper::send` (attendance), `recitation::save` / `save_start`, and `extras::save_exercises` / `save_term` / `save_availability`.

## New cookie-authenticated JSON routes (thin wrappers over `crate::api::paper` and `crate::paper`)

### `POST /s/{slug}/{role}/office/sheets/resolve`
- Request JSON: `{ "code": "/p/...", "include_entry": true }` or `{ "number": 12, "include_entry": true }`.
- Response `200`: same `Resolved` schema as `specs/060-sheet-photo-reading/contracts/openapi.yaml`, plus convenience web links:
  - `entry_url`: `/s/{slug}/{role}/office/sheets/{id}` (sheets)
  - `form_url`: `/s/{slug}/{role}/office/sheets/form?staff={staff_id}&form={1|2}` (forms, omitting `staff` if teacher left)
- Response `404`: unknown, foreign-school, altered, forbidden, or admin-on-behaviour-slip code.

### `GET /s/{slug}/{role}/office/sheets/{id}/entry`
- Response `200`: same `SheetEntry` schema as `specs/060-sheet-photo-reading/contracts/openapi.yaml` (`sheet`, `page_size`, `printed_students`, `students`, `sessions` / `words` / `units` / `surahs` / `exercises` / `labels` / `windows` / `days` / `hours`).
- Response `404`: unknown, foreign-school, or unauthorized sheet.

### `POST /s/{slug}/{role}/office/sheets/check-in.json`
- Request JSON: `{ "code": "/p/..." }` or `{ "number": 12 }`.
- Response `200`: same payload as `POST /api/v1/m/{membershipId}/paper/check-in` (`sheet`, `missing_pages`, `warnings`, `returned`, `expected`, `still_expected`).
- Response `404`: unknown, foreign-school, altered, or unauthorized code.

### `POST /s/{slug}/{role}/office/sheets/{id}/attendance`
- Request JSON: same `AttendanceRequest` schema as `specs/060-sheet-photo-reading/contracts/openapi.yaml` (`batch_id`, `session_id`, `taken`, `preview`, `from_photo`, `exceptions`).
- Response `200`: same `AttendanceResult` schema (`present`, `exceptions`, `alerts`, `sent`, `from_photo`, `source_label`).
- Response `409` / `422`: same refusal mapping as `crate::api::paper::attendance`.

### `PUT /s/{slug}/{role}/office/sheets/{id}/save`
- Request JSON: same `SaveRequest` schema as `specs/060-sheet-photo-reading/contracts/openapi.yaml` (`batch_id`, `keep_open`, `from_photo`, `rows`, plus optional `new_exercises` / `windows`).
- Response `200`: `SheetSummary`.
- Response `422`: `RowErrors` (nothing saved).

## Static contract asset

- `GET /data/layout_v1.json` -> byte-for-byte copy of `specs/060-sheet-photo-reading/contracts/layout_v1.json`, served statically with no auth and no tenant data.
