# Tasks: Column choices, sorting and print titles

Milestones from [plan.md](plan.md). Each phase ships on its own.

## Phase 1 (M1): sorting (US3, FR-010 to FR-013)

- [x] T001 [US3] Order key on cells, natural comparator, sort rows of a `DataView` (empties and "–" last, stable, within day headings) in `crates/app/src/data_view.rs`, with unit tests
- [x] T002 [US3] Three-state `with_sort`, absent sort keeps the list's order, any data column key accepted, in `crates/app/src/data_view.rs`
- [x] T003 [US3] Give every data heading a sort link and apply the sort before paging and printing in `crates/app/src/web/listing.rs` and the lists that bypass it under `crates/app/src/web/`
- [x] T004 [US3] Order keys for date, amount and number cells under `crates/app/src/web/`
- [x] T005 [US3] Heading screen-reader text for direction and next action, Space activates, in `crates/app/templates/components/data-view.html`, `static/js/data-view.js`, `locales/*.ftl`
- [x] T006 [US3] Route tests in `crates/app/tests/`: three clicks restore the order, pages do not skip or repeat

## Phase 2 (M1): print title (US5, FR-019) and dropdown (FR-014)

- [x] T007 [US5] Optional `title` (trimmed, 120 characters) in print forms and API bodies, applied in `crates/app/src/web/directory_print.rs`; tests in `crates/app/tests/`
- [x] T008 [US5] Title dialog on web in `crates/app/templates/components/data-view.html`, `static/js/data-view.js`
- [x] T009 [P] [US5] Title prompt on Android in `android/app/src/main/java/com/manbitna/app/home/DataList.kt` and the screens with their own print button
- [x] T010 [P] [US5] Title prompt on iPhone in `ios/Manbitna/Pages/Directories/DirectoryPrint.swift` and its callers
- [x] T011 [US5] Add `title` to the print operations in `specs/*/contracts/openapi.yaml`
- [x] T012 [P] Chevron 20 px, 8 px inset, 36 px reserved in `static/css/components/data-view.css`

## Phase 3 (M2): picker on the four directories (US1, US2, US4)

- [ ] T013 [US1] Field kinds and saved-choice reading (data-model.md `Field.kind`, `Saved choice.chosen keys`) in `crates/app/src/data_view.rs`, with tests
- [ ] T014 [US1] `POST {list}/columns` and cookie in `crates/app/src/web/listing.rs`, `crates/app/src/http.rs`
- [ ] T015 [US1] Columns button and dialog with sample in `crates/app/templates/components/data-view.html`, script and CSS
- [ ] T016 [US1] Students, Teachers, Employees, People declare their fields in `crates/app/src/web/`
- [ ] T017 [US4] Insurance optional on screen and in print (`columns` in print bodies) in `crates/app/src/web/` and `crates/app/src/api/`
- [ ] T018 [US2] Keyed row details, picker sheet and preference store on Android (`ui/components/DataView.kt`) and the four directories
- [ ] T019 [US2] The same on iPhone (`ios/Manbitna/UI/Components/DataView.swift`)
- [ ] T020 [US1] Access tests in `tests/access/tests/data_views.rs`: forbidden keys ignored, no insurance for other roles

## Phase 4 (M3): every other list

- [ ] T021 Write exact field keys per list in `specs/056-column-choices/contracts/lists.md`
- [ ] T022 Declare them on web, Android and iPhone

T001 to T003 block T004 to T006. T013 blocks the rest of Phase 3.
