# Tasks: School inventory

- [x] T001 Migration `0066_inventory.sql`, tenant table list and both-school fixtures (FR-008)
- [x] T002 Input rules in `crates/domain/src/inventory.rs` with unit tests (FR-001 to FR-003)
- [x] T003 `Action::ManageInventory` with policy tests (FR-008)
- [x] T004 `crates/db/src/inventory.rs` and audit actions (FR-001 to FR-007)
- [x] T005 [US1] List, filters and add sheet, navigation entry (FR-001 to FR-004, FR-009)
- [x] T006 [US2] [US3] Item page: edit, move, retire, restore, history (FR-005 to FR-007)
- [x] T007 Arabic, English and French strings; `cargo run -p i18n-export` (FR-009)
- [x] T008 Demo data in `tools/seed/src/demo/inventory.rs`
- [x] T009 HTTP tests `crates/app/tests/inventory.rs`: stories, access, second school, RTL (SC-001 to SC-004)
- [x] T010 Full checks and `specs/README.md` status
- [x] T011 JSON API `crates/app/src/api/inventory.rs` and contract `contracts/openapi.yaml`, with contract tests in `crates/app/tests/inventory_api.rs`: list and filters, add batch, options, item and history, update and move, retire, restore, refused fields, other roles and other school (FR-010, FR-011)
- [ ] T012 [and] Android inventory screens: list, item, add sheet (FR-012)
- [ ] T013 [ios] iPhone inventory screens (FR-012, 017 FR-003)
- [x] T014 Bulk move, condition and retire: `crates/db/src/inventory.rs`, web list, JSON API and contract, tests (FR-013)
- [ ] T015 [and] [ios] The same on the phones (FR-013)
