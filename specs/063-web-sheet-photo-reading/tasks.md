# Tasks: Read a sheet from a photo on the web (063)

**Input**: Design documents from `specs/063-web-sheet-photo-reading/`
**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/web-endpoints.md`, `quickstart.md`

**Organization**: Tasks follow spec priorities (Setup, Foundational, US1-US5, Polish) so each slice stays independently testable.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Parallelizable (touches separate files, no dependency on incomplete tasks)
- **[Story]**: User story label (`[US1]`..`[US5]`)

## Phase 1: Setup

- [X] T001 Copy `specs/060-sheet-photo-reading/contracts/layout_v1.json` verbatim to `static/data/layout_v1.json` and extend `layout_v1_contract_matches_assets_and_print_template` in `crates/app/src/paper/print.rs` to assert byte-for-byte parity (`FR-030`).
- [X] T002 [P] Add `window.MBQrDecodeWithLocation` shim at the end of `static/js/vendor/qr-decode.js` returning `{ data, corners }` from jsQR `r.location` without adding any dependency (`FR-005`, `FR-007`).
- [X] T003 [P] Add web-specific `paper-photo-*` translation keys to `locales/ar.ftl`, `locales/fr.ftl`, and `locales/en.ftl`, run `cargo run -p i18n-export`, and run `cargo test -p i18n` (`FR-028`).

## Phase 2: Foundational (blocking prerequisites)

- [X] T004 Refactor `crates/app/src/api/paper.rs` to expose `pub(crate)` helpers (`summary`, `sheet_entry`, `resolve_json`, `check_in_json`, `attendance_json`, `save_json`) without changing `/api/v1/m/{membershipId}` bearer auth or response shapes (`FR-024`, `FR-026`).
- [X] T005 Add cookie-authenticated `Surface::Web` JSON routes (`POST /resolve`, `GET /{id}/entry`, `POST /check-in.json`, `POST /{id}/attendance`, `PUT /{id}/save`) returning `404` on unauthorized, foreign, altered, or admin-on-behaviour-slip requests in `crates/app/src/paper/web.rs`, and propagate `from_photo` (`data-model.md` Reused server fields) from HTML form posts in `crates/app/src/paper/web.rs`, `crates/app/src/paper/web/memorise.rs`, and `crates/app/src/paper/web/extras.rs` (`FR-024`, `FR-026`, `contracts/web-endpoints.md`).
- [X] T006 [P] Implement zero-dependency OMR engine and in-memory models in `static/js/sheet-reader.js` matching `specs/060-sheet-photo-reading/contracts/omr-algorithm.md` and `layout_v1.json` for all 6 sheet kinds (`attendance`, `recitation`, `start`, `exercises`, `term`, `availability`), covering `ImageCrop.width`, `ImageCrop.height`, `ImageCrop.pixels`, `AnswerReading.id`, `AnswerReading.row`, `AnswerReading.day`, `AnswerReading.studentId`, `AnswerReading.field`, `AnswerReading.status`, `AnswerReading.proposedValue`, `AnswerReading.settledValue`, `AnswerReading.confirmed`, `AnswerReading.doubtReason`, `AnswerReading.circleCrops`, `AnswerReading.rowContextCrop`, `PageReading.pageNumber`, `PageReading.answers`, `PageReading.takenProposed`, `PageReading.handwritingCrops`, `PageReading.doubtfulRatio`, `PageReading.exceedsDoubtCutoff`, `SheetReading.sheetId`, `SheetReading.number`, `SheetReading.kind`, `SheetReading.layout`, `SheetReading.totalPages`, `SheetReading.pages`, `SheetReading.createdAtMs`, `QueuedSheetReading.sheet`, `QueuedSheetReading.entry`, `QueuedSheetReading.reading`, `QueuedSheetReading.pendingCount`, `QueuedSheetReading.handwritingCount`, `QueuedSheetReading.state`, `PileQueue.items` (all per `data-model.md`), plus `rescanMerge`, `canSend`, `dispose`, `SteadinessTracker`, and still-image decoding with EXIF orientation and 2400px cap (`FR-007`, `FR-009`, `FR-012`, `FR-013`, `FR-017`, `FR-018`, `FR-022`, `FR-023`, `FR-030`).
- [X] T007 [P] Add CSS styles for sheet-reading controls, still-image picker, progress banner, doubtful-first review cards, circle crop thumbnails, 3-row zoom dialog, handwriting crop side-by-side rows, stop cards, and pile queue in `static/css/scan.css` using `--mb-*` tokens and logical properties only, with >= 44px tap targets (`FR-025`, `FR-028`, `DESIGN.md`).

## Phase 3: User Story 1 - Unified web scanner for cards, sheets, and forms (P1)

**Goal**: One `/office/scan` entry point on desktop, mobile web, and installed school web apps (023) that handles cards, sheets, and forms without a mode selector, while leaking nothing about sheets to non-office staff.
**Independent Test**: Load `/office/scan` with and without `ManagePaper`; confirm card scan short-circuits (`mbc1:`), sheet code resolves with `include_entry` and displays sheet name immediately, form code shows handwritten-not-read notice and opens form with teacher preselected, and teacher without `ManagePaper` receives `invalid` on a sheet code and sees no photo/sheet UI.

- [X] T008 [US1] Update `crates/app/src/web/office/scan.rs` to check `Action::ManagePaper` and pass `can_read_sheets`, `sheet_resolve_href`, and `sheets_base_href` (empty when unauthorized) plus translated `paper-photo-*` strings to `crates/app/templates/office/scan.html`.
- [X] T009 [US1] Update `crates/app/templates/office/scan.html` to add `data-skip-replay`, `data-sheet-resolve` / `data-sheets-base` gated by `can_read_sheets`, the photo/image file input control (`<input type="file" accept="image/*">`), updated single-line idle guidance (`paper-photo-idle-hint`), and inline mount container for sheet reading/review without loading `sheet-reader.js` or `qr-decode.js` on page load (`FR-001`, `FR-002`, `FR-003`, `FR-022`, `FR-025`).
- [X] T010 [US1] Extend `static/js/scan.js` (keeping minified gzip `<= 6 KB`) to short-circuit `mbc1:` cards unchanged, detect `/p/...` codes only when `data-sheet-resolve` is present, lazy-load `/js/sheet-reader.js`, `/js/sheet-review.js`, `/js/vendor/qr-decode.js` (only when `BarcodeDetector` is missing or lacks corners), and `/data/layout_v1.json`, wire live camera and file picker to the shared reader, and clear camera/buffers on `visibilitychange` and `pagehide` (`FR-001`, `FR-002`, `FR-004`, `FR-005`, `FR-023`, `FR-024`, `FR-025`).

## Phase 4: User Story 2 & Story 3 - Attendance review, confirmation, errors & safe fallbacks (P1)

**Goal**: Doubtful-first review with circle crops, 3-row zoom dialog, uncrossed `taken` gate, locked sent days, `from_photo` provenance, >25% cutoff, folded row rescan merge, multi-page tracking, replaced/unsupported layout/file/camera/network error messages, and manual entry fallback on both `/office/scan` and `/office/sheets/{id}`.
**Independent Test**: Read clean, faint, double, underlined, folded, mostly doubtful, rotated, tilted, upside-down, page 2, too dark, blurry, and two-sheets fixtures; verify doubtful rows open first with crops, reason label opens zoom dialog closable via Escape, clear rows stay collapsed ordered absent/late/excused/present, uncrossed `taken` blocks send, and `from_photo` persists through existing 061 confirmation review.

- [X] T011 [US2] [US3] Implement `static/js/sheet-review.js` (lazy-loaded) with doubtful-first review renderer for all 6 sheet kinds, `<canvas>` rendering of `ImageCrop` circles/3-row zoom `<dialog>`/handwriting boxes, `multiple_underlined` proposal requiring explicit confirmation, collapsed clear rows sorted `absent/late/excused/present` and expandable to edit, locked already-sent days, joined-pupil notice, uncrossed `taken` confirmation gate, 061 confirmation summary with alert/quiet notice before sending, `rescanMerge` keeping settled answers, >25% cutoff screen (`paper-photo-mostly-doubtful-title`), multi-page progress/duplicate notice, replaced/layout-new/layout-old/form-only/camera-denied/camera-none/unsupported-file/conflict/offline stop cards, and `dispose()` clearing all canvas and pixel buffers on save, drop, rescan, `pagehide`, and `beforeunload` (`FR-006`, `FR-008`, `FR-011`..`FR-020`, `FR-022`, `FR-023`, `FR-026`).
- [X] T012 [US2] [US3] Implement tiny loader `static/js/sheet-entry.js` (`<= 3 KB` gzip) that binds "read from photo or image" on `/office/sheets/{id}` (`sheet.html`, `memorise.html`, `extras.html`) to fetch `GET /{id}/entry`, lazy-load `sheet-reader.js` + `sheet-review.js` + `layout_v1.json`, populate real form inputs + hidden `from_photo=1`, block form submission while any doubtful answer or uncrossed `taken` remains unsettled, and also binds live camera + file picker + `PileQueue` on `/office/sheets/check-in` (`FR-002`, `FR-006`, `FR-010`, `FR-011`, `FR-016`, `FR-021`, `FR-025`).
- [X] T013 [US2] Update `crates/app/templates/paper/sheet.html` and `crates/app/src/paper/web.rs` to add `data-skip-replay`, `/css/scan.css`, `/js/sheet-entry.js`, photo/image read controls, inline review mount, and hidden `from_photo` input preserved through the 2-step review (`FR-006`, `FR-010`, `FR-022`, `FR-026`).

## Phase 5: User Story 4 - Memorisation, exercises, end-of-term & availability sheets (P2)

**Goal**: Enable the same circle-reading and doubtful-first review on `recitation`, `start`, `exercises`, `term`, and `availability` web entry screens, with handwriting crops displayed beside empty inputs and never guessed.
**Independent Test**: Read `recitation_clean`, `recitation_doubtful`, `start_clean`, `exercises_clean`, `term_clean`, and `availability_clean`; confirm circles populate matching fields, doubtful circles require confirmation, and handwriting boxes (`other_passage`, `unit_size`, `start_surah`, `start_verse`, `new_exercises`, `goal_new`, `goal_review`) render beside empty inputs.

- [X] T014 [P] [US4] Update `crates/app/templates/paper/memorise.html` and `crates/app/src/paper/web/memorise.rs` to add `data-skip-replay`, `/css/scan.css`, `/js/sheet-entry.js`, photo/image read controls, inline review/handwriting mount, and hidden `from_photo` input preserved across 422 re-renders (`FR-006`, `FR-009`, `FR-010`, `FR-022`, `FR-026`).
- [X] T015 [P] [US4] Update `crates/app/templates/paper/extras.html` and `crates/app/src/paper/web/extras.rs` to add `data-skip-replay`, `/css/scan.css`, `/js/sheet-entry.js`, photo/image read controls, inline review/handwriting mount (including `new_exercises` bottom crop), and hidden `from_photo` input preserved across 422 re-renders (`FR-006`, `FR-009`, `FR-010`, `FR-022`, `FR-026`).

## Phase 6: User Story 5 - Pile check-in on the web (P3)

**Goal**: Check in multiple sheets back-to-back on `/office/sheets/check-in` via live camera or photo/file input, queue full readable sheets strictly in tab memory, check in code-only frames without reading, confirm each sheet independently via JSON routes, and clear everything on close/reload/leave.
**Independent Test**: Check in multiple sheets, verify queue counts (ready / confirm / handwriting), fail one sheet without blocking others, save one sheet and verify next is offered, reload tab and verify queue is empty while check-in remains saved.

- [X] T016 [US5] Update `crates/app/templates/paper/check_in.html` to add `data-skip-replay`, `/css/scan.css`, `/js/sheet-entry.js`, live camera + photo/file controls, privacy note (`paper-photo-queue-private-web`), and in-memory `PileQueue` mount alongside the existing manual sheet-number form (`FR-021`, `FR-022`, `FR-023`, `FR-028`).

## Phase 7: Tests, Budgets & Polish

- [X] T017 Create `tests/sheet-reading/web_reader_test.mjs` testing `static/js/sheet-reader.js` against all 19 PNG fixtures in `tests/fixtures/sheet-reading/` (`manifest.json`, `memo_manifest.json`, `extras_manifest.json`), `rescanMerge`, `canSend`, `PileQueue`, `dispose`, optional `--compare` against `tools/sheet-trial/run_trial.py` output (`SC-007`), and static privacy check banning `localStorage`, `sessionStorage`, `indexedDB`, `caches`, `toDataURL`, and `createObjectURL` (`FR-022`, `FR-023`, `FR-030`, `SC-006`).
- [X] T018 [P] Update `tests/access/tests/entrance_scan.rs` to assert `/office/scan` sets `data-skip-replay` and `data-sheet-resolve` for office staff, hides sheet controls/attributes from a gatekeeper without `ManagePaper`, and answers `invalid` on a sheet code for non-office staff (`FR-024`).
- [X] T019 [P] Add integration test in `crates/app/tests/paper.rs` covering cookie-auth `POST /resolve` (`include_entry`, foreign 404, teacher 404, admin-on-slip 404), `GET /{id}/entry`, `POST /check-in.json`, `POST /{id}/attendance`, `PUT /{id}/save`, HTML `enter` form `from_photo=1` provenance, and second fixture school (`nour`) (`FR-024`, `FR-026`, `FR-029`).
- [X] T020 [P] Update `tests/e2e/budget.spec.ts` to measure `static/js/sheet-entry.js` (`<= 3 KB` gzip) alongside `static/js/scan.js` (`<= 6 KB` gzip) and lazy `static/js/vendor/qr-decode.js` (`<= 60 KB` gzip), and run gzip budget verification (`FR-025`, `SC-010`).
- [X] T021 Run `cargo run -p i18n-export`, `cargo test -p i18n`, `cargo test -p app --lib paper::print`, `node tests/sheet-reading/web_reader_test.mjs`, Swift comparison if `swiftc` is present, and DB tests when `DATABASE_URL_OWNER` is set; run `ponytail-review` on the diff before opening the PR against `main`.

## Dependencies & Execution Order

- Phase 1 (T001-T003) runs first; T002 and T003 parallel with T001.
- Phase 2 (T004-T007): T005 depends on T004; T006 and T007 run in parallel with T004-T005.
- Phase 3 (T008-T010): depends on T001, T002, T003, T005, T006, T007.
- Phase 4 (T011-T013): T011 depends on T006 and T007; T012 depends on T006 and T011; T013 depends on T005 and T012.
- Phase 5 (T014-T015): depends on T005, T011, T012; T014 and T015 parallel.
- Phase 6 (T016): depends on T005, T011, T012.
- Phase 7 (T017-T021): T017 runs right after T006; T018-T020 parallel after Phases 3-6; T021 runs last.

## Parallel Example

- Setup: run T001, T002, T003 together.
- Foundational: run T004 -> T005 alongside T006 and T007.
- Story 4: run T014 and T015 in parallel.
- Polish: run T018, T019, T020 in parallel.

## MVP Scope

Phases 1 through 4 (US1 + US2 + US3) deliver the unified `/office/scan` scanner, attendance photo reading, doubtful-first review, circle/zoom crops, error fallbacks, and `from_photo` provenance. Phases 5 and 6 extend the exact same engine to the remaining 5 sheet kinds and pile check-in.
