# Implementation Plan: Read a sheet from a photo on the web

**Branch**: `worktree/web-sheet-photo-reading` (spec `063-web-sheet-photo-reading`) | **Date**: 2026-12-31 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/063-web-sheet-photo-reading/spec.md`, reusing `specs/060-sheet-photo-reading/contracts/layout_v1.json`, `specs/060-sheet-photo-reading/contracts/omr-algorithm.md`, and `tests/fixtures/sheet-reading/` (19 synthetic fixtures).

## Summary

Extend Manbitna's web scanner (`/office/scan`), paper sheet entry screens (`/office/sheets/{id}` for all 6 sheet kinds), and check-in pile screen (`/office/sheets/check-in`), including installed school web apps (023), to read numbered sheets from either live camera video (`getUserMedia`) or still photo/image selection (`<input type="file" accept="image/*">`).

All image decoding, corner detection, homography warping, fold detection, circle classification, underline detection, and crop extraction run 100% in browser memory inside a zero-dependency ES2022 script (`static/js/sheet-reader.js`), lazy-loaded only after scanning or reading starts. Server code stays minimal: cookie-authenticated `Surface::Web` JSON routes in `crates/app/src/paper/web.rs` reuse `crate::api::paper` and `crate::paper` directly, and existing HTML sheet entry forms persist `from_photo=1`. All five pages disable Sentry replay (`data-skip-replay`) so no frame or crop can ever leave the tab.

## Technical Context

**Language/Version**: Rust (existing workspace, `crates/app`), plain ES2022 JavaScript (no framework, no build step beyond existing `tools/deploy/build-static.sh` esbuild minifier), Askama HTML templates, Fluent (`locales/{ar,fr,en}.ftl`).

**Primary Dependencies**: None added. Reuses existing `static/js/vendor/qr-decode.js` (jsQR 1.4.0) with a 1-line `MBQrDecodeWithLocation` shim, native `BarcodeDetector` when present, `createImageBitmap`, and HTML `<canvas>` / `<dialog>`.

**Storage**: Zero new tables, zero migrations, zero client storage. Full frames, crops, and `PileQueue` live strictly in active tab memory. Reuses 060 `from_photo` columns on `registers`, `paper_sheet_events`, `progress_*`, and `audit_events`.

**Testing**: Node.js (`tests/sheet-reading/web_reader_test.mjs`) against all 19 PNG fixtures in `tests/fixtures/sheet-reading/` + optional cross-platform comparison against `tools/sheet-trial/run_trial.py`; Rust unit tests (`paper::print`, `i18n`); Rust integration tests in `crates/app/tests/paper.rs` and `tests/access/tests/entrance_scan.rs` (when DB is configured).

**Target Platform**: Cloudflare Workers Static Assets + Worker backend; Chrome, Edge, Safari (desktop and mobile), Firefox, and installed school web apps (023).

**Performance Goals**: Sheet named and read in `< 3 s` on ordinary laptop or mid-range phone (SC-005); initial JS on `/office/scan` (`scan.js <= 6 KB gzip`) and `/office/sheets/*` (`sheet-entry.js <= 3 KB gzip`) well under the 30 KB page JS budget; reader scripts and `layout_v1.json` lazy-loaded only when scanning/reading starts (FR-025, SC-010); 0 bytes added to `PRODUCT_CSS`.

**Constraints**: Zero image bytes uploaded, stored in `localStorage`/`sessionStorage`/`IndexedDB`, cached by service worker, or sent to Sentry/replay (FR-022, FR-023, SC-006); Arabic-first RTL using `--mb-*` tokens and logical CSS properties; >= 44px tap targets; Escape closes zoom dialogs.

**Scale/Scope**: All 6 sheet kinds (`attendance`, `recitation`, `start`, `exercises`, `term`, `availability`), unified `/office/scan` workflow, in-place reading on all 3 entry templates (`sheet.html`, `memorise.html`, `extras.html`), and in-memory pile check-in on `check_in.html`.

## Constitution Check

*GATE: Passed pre-research and re-checked post-design.*

| Principle | Status | Notes |
|---|---|---|
| I. Arabic first, RTL by default | Pass | Reuses existing `paper-photo-*` Fluent keys and adds new web keys to `locales/{ar,fr,en}.ftl`; logical CSS properties only; `<bdi>` around names/numbers; `i18n-export` + `cargo test -p i18n`. |
| II. One school, one tenant | Pass | Every web route resolves inside authenticated `auth.begin()` school context; foreign codes return `404`; `static/data/layout_v1.json` carries zero tenant data; second fixture school (`nour`) tested. |
| III. Verified relationships | Pass | `Action::ManagePaper` re-checked on every route and save; behaviour slips director-only; non-office teachers/gatekeepers on `/office/scan` get no sheet attributes and `invalid` on sheet codes (same as unknown code). |
| IV. History preserved | Pass | Submits through existing 061/060 flows; `from_photo` recorded alongside confirmer name on new records and audit events. |
| V. Money ledger | N/A | Touches no money. |
| VI. Configured per school | Pass | Uses `layout_v1.json` `qr_corner_rtl` / `ltr` support, school digits/dates via `SchoolFormat` and server payload labels, and `--mb-*` palette tokens in `scan.css`. |
| VII. Phone-first & push | Pass | Works one-handed on mobile web with file-capture fallback for Safari autofocus; >= 44px tap targets; zero new notifications sent (FR-027). |
| VIII. Pilot-first simplicity | Pass | Zero new dependencies, zero build step, zero new DB tables, thin wrappers over existing 060 handlers. |
| Data protection & privacy | Pass | 100% in-memory OMR, `<canvas>` crops cleared on discard/save/`pagehide`, `data-skip-replay` on all 5 pages, zero image uploads, fictional fixtures only. |
| Tech footprint (30 KB JS, Worker limits) | Pass | Initial JS stays small; heavy reader/decoder/layout lazy-load on user action; Worker endpoints stay within 10 ms CPU and <= 5 DB round trips (reusing 060 single-pass `resolve` with `include_entry`). |

No violations. Complexity Tracking table is empty.

## Project Structure

### Documentation (this feature)

```text
specs/063-web-sheet-photo-reading/
├── spec.md
├── checklists/requirements.md
├── plan.md
├── research.md
├── data-model.md
├── contracts/web-endpoints.md
├── quickstart.md
└── tasks.md
```

### Source Code (repository root)

```text
static/
├── data/layout_v1.json                    # Verbatim copy of 060 contract
├── css/scan.css                           # Extended with sheet-reading, review, zoom, queue styles (--mb-* tokens)
└── js/
    ├── vendor/qr-decode.js                # Add 1-line MBQrDecodeWithLocation shim
    ├── scan.js                            # Extend for ManagePaper-gated sheet codes, photo/file input, lazy reader
    ├── sheet-entry.js                     # Tiny loader for entry & check-in screens (<= 3 KB gzip)
    ├── sheet-reader.js                    # Zero-dep OMR engine, models, rescanMerge, PileQueue (lazy-loaded)
    └── sheet-review.js                    # Doubtful-first review, canvas crops, 3-row zoom dialog, pile UI (lazy-loaded)

crates/app/
├── src/api/paper.rs                       # Expose pub(crate) summary, sheet_entry, resolve_json, check_in_json, attendance_json, save_json
├── src/paper/web.rs                       # Add cookie-auth JSON routes + from_photo form support
├── src/paper/web/memorise.rs              # Propagate from_photo form field
├── src/paper/web/extras.rs                # Propagate from_photo form field
├── src/paper/print.rs                     # Assert static/data/layout_v1.json matches contract verbatim
├── src/web/office/scan.rs                 # Pass ManagePaper-gated sheet_resolve_href / check_in attrs to scan.html
├── templates/office/scan.html             # data-skip-replay, photo/file control (when can_read_sheets), lazy config
├── templates/paper/sheet.html             # data-skip-replay, scan.css, sheet-entry.js, read button, from_photo hidden input
├── templates/paper/memorise.html          # Same for recitation and start sheets
├── templates/paper/extras.html            # Same for exercises, term, and availability sheets
└── templates/paper/check_in.html          # data-skip-replay, scan.css, sheet-entry.js, live camera + photo/file + pile queue mount

locales/
├── ar.ftl                                 # Web-specific paper-photo-* keys
├── fr.ftl                                 # Matching French keys
└── en.ftl                                 # Matching English keys

tests/
├── sheet-reading/web_reader_test.mjs      # Pure Node test across all 19 PNG fixtures + model + privacy checks
├── access/tests/entrance_scan.rs          # Non-office gatekeeper learns nothing about sheets; office gets sheet attrs
├── e2e/budget.spec.ts                     # Add sheet-entry.js and entry page JS budget assertions
└── crates/app/tests/paper.rs              # Web JSON routes, from_photo HTML form flow, second-school isolation
```

## Complexity Tracking

No constitution violations; no extra dependencies, migrations, or build steps introduced.
