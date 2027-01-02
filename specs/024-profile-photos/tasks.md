# Tasks — School profile photos

**Input**: [Specification](spec.md), [plan](plan.md), [data model](data-model.md), [contracts](contracts/).

## Phase 1 — Setup

- [x] T001 [P] Provision and render the private environment binding in `infra/modules/cloudflare/`, `tools/deploy/`, and `wrangler.dev.jsonc`. (FR-007)
- [x] T002 Wire independent Worker and devserver storage using `crates/app/src/services.rs`, `crates/worker/src/runtime.rs`, `crates/devserver/src/main.rs`, and application fixtures. (FR-007)

## Phase 2 — Foundations

- [x] T003 Add the tenant-scoped append-only revision migration and typed DB access in `migrations/` and `crates/db/src/profile_photos.rs` for the [Portrait revision](data-model.md#portrait-revision) fields. (FR-004, FR-007)
- [x] T004 Implement bounded JPEG validation, permission checks, mutations and private delivery in `crates/app/src/profile_photos.rs` and the API and web routers. (FR-003–FR-005, FR-007)
- [ ] T005 Exercise unauthenticated, unrelated, expired cover, payer-only, wrong-role, second-school, concurrent change and audit cases in `tests/access/tests/profile_photos.rs` and register it in `tests/access/tests/main.rs`. (FR-004, FR-005, FR-007, SC-002, SC-004)

## Phase 3 — User Story 1

- [x] T006 [US1] Render and edit portraits in the school web profile and relevant student, family and staff templates under `crates/app/templates/`, with shared strings in `locales/`. (FR-001, FR-003, FR-008)
- [x] T007 [US1] Render and edit portraits on Android and iPhone using scoped API responses and system photo pickers in `android/app/` and `ios/Manbitna/`. Update `design/` parity where applicable. (FR-001, FR-003, FR-008)

## Phase 4 — User Story 2

- [x] T008 [US2] Add optional photo to student enrolment, staff creation and admin invitations in `crates/app/src/web/`, `crates/app/src/api/`, `crates/app/templates/` and `static/`. Preserve prior photos on omitted input and dispatch only committed invitations. (FR-002, FR-003, FR-005, SC-001)
- [ ] T009 [US2] Add optional portrait selection to the Android and iPhone equivalents in `android/app/` and `ios/Manbitna/`. Cover present and absent photos in create and invitation tests. (FR-002, FR-008, SC-001)

## Phase 5 — User Story 3

- [ ] T010 [US3] Render photo-equipped print batches in `crates/app/src/web/students/directory.rs`, `crates/app/templates/directory_print.html` and `static/css/student-cards.css`. Check the mixed batch in `tests/e2e/`. (FR-006, SC-003)
- [x] T011 [US3] Include the photo in the own-card API and the Android and iPhone card views in `crates/app/src/api/check_in.rs`, `android/app/` and `ios/Manbitna/`. (FR-006, FR-008, SC-003)

## Phase 6 — Demo and release validation

- [ ] T012 Add fictional pictured people and storage lifecycle coverage in `tools/seed/src/demo/` and `tests/access/tests/demo_template.rs`. (FR-007, FR-009)
- [ ] T013 Run the acceptance, Arabic RTL, parity and budget checks in `specs/024-profile-photos/quickstart.md` and record results. (FR-001–FR-009, SC-001–SC-004)

## Dependencies

T001–T005 form the foundation. The profile, creation and card stories may be exercised independently after it. T012 and T013 cover the combined result.

## Phase 7 — The portrait is the control (FR-010, added 2026-12-24)

- [x] T014 Make the portrait open the picker, or offer change and remove, in `android/app/src/main/java/com/manbitna/app/ui/components/ProfilePhoto.kt` and `ios/Manbitna/UI/Components/ProfilePhoto.swift`, on student and staff records and in the enrolment, staff and invitation forms. (FR-010)
- [ ] T015 Check picking, saving and removing on both apps, records and forms. (FR-003, FR-010)

## Phase 8 — Camera capture for portraits (FR-011, added 2027-01-02)

- [x] T016 Add camera capture and error localization keys in `locales/{ar,fr,en}.ftl` and regenerate exports with `cargo run -p i18n-export`. (FR-008, FR-011)
- [x] T017 Offer camera capture alongside library selection in `crates/app/templates/components/profile_photo.html`, `static/js/profile-photo.js`, and reuse existing `.cluster` CSS without adding rules to `static/css/components/content.css`. (FR-011)
- [x] T018 Register `FileProvider` in `android/app/src/main/AndroidManifest.xml` and `android/app/src/main/res/xml/file_paths.xml`, add camera capture to `android/app/src/main/java/com/manbitna/app/ui/components/ProfilePhoto.kt`, and add `ProfilePhotoTest.kt`. (FR-010, FR-011)
- [x] T019 Update `NSCameraUsageDescription` in `ios/Manbitna/Info.plist`, add camera capture to `ios/Manbitna/UI/Components/ProfilePhoto.swift`, and add orientation/resize tests in `ios/ManbitnaTests/UI/ProfilePhotoTests.swift`. (FR-010, FR-011)
- [ ] T020 Run full verification checks (remaining: iOS `xcodebuild test` once unrelated `Changes066` OpenAPI 409 response is fixed, DB-backed Rust tests with `DATABASE_URL_OWNER`, and minified JS budget with `esbuild`). (FR-011)
