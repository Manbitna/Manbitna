# Implementation Plan: Read a sheet from a photo

**Branch**: `060-sheet-photo-reading` | **Date**: `2026-12-30` | **Spec**: [spec.md](spec.md)

**Scope**: the whole spec across three slices. Slice 1 covers the unified scanner, attendance reading, error
recovery and check-in pile (US1, US2, US4, US5). Slice 2 adds recitation and start sheet reading (US3 part 1).
Slice 3 adds exercises, end-of-term and availability reading once 061 Phase 5 lands (US3 part 2). The real-sheet
trial (FR-027) runs as a validation gate after Slice 1 and before real-school rollout (founder decision,
2026-12-30).

## Summary

The office opens «المسح» and points the phone at a student card or a printed 061 sheet. Student cards follow
the existing 020 path with no extra delay. For a sheet, the phone reads the signed QR link, asks the server to
resolve the sheet and its frozen `content` in one call, detects the four black corner marks on device, warps
the luma plane to canonical A4 coordinates from `contracts/layout_v1.json`, and classifies each circle with
one shared deterministic algorithm (`contracts/omr-algorithm.md`). Nothing is uploaded or persisted; all
answers are proposed inside the review screen and confirmed before saving under 061 rules. One migration
(`migrations/0143_sheet_photo_reading.sql`) records `from_photo` for office provenance.

## Technical Context

**Language/Version**: Rust (Cloudflare Workers, Askama, htmx), Kotlin (Jetpack Compose, CameraX), Swift
(SwiftUI, AVFoundation)

**Primary Dependencies**: none new. Reuses existing CameraX + unbundled ML Kit Barcode on Android,
AVFoundation on iOS, and 061's QR/paper backend.

**Storage**: Postgres on Neon (`migrations/0143_sheet_photo_reading.sql`). On phones, readings and image crops
are strictly in-memory (`data-model.md`).

**Testing**: `domain`, `access-tests`, `app` tests, Android JUnit (`SheetReaderTest`) and Robolectric, iOS
XCTest (`SheetReaderTests`) and UI tests, `i18n`, `tokens -- parity`, and shared synthetic fixtures in
`tests/fixtures/sheet-reading/`

**Target Platform**: Android and iPhone (reading and unified scanner); web (office-only source line and
existing manual entry)

**Performance Goals**: `SC-004` (16-pupil attendance < 30 s end to end), `SC-005` (sheet named and read
within 3 s on oldest supported phones), `SC-009` (student card scans no slower than before)

**Constraints**: Workers Free limits (10 ms CPU, 50 subrequests; `resolve` with `include_entry` <= 3 DB
round trips); app downloads stay under 15 MB (zero CV/ML SDKs); zero photo persistence or network upload
(`FR-021`, `FR-022`); cross-platform clear-answer agreement >= 99.5% (`SC-007`)

**Scale/Scope**: A4 portrait (`attendance`, 20 rows/page) and landscape (`recitation` 12 rows/page, `start`
20 rows/page) in `layout = 1`; multi-page sheets supported page by page

## Constitution Check

| Principle | How | Result |
|---|---|---|
| I Arabic first | copy in `locales/{ar,fr,en}.ftl`; RTL approved mockups; Arabic school review before rollout | pass |
| II One tenant | `from_photo` lives on existing RLS-protected tables; `resolve` rejects foreign-school QR MACs with 404 | pass |
| III Verified access | `ManagePaper` required on `resolve`/save; `DirectBehaviourNotes` required for slip form codes; teachers without `ManagePaper` learn nothing about sheets; re-checked on save | pass |
| IV History | `from_photo` frozen after register submission by `app.registers_guard()`; audit records `from_photo` on `paper_entered` | pass |
| V Money | not touched | n/a |
| VI Per school | school digits, dates, and `dir="rtl"`/`ltr` honoured; `layout_v1.json` handles corner anchors | pass |
| VII Phone first | Android and iPhone ship together with matching screens, words and algorithm (`FR-025`, 017 FR-003). Notifications: none new; families alerted strictly under 061 rules (`FR-026`) | pass |
| VIII Simplicity | zero new dependencies; one deterministic luma-plane OMR pipeline; MCP (026) unchanged | pass |
| Workers limits | `resolve` optional `include_entry` keeps reading to 1 HTTP request and <= 3 DB round trips | pass |
| Privacy | all reading runs on device; no photo/crop leaves the phone, touches storage, or enters Sentry (`FR-021`, `FR-022`); `from_photo` hidden from families (`FR-024`) | pass |

Re-checked after Phase 1 design: unchanged.

Required negative tests:
- another school's sheet code on `resolve` answers 404;
- teacher without `ManagePaper` scanning a sheet learns nothing (client treats as unknown code, server answers 404);
- guardian, student, and finance officer calling `resolve` or saving with `from_photo` answer 404;
- administrator scanning a behaviour slip code answers 404 (director allowed);
- replaced sheet shows `p_replaced` and reads nothing;
- layout newer than app (`layout > 1`) shows `p_layout` and refuses reading;
- unconfirmed doubtful or unread answer blocks sending (`Reading.canSend`);
- uncrossed "register taken" row blocks sending (`061 FR-019`);
- guardian reading a register or progress record receives no `sheet_id`, `sheet_number`, `from_photo`, or office confirmer name;
- after save, drop, backgrounding, or close, no sheet image exists in app files/cache dirs and no image/mark leaks into Sentry.

## Project Structure

```text
specs/060-sheet-photo-reading/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── tasks.md
└── contracts/
    ├── openapi.yaml
    ├── layout_v1.json
    └── omr-algorithm.md

migrations/0143_sheet_photo_reading.sql
crates/db/src/{registers,paper,progress/mod}.rs
crates/app/src/paper/{mod,code,recitation}.rs
crates/app/src/api/paper.rs
crates/app/src/api/paper/memorisation.rs
crates/app/src/web/office/attendance/registers.rs
crates/app/templates/attendance/office/register_office.html
crates/app/templates/print/attendance.html
locales/{ar,fr,en}.ftl
tools/seed/src/demo/{paper,attendance}.rs
tools/tokens/src/parity.rs
tests/access/tests/paper.rs
crates/app/tests/paper.rs
tests/fixtures/sheet-reading/                   # fictional synthetic images + ground truth JSON
android/app/src/main/assets/layout_v1.json
android/app/src/main/java/com/manbitna/app/
├── reading/                                    # OMR engine, layout loader, in-memory Reading & PileQueue
├── checkin/{CameraPreview,CheckInScreen}.kt
└── paper/{PaperScreen,PaperMemoScreen}.kt
android/app/src/test/java/com/manbitna/app/reading/SheetReaderTest.kt
ios/ManbitnaAPI/sync-contracts.sh               # adds Reading060/openapi or updates Paper contract
ios/Manbitna/Resources/layout_v1.json
ios/Manbitna/Pages/
├── Reading/                                    # OMR engine, layout loader, in-memory Reading & PileQueue
├── CheckIn/{CameraScanner,CheckInView,ScanPages}.swift
└── Paper/{PaperPages,PaperMemo}.swift
ios/ManbitnaTests/Reading/SheetReaderTests.swift
```

**Structure Decision**: keeps existing crate and app layout. Both phones carry a dedicated `reading`/`Reading`
package mirroring `contracts/omr-algorithm.md` and bundling the identical `layout_v1.json`.

## Slices

Each slice ships web (where touched), Android, and iPhone together (017 FR-003).

1. **Slice 1 — Unified scanner, attendance, errors, and pile (US1, US2, US4, US5)**:
   - Backend migration `0143_sheet_photo_reading.sql`, `from_photo` plumbing, office-only web source line,
     extended `resolve` (`include_entry`, `layout`, `page`, `pages`, replacement metadata, `Target::Form`).
   - Pinned `attendance.html` CSS geometry + `6 mm` circles matching `layout_v1.json` with a Rust regression
     test.
   - Shared synthetic fixture suite (`tests/fixtures/sheet-reading/`).
   - Zero-dependency OMR engine on Android and iOS.
   - Unified «المسح» scanner, stop screens (`p_doubt`, `p_replaced`, `p_layout`, `p_slip`, `p_nocam`),
     multi-page tracking, attendance review (`p_read`, `p_zoom`, `p_fold`), roster drift handling, 061 review
     confirmation, and «استلام الأوراق» pile reading (`p_pile`, `p_queue`, `p_sent`).
   - Demo data, i18n, parity rows, privacy/disk/Sentry verification.
2. **Validation gate — FR-027 real-sheet trial**:
   - After Slice 1 is built and before any real-school rollout, run the standalone reader harness locally on
     at least 100 sheets filled by real teachers (outside the repo, Law 18-07 gate). Confirm or adjust
     `SC-001`, `SC-003`, `SC-005`, `SC-007`, and the `FR-016` cutoff; amend `spec.md` if any threshold
     changes.
3. **Slice 2 — Recitation and start sheets (US3 part 1)**:
   - Pin `recitation` and `start` table CSS in `attendance.html` to match `layout_v1.json` (and update
     `start` row height / circle diameter before printing if needed).
   - Add recitation and start readers + handwriting cell crops beside empty input fields (`p_read_rec`,
     `p_read_start`), passing `from_photo = true` on `PUT /paper/sheets/{id}`.
4. **Slice 3 — Exercises, end-of-term, and availability (US3 part 2, blocked on 061 Phase 5)**:
   - Once 061 Phase 5 ships those three sheets, add their `layout_v1.json` sections, fixtures, and
     Android/iOS readers + review screens (`p_read_ex`, `p_read_term`, `p_read_av`).

## Where each requirement is built

| Slice | Requirements |
|---|---|
| Slice 1 | FR-001 to FR-007, FR-009 to FR-026 (attendance, scanner, errors, pile, privacy, access, source line, demo, no MCP/notifications) |
| FR-027 gate | FR-027 (post-Slice-1 trial before real-school rollout) |
| Slice 2 | FR-008, FR-011 to FR-018, FR-021 to FR-025 for recitation and start sheets |
| Slice 3 | FR-008, FR-011 to FR-018, FR-021 to FR-025 for exercises, end-of-term and availability (after 061 Phase 5) |

## Risks

- **Print CSS drift vs `layout_v1.json`**: mitigated by pinning mm heights/offsets in `attendance.html` and a
  Rust test that checks the template constants against `layout_v1.json`.
- **Threshold sensitivity on real paper/pens**: cheap printers, faint pencils, or photocopies may shift fill
  ratios or underline runs. Mitigated by running the post-Slice-1 `FR-027` 100-sheet trial before rollout.
- **Low-end phone frame latency (`SC-005`)**: downsampling to 640 px and keeping ML Kit / `AVCaptureMetadataOutput`
  barcode decoding fast avoids blocking camera preview. Single-frame fallback handles devices > 400 ms/frame.
- **YUV stride/rotation differences between Android and iOS**: mitigated by normalizing luma extraction before
  step 2 and asserting >= 99.5% agreement on the same rotated fixture images (`SC-007`).
- **Start sheet print geometry**: `attendance.html` currently uses compact rows for 20 pupils on landscape
  A4; verify exact height and circle diameter before Slice 2 freezes `start` geometry.
- **Slice 3 dependency**: exercises, end-of-term, and availability cannot start until 061 Phase 5 is built.

## Complexity Tracking

None.
