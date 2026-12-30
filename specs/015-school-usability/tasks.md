# Tasks: Reliable school workflows

## Setup and contracts

- [x] T001 Record the accepted requirements and existing feature boundaries in `spec.md`, `plan.md` and `contracts/behavior.md`.

## US1: Register delivery and correction

- [x] T002 [P] [US1] Fix FR-001, FR-024, FR-025 and web FR-036 in `static/js/register.js`, `crates/app/src/web/teacher/attendance/registers.rs` and register templates. Test incomplete offline submit/retry, receipt states, read-only counts and intentional corrections.

## US2: Android school workflows

- [x] T003 [P] [US2] Implement FR-030, FR-031 and the durable mark part of FR-038 in `android/app/src/main/java/com/manbitna/app/attendance/`, `api/`, `auth/` and `context/`. Exercise authorized offline restart, failure, replay, and sign-out isolation.
- [x] T004 [P] [US2] Implement FR-032 and navigation FR-038 in `android/app/src/main/java/com/manbitna/app/MainActivity.kt`, `home/RoleShell.kt` and feature navigation. Inventory and route the built screens with role-specific entry points and test real navigation and Back.
- [x] T005 [P] [US2] Implement Android FR-004, FR-033, FR-034, FR-035, FR-036, FR-037, FR-039, FR-040 and FR-041 in the Android `family`, `home`, `schedule`, `attendance`, `inbox`, `admin` and `auth` screens. Verify local language/digits, large text, correct pupil, actual sessions and enquiry destination.

## US3: Office and family work

- [x] T006 [P] [US3] Implement FR-003, FR-013, FR-015, FR-026, FR-027, FR-028, FR-029 in `crates/app/src/web/`, `crates/db/src/inbox/` and attendance/inbox templates. Verify receipt/attempt semantics, navigation for each relevant role and refusals.
- [x] T007 [P] [US3] Fix web FR-004, FR-035 in `crates/app/src/web/family/` and web greetings; test no scheduled class versus no released mark and distinguish compound names.

## US4: Accessible web controls

- [x] T008 [P] [US4] Implement FR-002, FR-005, FR-006, FR-007, FR-009, FR-010, FR-011 and FR-023 in `static/css/components/`, `static/js/ui.js` and app/layout/navigation/settings templates. Exercise failed and unconfirmed saves, two overlapping classes, keyboard focus, large text and both directions.

## US5: Access, accounts and office details

- [x] T009 [P] [US5] Implement FR-008, FR-014, FR-016, FR-017 in web auth/account handlers/templates and catalog entries; test neutral resend, chooser recovery, device labels and confirmation fallback.
- [x] T010 [P] [US5] Implement FR-012, FR-018, FR-019, FR-020 and FR-021 in `locales/`, import/finance/ops pages and `demo/source/`; rebuild the standalone demo and test restricted list navigation and sample-only imports.
- [x] T011 [P] [US5] Implement FR-022 in campus web/JSON/Android flows and web FR-041 for school-aware date/time entry. Test required archive reason, audit attribution, unchanged history and partial-day absences.

## Integration and verification

- [x] T012 Integrate shared navigation and Android resources, regenerate `static/css/components.css` and Android strings; run the checks in `quickstart.md`. Record actual results and external validation limits in [the validation record](checklists/validation.md).

T001 precedes every implementation slice. T003 supplies the offline integration points for
T004/T005, and T006/011 share server/client contracts with Android. T012 requires all slices.
Tests accompany their owning slice; do not check off unverified scope.

## Amendment 2026-12-29: nothing typed is lost (FR-042, FR-043)

- [x] T013 School settings: one save, logo sent on its own (FR-042)
- [x] T014 Attendance settings: typed values, field errors, the school's digits (FR-042)
- [x] T015 Grants form and account page (FR-043)
- [ ] T016 [and] [ios] The same on the phones (FR-042, FR-043)
