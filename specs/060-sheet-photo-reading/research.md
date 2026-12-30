# Research: Read a sheet from a photo

Paths are under `crates/` unless they start elsewhere. Feature 060 builds on the sheets, codes and entry
screens of [061](../061-paper-teachers/spec.md). All reading happens on the phone; no image leaves the device
or is written to storage (FR-021, FR-022).

## R1. Recording that a record came from a photo reading (FR-024)

The office needs to see whether a submitted register or progress record was entered by hand or read from a
photo and confirmed. Families see only the teacher's name (061 FR-018).

**Decision**: Add migration `migrations/0143_sheet_photo_reading.sql` (the next free slot after
`0142_paper_note_signature.sql`). Add `from_photo boolean NOT NULL DEFAULT false` with
`CHECK (NOT from_photo OR sheet_id IS NOT NULL)` to `registers`, `progress_lessons`, `progress_practice`,
`progress_exercises`, `progress_handins`, `progress_notes`, `progress_goals`, and `progress_preferences`.
Add `from_photo boolean NOT NULL DEFAULT false` with `CHECK (NOT from_photo OR kind = 'entered')` to
`paper_sheet_events`. Extend `GRANT UPDATE (sheet_id, quiet, from_photo) ON registers TO manbitna_app` and
replace `app.registers_guard()` so `from_photo` is frozen once `status = 'submitted'` and disallowed before
submission (`status = 'submitted' OR (sheet_id IS NULL AND NOT quiet AND NOT from_photo)`). No new `app.*`
callable function is added.

On the web office register page (`crates/db/src/registers.rs`,
`crates/app/src/web/office/attendance/registers.rs`,
`crates/app/templates/attendance/office/register_office.html`), extend `SheetSource` and `OfficeRegisterView`
with `sheet_number` and `from_photo` to render the source line beside the confirmer's name:
`ورقة {number} · أدخلتها {name}` for manual entry and `ورقة {number} · قُرئت من صورة وأكّدتها {name}` for photo
reading (matching `design/mockups/060-sheet-photo-reading/build.py`). Family and guardian queries never select
`sheet_id`, `sheet_number`, or `from_photo`. `paper_entered` audit entries include `from_photo` (boolean, no
personal data).

**Rationale**: Reuses the existing `sheet_id` provenance design (061 R1), preserves append-only/frozen history
(Constitution IV), and keeps family responses unchanged.

**Alternatives**: Storing reading source only on `paper_sheet_events` (breaks the single-row provenance read
on a register and allows mixed manual/photo entries on the same sheet to lose attribution); a text enum
instead of boolean (adds values nobody uses today).

## R2. Extending `POST /paper/sheets/resolve` for single-pass reading (FR-004, FR-010, FR-018, SC-005)

`crates/app/src/paper/code.rs` already signs both `Target::Sheet { id, layout, page }` and
`Target::Form { staff, form }`, and embeds the school ID in the MAC. However, `crates/app/src/paper/mod.rs`
(`resolve`) currently returns `None` for `Target::Form`, and `POST /paper/sheets/resolve` omits `layout`,
`page`, `pages`, `replaced_by_number`, and `replaced_on`.

**Decision**: Keep `POST /paper/sheets/resolve` backward compatible and add:
- response fields `page` (1-indexed page decoded from the QR), `sheet.layout`, `sheet.pages`,
  `sheet.replaced_by_number`, and `sheet.replaced_on`;
- `Target::Form` handling returning `form: { kind, staff_id, teacher }` (`behaviour_slip` for director only
  per 061 FR-035; `request` for director and administrator; an administrator scanning a behaviour slip receives
  404; a teacher who has left returns `staff_id: null`);
- optional request field `include_entry: true`, which returns the `SheetEntry` payload in the same response
  (at most 3 DB round trips total) so the phone needs one network call instead of two while reading.

**Rationale**: Meets `SC-005` (≤ 3 seconds end to end on slow phones and mobile links) while keeping the
Workers budget low. Returning 404 for unauthorized callers and foreign-school codes satisfies `FR-023`.

**Alternatives**: Two sequential round trips (`resolve`, then `GET /paper/sheets/{id}`) — adds avoidable
latency over intermittent mobile connections; decoding the sheet ID offline without calling the server —
cannot verify school scoping, authorization, replacement state, or frozen `content`.

## R3. Locked printed geometry contract (`layout = 1`, FR-006, FR-010, SC-007)

`crates/app/templates/print/attendance.html` currently prints four 5 mm black corner marks inset 5 mm from
each edge on A4 (`210 × 297 mm` portrait for attendance, `297 × 210 mm` landscape for recitation and start),
so mark centers sit at `7.5 mm` from the edges. However, the header has variable vertical height if text wraps,
and circles (`.o`) are `5.4 mm` instead of the `6.0 mm` minimum specified in 061 FR-015.

**Decision**: Lock `layout = 1` coordinates in
[`contracts/layout_v1.json`](contracts/layout_v1.json), mirrored into Android assets and iOS bundle
resources. Update `crates/app/templates/print/attendance.html` to pin the table top offset in millimeters, fix
row heights (`9.2 mm` portrait, `9.6 mm` landscape), widen `.o` to `6.0 mm`, and fix column widths (`8 mm`
number, `42 mm` name on the inline-start/right edge in RTL, equal division for `1..7` day columns with 3
sub-columns per day). Add a Rust test asserting the CSS geometry matches `layout_v1.json`. Any future move of
a circle or corner mark increments `domain::paper::LAYOUT`.

Note on QR corner: `print/base.html` renders `dir="rtl"` by default, and `print/doc.css` places `.meta`
(holding the QR `<img>`) with `margin-inline-start: auto`, putting the QR in the **top-left corner** of the
upright Arabic page (`c1`). `layout_v1.json` records `qr_corner: "top_left"` for RTL.

**Rationale**: Zero-OCR reading depends on exact agreement between the printed sheet and the phone's warp
coordinates. Pinning the geometry before Slice 1 ships prevents drift while `LAYOUT` is still `1`.

**Alternatives**: Detecting grid lines dynamically on every frame — slower, fragile on faint prints or folds,
and harder to keep identical between Android and iOS.

## R4. Zero-dependency deterministic on-device OMR engine (FR-006, FR-008, FR-012, FR-013, FR-021, FR-025, SC-005, SC-007)

Constitution VIII and the 15 MB download budget on Android and iPhone exclude OpenCV, TFLite, CoreML, and ONNX
bundles. Because the QR identifies the sheet and `layout_v1.json` specifies every circle position, no OCR or
text recognition is required.

**Decision**: Implement one deterministic luma-plane CV pipeline in both Kotlin (Android: CameraX
`ImageAnalysis` `YUV_420_888` Y-plane alongside the existing unbundled ML Kit barcode scanner) and Swift
(iPhone: `AVCaptureSession` with simultaneous `AVCaptureMetadataOutput` and `AVCaptureVideoDataOutput`
Y-plane). Exact parameters and thresholds live in
[`contracts/omr-algorithm.md`](contracts/omr-algorithm.md): brightness and Laplacian sharpness gates,
640 px Bradley-Roth adaptive threshold, square corner-mark blob detection, convex A4 quad check (refusing
frames with two or more valid quads), QR-corner orientation (`0°/90°/180°/270°`), 8×8 DLT homography warp to
`4 px/mm` (`840 × 1188` portrait, `1188 × 840` landscape), row-level fold/occlusion check, interior-disc ink
ratio versus local annulus background, horizontal underline detector (`FR-013`), and the `> 25%` doubtful
cutoff (`FR-016`).

**Rationale**: Adds zero binary bloat, works identically on Android and iOS to satisfy `SC-007` (≥ 99.5%
agreement), and guarantees offline on-device execution (`FR-021`).

**Alternatives**:
- OpenCV — adds roughly 12–18 MB per app, breaking the 15 MB limit.
- Apple Vision `VNDetectRectanglesRequest` — only available on iOS and behaves differently from Android,
  risking divergence against `SC-007`.
- Server/cloud reading — violates `FR-021` and adds bandwidth cost on slow connections.

## R5. Privacy, zero persistence, and crash-report scrubbing (FR-021, FR-022, SC-006)

**Decision**: Release full camera frames and warped bitmaps immediately after cropping small in-memory images
(`40 × 40 px` circle crops, 3-row zoom strips, handwriting cell crops). Store `SheetReading` and `PileQueue`
only in in-memory ViewModel (Android) and `@Observable` model (iPhone) state. Never write them to Room,
DataStore, UserDefaults, temporary/cache files, `SavedStateHandle`, or Sentry breadcrumbs/attachments. Clear
all buffers and readings on save, drop, switching sheets, navigating away, or entering background/termination.

**Rationale**: Satisfies `FR-021`, `FR-022`, and `SC-006` without relying on manual cleanup jobs. Also prevents
student marks or images from leaking into crash reports (Constitution Observability).

**Alternatives**: Caching unconfirmed readings on disk across app restarts — explicitly rejected by the founder
in mockup round 3 and `FR-022`.

## R6. Shared synthetic fixture suite and FR-027 trial harness (FR-025, FR-027, SC-001, SC-003, SC-007)

**Decision**: Build a fictional synthetic fixture generator and static fixture set in
`tests/fixtures/sheet-reading/` covering clean filled sheets, rotated/upside-down/tilted frames, faint marks,
double marks, underlined double marks, folded/occluded rows, dark and blurry frames, two sheets in view, and
multi-page sheets, each paired with a ground-truth JSON file. Android JUnit (`SheetReaderTest`) and iOS XCTest
(`SheetReaderTests`) both run against this same folder in CI and assert accuracy and cross-platform agreement
(`SC-007` ≥ 99.5%). The same reader code accepts a local directory path outside the repository so the
post-Slice-1 trial on 100 real teacher-filled sheets (`FR-027`) runs locally without real data entering git.

**Rationale**: Catches platform drift in every pull request while respecting the fictional-data-only rule.

**Alternatives**: Separate platform-specific test images — hides divergence between Kotlin and Swift.

## R7. Unified scanner and access boundary (FR-001–FR-005, FR-018, FR-023, SC-009)

**Decision**: Route decoded QR payloads immediately:
- `mbc1:` student cards go straight to existing 020 check-in before any OMR or corner-mark work runs (`SC-009`).
- `/p/` links go to `POST /paper/sheets/resolve` only when the caller holds `ManagePaper` (`paper != null`).
  For teachers without `ManagePaper`, the scanner keeps the existing student-card-only copy and treats `/p/`
  links as unknown codes (`FR-023`, US1 scenario 5).
- For office callers, the idle scanner shows only the camera and one line
  (`وجّه الكاميرا إلى بطاقة طالب أو ورقة`, `FR-002`). Stop screens handle `p_doubt`, `p_replaced`, `p_layout`,
  `p_slip`, and `p_nocam` (with platform-specific settings instructions).

**Rationale**: Preserves 020 card scan speed and enforces strict negative access boundaries on both client and
server.

**Alternatives**: Mode switcher tabs (card vs sheet) — rejected in mockup round 1 (`FR-001`).

## R8. Attendance review, roster drift, and check-in pile (US2, US5, FR-011–FR-020)

**Decision**: Build the attendance review matching approved mockups `p_read`, `p_zoom`, and `p_fold`:
- Unread/folded rows appear first with re-scan merge (`Reading.rescanMerge`) filling only unread rows and
  keeping settled answers (`FR-017`).
- Doubtful rows appear expanded with per-circle paper crops and a tappable reason that opens the 3-row zoom
  strip (`FR-014`, `FR-015`). Double marks with an underline propose the underlined option while still
  requiring confirmation (`FR-013`).
- Clear rows appear collapsed, ordered absent, late, excused, then present (`FR-014`), and expand on tap to
  change.
- Roster drift: compare `printed_students` against `sessions[].students`. Pupils who left after printing are
  ignored; pupils who joined after printing appear for manual selection.
- Send stays blocked until all doubtful/unread answers are settled and the 061 review modal confirms `taken`
  (`FR-011`, `FR-012`).
- In check-in («استلام الأوراق», `US5`), QR-only scans call `POST /paper/check-in`; full-page steady frames
  call check-in and read the page into the in-memory `PileQueue` (`p_pile`, `p_queue`, per-sheet review,
  `p_sent`).

**Rationale**: Matches approved round-3 mockups directly and keeps all 061 server validations intact.

**Alternatives**: Auto-submitting clear sheets without review — forbidden by `FR-011` and `SC-002`.

## R9. Slices 2 & 3, demo data, notifications, and MCP (FR-025, FR-026)

**Decision**:
- **Slice 2** (after Slice 1, using existing 061 Phase 4): recitation and start sheet reading. Circles are
  read (owed all/half, word grades, repetitions, learning unit). Handwritten passage, surah, and verse boxes
  are cropped and shown beside empty input fields, never guessed (`FR-008`).
- **Slice 3** (gated on 061 Phase 5 landing): exercises, end-of-term, and availability layout specs and
  readers (`p_read_ex`, `p_read_term`, `p_read_av`).
- **Notifications**: none added. Families are alerted only when a confirmed sheet is saved, under 061 rules.
- **MCP (026)**: no new tools (`FR-026`).
- **Demo data**: extend `tools/seed/src/demo/paper.rs` and `attendance.rs` so the demo school has printable
  sheets plus one submitted register with `from_photo = true`, letting reviewers inspect the web source line.

**Rationale**: Delivers daily attendance reading first without waiting on 061 Phase 5.
