---
description: "Tasks for 060 read a sheet from a photo"
---

# Tasks: Read a sheet from a photo

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md)

Phases follow the plan's three slices plus the post-Slice-1 `FR-027` trial gate. Every screen ships on Android
and iPhone in the same change (`FR-025`, 017 FR-003). Real teacher sheets never enter the repository.

## Phase 1: Backend, Migration & Contract Foundation (Slice 1)

**Goal**: store and show `from_photo` provenance for the office only, keep it hidden from families, and extend
`resolve` for single-pass reading (`FR-004`, `FR-010`, `FR-018`, `FR-023`, `FR-024`).

**Independent test**: `quickstart.md` step 1 passes with `MANBITNA_REQUIRE_DB=1`.

- [x] T001 Create `migrations/0143_sheet_photo_reading.sql` adding `Registers.from_photo` (`boolean NOT NULL DEFAULT false`, `CHECK (NOT from_photo OR sheet_id IS NOT NULL)`, extended `registers_sheet_with_submission`, `GRANT UPDATE (sheet_id, quiet, from_photo)`, frozen in `app.registers_guard()`), `ProgressRecords.from_photo` (`boolean NOT NULL DEFAULT false`, `CHECK (NOT from_photo OR sheet_id IS NOT NULL)` across all 7 progress tables), and `PaperSheetEvents.from_photo` (`boolean NOT NULL DEFAULT false`, `CHECK (NOT from_photo OR kind = 'entered')`) per `data-model.md`
- [x] T002 Extend `SheetSource` and `OfficeRegisterView` with `from_photo` and `sheet_number` in `crates/db/src/registers.rs` (ensuring family/guardian queries never read `sheet_id`, `sheet_number`, or `from_photo`), and record `from_photo` on `paper_entered` events and audit details in `crates/db/src/paper.rs` and `crates/db/src/progress/mod.rs`
- [x] T003 Render the office-only source line (`ورقة {number} · قُرئت من صورة وأكّدتها {name}` vs manual `أدخلتها {name}`) in `crates/app/src/web/office/attendance/registers.rs` and `crates/app/templates/attendance/office/register_office.html` (`FR-024`)
- [x] T004 Extend `resolve` in `crates/app/src/paper/mod.rs` and `crates/app/src/api/paper.rs` per `contracts/openapi.yaml`: handle `Target::Form` (`behaviour_slip` director-only, `request` office, 404 otherwise), add `page`, `sheet.layout`, `sheet.pages`, `sheet.replaced_by_number`, `sheet.replaced_on`, and optional `include_entry: true` (<= 3 DB round trips), and accept `from_photo` on `POST /paper/sheets/{id}/attendance` and `PUT /paper/sheets/{id}` (`crates/app/src/api/paper/memorisation.rs`)
- [x] T005 Add `page_size` and `printed_students` to `GET /paper/sheets/{sheetId}` in `crates/app/src/api/paper.rs` and `crates/app/src/api/paper/memorisation.rs` (061 `FR-050`, roster drift detection)
- [x] T006 Wire `specs/060-sheet-photo-reading/contracts/openapi.yaml` into `ios/ManbitnaAPI/sync-contracts.sh` (or update the matching paper contract module) and verify `--check`
- [x] T007 Add backend and negative access tests in `tests/access/tests/paper.rs` and `crates/app/tests/paper.rs`: foreign-school code → 404; teacher/guardian/student/finance → 404; admin scanning behaviour slip → 404; `Registers.from_photo` rejected without `sheet_id`, rejected before submit, frozen after submit; `ProgressRecords.from_photo` and `PaperSheetEvents.from_photo` constraints; guardian sees no `from_photo` or office confirmer; web source line renders correctly

## Phase 2: Layout Contract, Shared Fixtures & Copy (Slice 1)

**Goal**: lock printed `attendance` geometry to `contracts/layout_v1.json`, build fictional cross-platform
fixtures, and add Arabic/French/English strings.

- [x] T008 Pin `attendance` table top offset (`64mm`), fixed row heights (`9.2mm`), fixed column widths (`8mm`/`42mm`/equal day division), and `6.0mm` circles in `crates/app/templates/print/attendance.html`, copy `specs/060-sheet-photo-reading/contracts/layout_v1.json` to `android/app/src/main/assets/layout_v1.json` and `ios/Manbitna/Resources/layout_v1.json`, and add a Rust regression test asserting `attendance.html` matches `layout_v1.json` (`FR-006`, `FR-010`, 061 `FR-015`)
- [x] T009 Add fictional synthetic sheet fixtures and ground-truth JSON in `tests/fixtures/sheet-reading/` covering clean filled, rotated/upside-down/tilted, faint mark, double mark, underlined double mark (`FR-013`), folded/occluded rows (`FR-017`), dark/blurry frames (`FR-007`), two sheets in view, and multi-page sheets
- [x] T010 Add all `paper-photo-*` copy keys (idle prompt, progress, light/blur/distance hints, stop screens `p_doubt`/`p_replaced`/`p_layout`/`p_slip`/`p_nocam`, review labels, zoom sheet, fold message, pile queue, source line) in `locales/{ar,fr,en}.ftl`, run `cargo run -p i18n-export`, and run `cargo test -p i18n`

## Phase 3: On-Device OMR Engine & Unified Scanner (Slice 1 — US1, US4)

**Goal**: single «المسح» camera handles student cards unchanged, names and reads attendance sheets in one pass
without lining up, and handles every error state cleanly (`FR-001`–`FR-007`, `FR-009`, `FR-010`, `FR-016`,
`FR-018`, `FR-021`–`FR-023`, `SC-005`, `SC-007`, `SC-009`).

**Independent test**: `SheetReaderTest` and `SheetReaderTests` pass on `tests/fixtures/sheet-reading/` with
>= 99.5% agreement (`SC-007`); unified scanner routes card, sheet, slip, and error states without a mode switch.

- [x] T011 [P] [US1] Implement Android zero-dependency OMR engine and in-memory models (`SheetReading`, `PageReading`, `AnswerReading`, `Reading.canSend`, `Reading.rescanMerge`, `Reading.lifecycle` per `data-model.md`) following `contracts/omr-algorithm.md` and `layout_v1.json` under `android/app/src/main/java/com/manbitna/app/reading/`
- [x] T012 [P] [US1] Implement iPhone zero-dependency OMR engine and in-memory models (`SheetReading`, `PageReading`, `AnswerReading`, `Reading.canSend`, `Reading.rescanMerge`, `Reading.lifecycle` per `data-model.md`) following `contracts/omr-algorithm.md` and `layout_v1.json` under `ios/Manbitna/Pages/Reading/`
- [x] T013 [P] [US1] Add Android fixture & agreement unit tests in `android/app/src/test/java/com/manbitna/app/reading/SheetReaderTest.kt` (including `exceedsDoubtCutoff` `FR-016`, underline proposal `FR-013`, fold detection `FR-017`, two sheets in view, and buffer cleanup `FR-022`)
- [x] T014 [P] [US1] Add iPhone fixture & agreement unit tests in `ios/ManbitnaTests/Reading/SheetReaderTests.swift` mirroring T013 and verifying >= 99.5% parity with Android output (`SC-007`)
- [x] T015 [P] [US1] [US4] Update Android `CameraPreview.kt` and `CheckInScreen.kt` (under `android/app/src/main/java/com/manbitna/app/checkin/`) for unified «المسح»: idle single-line prompt (`FR-002`), instant `mbc1:` short-circuit (`SC-009`), Y-plane analysis alongside ML Kit QR, single-pass `resolve(include_entry=true)` (`FR-004`), green corner-found dots without alignment frame (`FR-006`), live progress + light/blur/distance messages (`FR-007`), multi-page strip (`FR-009`), teacher non-access check (`FR-023`), and stop screens (`p_doubt`, `p_replaced`, `p_layout`, `p_slip`, `p_nocam`) with manual entry always offered (`FR-005`, `FR-018`)
- [x] T016 [P] [US1] [US4] Update iPhone `CameraScanner.swift`, `CheckInView.swift`, and `ScanPages.swift` (under `ios/Manbitna/Pages/CheckIn/`) with full parity to T015, adding simultaneous `AVCaptureVideoDataOutput` Y-plane capture and iOS camera-permission instructions

## Phase 4: Attendance Photo Review, Zoom, Fold Recovery & Confirm (Slice 1 — US2)

**Goal**: settle doubtful and unread answers with paper crops, handle roster drift, confirm through the 061
review modal, and send with `from_photo = true` while guaranteeing zero persistence (`FR-011`–`FR-017`,
`FR-021`, `FR-022`, `FR-024`, `SC-002`, `SC-004`, `SC-006`).

**Independent test**: attendance review shows doubtful open first with crops, zoom strip opens on reason tap,
clear rows collapsed absent-first, re-scan merges only unread rows, and send stays blocked until settled.

- [x] T017 [P] [US2] Build Android attendance photo review, result overlay (`p_done`), doubtful-first expansion with paper circle crops (`FR-012`, `FR-014`), 3-row zoom strip (`p_zoom`, `FR-015`), fold recovery + re-scan merge (`p_fold`, `Reading.rescanMerge`), roster drift rows (ignore departed, ask for joined), blocking send (`Reading.canSend`), and `from_photo = true` submission in `android/app/src/main/java/com/manbitna/app/paper/PaperScreen.kt` and `android/app/src/main/java/com/manbitna/app/reading/`
- [x] T018 [P] [US2] Build iPhone attendance photo review, result overlay (`p_done`), doubtful-first expansion with paper circle crops (`FR-012`, `FR-014`), 3-row zoom strip (`p_zoom`, `FR-015`), fold recovery + re-scan merge (`p_fold`, `Reading.rescanMerge`), roster drift rows, blocking send (`Reading.canSend`), and `from_photo = true` submission in `ios/Manbitna/Pages/Paper/PaperPages.swift` and `ios/Manbitna/Pages/Reading/`
- [x] T019 [P] [US2] Add privacy/lifecycle tests (`SC-006`, `FR-021`, `FR-022`) on Android and iPhone verifying `SheetReading` clears on save, drop, sheet switch, backgrounding, and close, with zero image files created in app storage and zero image/mark data in Sentry payloads

## Phase 5: Check-in Pile Reading & Confirmation Queue (Slice 1 — US5)

**Goal**: in «استلام الأوراق», full-page sheets check in and read in one go; code-only sheets check in only;
confirm sheets sequentially from the in-memory `PileQueue` (`FR-019`, `FR-020`, `FR-022`).

**Independent test**: scan 2 full sheets and 1 code-only sheet in check-in, confirm queue counts, save one
sheet, and verify closing the app clears unconfirmed readings while keeping sheets checked in.

- [x] T020 [P] [US5] Implement in-memory `PileQueue` (`data-model.md`), combined check-in + read camera (`p_pile`), confirmation queue (`p_queue`), per-sheet sequential save + next (`p_sent`), and app-close clearing (`Reading.lifecycle`) in Android `android/app/src/main/java/com/manbitna/app/paper/PaperScreen.kt` and `reading/`
- [x] T021 [P] [US5] Implement in-memory `PileQueue` (`data-model.md`), combined check-in + read camera (`p_pile`), confirmation queue (`p_queue`), per-sheet sequential save + next (`p_sent`), and app-close clearing (`Reading.lifecycle`) in iPhone `ios/Manbitna/Pages/Paper/PaperPages.swift` and `Reading/`

## Phase 6: Slice 1 Demo, Parity, Checks & FR-027 Validation Gate

- [x] T022 Extend `tools/seed/src/demo/paper.rs` and `tools/seed/src/demo/attendance.rs` with printable `layout = 1` sheets and one submitted register with `Registers.from_photo = true` (`FR-026`); verify `cargo test -p access-tests --test access -- demo_template::`
- [x] T023 Update `tools/tokens/src/parity.rs` for the new reading/review screens if needed and run `cargo run -p tokens -- parity`
- [x] T024 Run all automated Slice 1 checks in `specs/060-sheet-photo-reading/quickstart.md` (steps 1–4)
- [x] T025 Add a local CLI/test runner flag accepting an external directory path (never committed) to evaluate >= 100 real teacher-filled sheets (`FR-027`) for `SC-001`, `SC-003`, `SC-005`, `SC-007`, and `FR-016` before real-school rollout

## Phase 7: Recitation & Start Sheet Reading (Slice 2 — US3 Part 1)

**Goal**: read circles on recitation and start sheets while displaying handwritten passage/surah/verse crops
beside empty input fields (`FR-008`, `FR-011`–`FR-018`, `FR-024`, `FR-025`).

- [x] T026 Pin `recitation` and `start` CSS geometry in `crates/app/templates/print/attendance.html` to match `contracts/layout_v1.json` (confirming `start` row height/circle size before printing begins; bump `LAYOUT` only if already printed) and add synthetic recitation/start fixtures in `tests/fixtures/sheet-reading/`
- [x] T027 [P] [US3] Implement Android recitation and start sheet readers, handwriting cell crop extraction (`PageReading.handwritingCrops`), review screens (`p_read_rec`, `p_read_start`), and `from_photo = true` on `PUT /paper/sheets/{id}` in `android/app/src/main/java/com/manbitna/app/reading/` and `paper/PaperMemoScreen.kt`
- [x] T028 [P] [US3] Implement iPhone recitation and start sheet readers, handwriting cell crop extraction (`PageReading.handwritingCrops`), review screens (`p_read_rec`, `p_read_start`), and `from_photo = true` on `PUT /paper/sheets/{id}` in `ios/Manbitna/Pages/Reading/` and `Paper/PaperMemo.swift`
- [x] T029 [US3] Add recitation/start fixture tests (Android JUnit + iOS XCTest) verifying word/unit circles are read accurately and handwritten fields are always empty with crops attached (`FR-008`)

## Phase 8: Exercises, End-of-Term & Availability (Slice 3 — US3 Part 2, Blocked on 061 Phase 5)

**Goal**: extend reading to the remaining three sheets once 061 Phase 5 ships (`FR-008`, `FR-011`–`FR-018`,
`FR-024`, `FR-025`).

- [ ] T030 [US3] Add `exercises`, `term`, and `availability` geometry sections to `specs/060-sheet-photo-reading/contracts/layout_v1.json`, mirror to Android/iOS assets, pin matching print CSS, and add synthetic fixtures in `tests/fixtures/sheet-reading/`
- [ ] T031 [P] [US3] Implement Android readers and review screens (`p_read_ex`, `p_read_term`, `p_read_av`) with handwriting crop boxes and `from_photo = true` save
- [ ] T032 [P] [US3] Implement iPhone readers and review screens (`p_read_ex`, `p_read_term`, `p_read_av`) with handwriting crop boxes and `from_photo = true` save
- [ ] T033 [US3] Add fixture and parity tests covering exercises, end-of-term, and availability

## Dependencies

- Phase 1 and Phase 2 precede Phases 3–5.
- Phase 3 precedes Phase 4; Phase 4 precedes Phase 5.
- Phase 6 completes Slice 1 and gates real-school rollout on `FR-027`.
- Phase 7 (Slice 2) depends on Phase 3 and existing 061 Phase 4.
- Phase 8 (Slice 3) depends on Phase 7 and 061 Phase 5.
- Within every phase, Android and iPhone tasks marked `[P]` can run in parallel.

## Not tasks an agent can do

- Collecting and running the `FR-027` trial on >= 100 real teacher-filled sheets outside the repository (Law
  18-07 gate).
- Measuring `SC-005` (<= 3 s) and `SC-004` (< 30 s) on the oldest physical Android and iPhone models.
- Arabic-speaking school user review of new copy and first-time usability check (`SC-008`).
