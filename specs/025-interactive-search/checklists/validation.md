# Validation: interactive search

- [x] Web: database-backed desktop invitation, group enrolment, finance picker, global search and staff-person picker journeys pass; staff and finance pickers also pass at phone width. The invitation journey includes the no-JavaScript fallback.
- [x] Web: browser regression covers cancellation of a delayed earlier response and preservation of an unrelated form field.
- [x] Rust: app compiles; the shared form tests pass; all 12 student-search access tests and the staff Arabic directory search test pass against two fictional fixture schools.
- [x] Android: Kotlin compilation and focused student search view-model tests pass with a previously generated 005 client from an identical contract; the standard OpenAPI generator fails on Windows paths.
- [x] The token parity check passes. The product CSS budget passes; the existing register JavaScript island is over its independent budget even with the original CSS restored.
- [ ] Run the iPhone build and search journeys on an Apple build host.
- [ ] Complete device and assistive-technology review of all search flows, including failure recovery and input composition.

The first access-suite run straddled midnight between UTC and the school's local time and one pre-existing fixture date violated an assignment range; after the temporary database timezone was set to Europe/Paris, all 12 tests passed. The temporary database was removed.
